//! Kern AI Reverse Engineering engine (`rcode-re`).
//!
//! Combines pure-Rust multi-format parsing, native disassembly/CFG/pseudo-C, `oxc` JS/Electron/web
//! analysis, clean-room HTTP/DOM Study capture, verified Evidence & Unknowns ledgers, binary/app
//! diffing, and optional host RE tool bridges into one unified manager.

pub mod engines;
pub mod error;
pub mod inspect;
pub mod manager;
pub mod types;
pub mod web;

pub use error::{ReError, ReResult};
pub use manager::ReManager;
pub use types::{
    CreateUnknownInput, EngineInfo, ReMode, ReOverview, StudyReport, TargetAnnotations, TargetKind,
    TargetStats, TargetSummary, UpdateUnknownInput, WebStudySummary,
};

#[cfg(test)]
mod tests {
    use super::*;
    use craft_anything_formats::asar;
    use craft_anything_testkit::{electron, elf64, sqlite as tk_sql, ElfArch};
    use serde_json::json;

    #[tokio::test]
    async fn elf_open_pseudocode_rename_and_compare_work_end_to_end() {
        let dir = tempfile::tempdir().expect("tmp");
        let (elf_a, _) = elf64(ElfArch::X86_64, true);
        let (elf_b, _) = elf64(ElfArch::X86_64, false);
        let path_a = dir.path().join("app_v1");
        let path_b = dir.path().join("app_v2");
        std::fs::write(&path_a, &elf_a).expect("write a");
        std::fs::write(&path_b, &elf_b).expect("write b");

        let mgr = ReManager::new(dir.path().join(".kern/re"));
        let sum_a = mgr.open_target(&path_a).await.expect("open a");
        assert_eq!(sum_a.kind, TargetKind::Native);
        assert!(sum_a.stats.functions >= 2);

        let fns = mgr
            .functions(Some(&sum_a.id), "main", 0, 20)
            .await
            .expect("fns");
        assert!(fns["total"].as_u64().unwrap_or(0) >= 1);

        let dis = mgr.disasm(Some(&sum_a.id), "main").await.expect("disasm");
        assert!(!dis["instructions"].as_array().expect("insns").is_empty());

        let pc = mgr
            .pseudocode(Some(&sum_a.id), "main")
            .await
            .expect("pseudo");
        assert!(pc["pseudocode"].as_str().unwrap_or("").contains("puts"));

        let ann = mgr
            .annotate(
                Some(&sum_a.id),
                "helper",
                None,
                Some("Sums values"),
                Some(true),
            )
            .await;
        assert!(ann.is_ok());

        let sum_b = mgr.open_target(&path_b).await.expect("open b");
        let cmp = mgr.compare(&sum_a.id, &sum_b.id).await.expect("compare");
        assert_eq!(cmp["mode"], "native");
    }

    #[tokio::test]
    async fn asar_sqlite_clean_room_and_unknown_proof_gating_work() {
        let dir = tempfile::tempdir().expect("tmp");
        let asar_bytes = asar::build(&[
            ("package.json", br#"{"name":"notes","main":"main.js"}"#),
            (
                "main.js",
                br#"const { ipcMain } = require('electron'); ipcMain.handle('export-notes', () => ({ ok: true }));"#,
            ),
        ]);
        let asar_path = dir.path().join("app.asar");
        std::fs::write(&asar_path, &asar_bytes).expect("write asar");

        let db_path = dir.path().join("notes.db");
        let db_bytes = tk_sql::simple_db();
        std::fs::write(&db_path, &db_bytes).expect("write sqlite");
        let _ = electron::zip_stored(&[]);

        let mgr = ReManager::new(dir.path().join(".kern/re"));
        let asar_sum = mgr.open_target(&asar_path).await.expect("open asar");
        assert_eq!(asar_sum.kind, TargetKind::JavaScript);
        assert!(asar_sum.stats.ipc_channels >= 1);

        let js_ov = mgr
            .js_analyze(Some(&asar_sum.id))
            .await
            .expect("js analyze");
        assert!(!js_ov["graph"]["ipc"].as_array().expect("ipc").is_empty());

        let src = mgr
            .js_source(Some(&asar_sum.id), "main.js", 0, 50)
            .await
            .expect("js source");
        assert!(src["content"]
            .as_str()
            .unwrap_or("")
            .contains("export-notes"));

        let db_sum = mgr.open_target(&db_path).await.expect("open db");
        assert_eq!(db_sum.kind, TargetKind::Sqlite);

        // CleanRoom mode must block binary inspection while allowing Web Study / Unknowns
        mgr.set_mode(ReMode::CleanRoom).await;
        assert!(matches!(
            mgr.pseudocode(Some(&asar_sum.id), "main").await,
            Err(ReError::CleanRoomBlocked(_))
        ));
        assert!(matches!(
            mgr.open_target(&db_path).await,
            Err(ReError::CleanRoomBlocked(_))
        ));

        // Unknown resolution requires verified Evidence ID!
        let unk = mgr
            .create_unknown(CreateUnknownInput {
                question: "How does export-notes serialize data?".into(),
                domain: "ipc".into(),
                severity: Some("high".into()),
                probes: vec!["Inspect main.js IPC handler".into()],
            })
            .await
            .expect("create unknown");

        // Trying to resolve without evidence_for fails!
        assert!(mgr
            .update_unknown(
                &unk.id,
                UpdateUnknownInput {
                    based_on_revision: 1,
                    status: Some("resolved".into()),
                    severity: None,
                    probes: None,
                    add_evidence_for: None,
                    add_evidence_against: None,
                    resolution: Some("guessed without evidence".into()),
                }
            )
            .await
            .is_err());

        // Attach a verified Evidence record from ledger and resolve cleanly
        let evs = mgr.list_evidence("").await;
        let ev_id = evs[0]["evidence_id"].as_str().expect("ev id").to_string();
        let resolved = mgr
            .update_unknown(
                &unk.id,
                UpdateUnknownInput {
                    based_on_revision: 1,
                    status: Some("resolved".into()),
                    severity: None,
                    probes: None,
                    add_evidence_for: Some(ev_id),
                    add_evidence_against: None,
                    resolution: Some("Verified via re_open evidence record.".into()),
                },
            )
            .await
            .expect("resolve with evidence");
        assert_eq!(resolved.revision, 2);

        // Clean-room snapshot analysis works offline cleanly
        let report = web::analyze_web_snapshot(
            "st_test",
            "https://example.com",
            "https://example.com/",
            200,
            "<html><head><title>Demo</title></head><body><h1>Hero</h1><script>fetch('/api/v1/items')</script></body></html>",
            vec![],
            ReMode::CleanRoom,
            None,
            None,
        );
        assert_eq!(report.title, "Demo");
        assert!(!report.dom_headings.is_empty());
        assert!(serde_json::to_value(&report)
            .unwrap_or(json!(null))
            .is_object());
    }

    #[tokio::test]
    async fn web_ssrf_blocks_private_and_loopback_urls() {
        for bad in [
            "http://127.0.0.1:4096/",
            "http://localhost/admin",
            "http://169.254.169.254/latest/meta-data/",
            "http://10.0.0.1/",
            "http://[::1]/",
            "file:///etc/passwd",
        ] {
            assert!(
                web::validate_public_url(bad).await.is_err(),
                "expected SSRF guard to block {bad}"
            );
        }
    }
}
