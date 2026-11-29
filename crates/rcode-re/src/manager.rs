//! State manager for Kern AI Reverse Engineering sessions: open targets, Clean Room vs Deep
//! mode policy, per-target persisted annotations/renames, Evidence & Unknowns ledgers with
//! optimistic revision verification (`rea`-style proof gating), Web Study cache, and optional
//! host RE engines.

use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::path::{Path, PathBuf};

use craft_anything_analysis::js_ledger::candidate_expectations;
use craft_anything_evidence::{
    Authority, Confidence, Coverage, Environment, Evidence, EvidenceBuilder, Location, Severity,
    Subject, Unknown, UnknownStatus,
};
use serde_json::{json, Value};
use tokio::sync::RwLock;

use crate::engines::{detect_engines, run_host_engine};
use crate::error::{ReError, ReResult};
use crate::inspect::{
    archive_entries, archive_read_entry, binary_details, compare_targets, disasm_function,
    format_detail, function_xrefs, js_diff_source, js_module_source, js_overview, js_trace,
    list_functions, list_strings, load_target, parse_addr, pseudocode_function, renames_map,
    search_feature_paths, sqlite_rows, trace_call_path, triage_report, LoadedPayload, LoadedTarget,
};
use crate::types::{
    CreateUnknownInput, EngineInfo, PersistedState, ReMode, ReOverview, StudyReport,
    TargetAnnotations, TargetKind, TargetSummary, UpdateUnknownInput,
};
use crate::web::{study_summary, study_website};

struct InnerState {
    mode: ReMode,
    active_target_id: Option<String>,
    targets: HashMap<String, LoadedTarget>,
    target_order: Vec<String>,
    evidence: Vec<Evidence>,
    unknowns: Vec<Unknown>,
    annotations: BTreeMap<String, TargetAnnotations>,
    studies: Vec<StudyReport>,
}

/// Coordinates all reverse-engineering sessions, ledgers, and clean-room boundaries.
pub struct ReManager {
    state_dir: PathBuf,
    studies_dir: PathBuf,
    inner: RwLock<InnerState>,
}

impl ReManager {
    /// Initialise `ReManager` rooted under a workspace / app data directory (persisting ledgers
    /// under `<state_dir>/ledger.json`).
    pub fn new(state_dir: impl Into<PathBuf>) -> Self {
        let state_dir = state_dir.into();
        let studies_dir = state_dir.join("studies");
        let ledger_path = state_dir.join("ledger.json");
        let persisted: PersistedState = fs::read_to_string(&ledger_path)
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default();

        Self {
            state_dir,
            studies_dir,
            inner: RwLock::new(InnerState {
                mode: persisted.mode,
                active_target_id: None,
                targets: HashMap::new(),
                target_order: Vec::new(),
                evidence: persisted.evidence,
                unknowns: persisted.unknowns,
                annotations: persisted.annotations,
                studies: persisted.studies,
            }),
        }
    }

    pub fn workspace_root(&self) -> &Path {
        &self.state_dir
    }

    async fn persist(&self) {
        let snap = {
            let g = self.inner.read().await;
            PersistedState {
                mode: g.mode,
                evidence: g.evidence.clone(),
                unknowns: g.unknowns.clone(),
                annotations: g.annotations.clone(),
                studies: g.studies.iter().take(25).cloned().collect(),
            }
        };
        let path = self.state_dir.join("ledger.json");
        let _ = tokio::task::spawn_blocking(move || {
            if let Some(parent) = path.parent() {
                let _ = fs::create_dir_all(parent);
            }
            if let Ok(json) = serde_json::to_string_pretty(&snap) {
                let _ = fs::write(path, json);
            }
        })
        .await;
    }

    pub async fn get_mode(&self) -> ReMode {
        self.inner.read().await.mode
    }

    pub async fn set_mode(&self, mode: ReMode) -> ReMode {
        {
            let mut g = self.inner.write().await;
            g.mode = mode;
        }
        self.persist().await;
        mode
    }

    fn enforce_deep(mode: ReMode, operation: &str) -> ReResult<()> {
        if mode == ReMode::CleanRoom {
            return Err(ReError::CleanRoomBlocked(operation.to_string()));
        }
        Ok(())
    }

    pub async fn detect_host_engines(&self) -> Vec<EngineInfo> {
        tokio::task::spawn_blocking(detect_engines)
            .await
            .unwrap_or_default()
    }

    pub async fn overview(&self) -> ReOverview {
        let engines = self.detect_host_engines().await;
        let g = self.inner.read().await;
        let targets = g
            .target_order
            .iter()
            .filter_map(|id| g.targets.get(id).map(|t| t.summary.clone()))
            .collect();
        let open_unknowns = g
            .unknowns
            .iter()
            .filter(|u| !matches!(u.status, UnknownStatus::Resolved))
            .count();
        let studies = g
            .studies
            .iter()
            .map(|s| crate::types::WebStudySummary {
                id: s.id.clone(),
                url: s.url.clone(),
                title: s.title.clone(),
                framework: s.frameworks.clone(),
                scripts_count: s.script_urls.len(),
                endpoints_count: s.endpoints.len(),
                screenshot_path: s.screenshot_path.clone(),
                created_at: s.created_at,
            })
            .collect();

        ReOverview {
            mode: g.mode,
            workspace: self.state_dir.to_string_lossy().into_owned(),
            active_target_id: g.active_target_id.clone(),
            targets,
            engines,
            evidence_count: g.evidence.len(),
            open_unknowns,
            unknowns_total: g.unknowns.len(),
            studies,
        }
    }

    /// Open a local binary, APK, ASAR, bundle folder, SQLite, HAR, PCAP, WASM, AI model, or archive.
    /// Blocked in `CleanRoom` mode to preserve clean-room separation from target internals.
    pub async fn open_target(&self, path: &Path) -> ReResult<TargetSummary> {
        let mode = self.get_mode().await;
        Self::enforce_deep(mode, "opening local files/binaries")?;

        let path_owned = path.to_path_buf();
        let id = format!("tgt_{}", ulid::Ulid::new());
        let id_clone = id.clone();
        let loaded = tokio::task::spawn_blocking(move || load_target(id_clone, &path_owned))
            .await
            .map_err(|e| ReError::InvalidInput(e.to_string()))??;

        let summary = loaded.summary.clone();
        let ev = Self::make_evidence(
            "re_open",
            &summary,
            mode,
            json!({ "path": summary.path }),
            serde_json::to_value(&summary).unwrap_or(Value::Null),
            summary.summary.clone(),
            Confidence::Observed,
            false,
        )?;

        {
            let mut g = self.inner.write().await;
            // Reuse existing ID if exact same canonical path was already loaded
            if let Some(existing_id) = g
                .targets
                .values()
                .find(|t| t.summary.path == summary.path && t.summary.sha256 == summary.sha256)
                .map(|t| t.summary.id.clone())
            {
                g.active_target_id = Some(existing_id.clone());
                let res = g
                    .targets
                    .get(&existing_id)
                    .map(|t| t.summary.clone())
                    .unwrap_or(summary);
                return Ok(res);
            }
            g.active_target_id = Some(id.clone());
            g.target_order.push(id.clone());
            g.targets.insert(id, loaded);
            Self::push_evidence_locked(&mut g.evidence, ev);
        }
        self.persist().await;
        Ok(summary)
    }

    pub async fn close_target(&self, id: &str) -> ReResult<()> {
        let mut g = self.inner.write().await;
        if g.targets.remove(id).is_none() {
            return Err(ReError::NotFound(id.to_string()));
        }
        g.target_order.retain(|x| x != id);
        if g.active_target_id.as_deref() == Some(id) {
            g.active_target_id = g.target_order.last().cloned();
        }
        Ok(())
    }

    pub async fn select_target(&self, id: &str) -> ReResult<TargetSummary> {
        let mut g = self.inner.write().await;
        let summary = g
            .targets
            .get(id)
            .map(|t| t.summary.clone())
            .ok_or_else(|| ReError::NotFound(id.to_string()))?;
        g.active_target_id = Some(id.to_string());
        Ok(summary)
    }

    fn resolve_target_ref<'a>(
        g: &'a InnerState,
        target_id: Option<&str>,
    ) -> ReResult<&'a LoadedTarget> {
        let id = target_id
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .or(g.active_target_id.as_deref())
            .ok_or_else(|| {
                ReError::NotFound(
                    "no RE target is open; call re_open or select a target first".into(),
                )
            })?;
        g.targets
            .get(id)
            .ok_or_else(|| ReError::NotFound(format!("target '{id}'")))
    }

    pub async fn triage(&self, target_id: Option<&str>) -> ReResult<Value> {
        let mode = self.get_mode().await;
        Self::enforce_deep(mode, "triage")?;
        let (summary, report) = {
            let g = self.inner.read().await;
            let t = Self::resolve_target_ref(&g, target_id)?;
            (t.summary.clone(), triage_report(t)?)
        };
        self.record_observation(
            "re_triage",
            &summary,
            json!({}),
            report.clone(),
            Confidence::Derived,
            false,
        )
        .await;
        Ok(report)
    }

    pub async fn functions(
        &self,
        target_id: Option<&str>,
        query: &str,
        offset: usize,
        limit: usize,
    ) -> ReResult<Value> {
        let mode = self.get_mode().await;
        Self::enforce_deep(mode, "native function listing")?;
        let g = self.inner.read().await;
        let t = Self::resolve_target_ref(&g, target_id)?;
        let ann = g
            .annotations
            .get(&t.summary.sha256)
            .cloned()
            .unwrap_or_default();
        let ren = renames_map(&ann);
        list_functions(t, &ren, query, offset, limit)
    }

    pub async fn disasm(&self, target_id: Option<&str>, function: &str) -> ReResult<Value> {
        let mode = self.get_mode().await;
        Self::enforce_deep(mode, "disassembly")?;
        let (summary, val) = {
            let g = self.inner.read().await;
            let t = Self::resolve_target_ref(&g, target_id)?;
            let ann = g
                .annotations
                .get(&t.summary.sha256)
                .cloned()
                .unwrap_or_default();
            let ren = renames_map(&ann);
            (t.summary.clone(), disasm_function(t, &ren, function)?)
        };
        self.record_observation(
            "re_disasm",
            &summary,
            json!({ "function": function }),
            json!({ "entry": val["entry"], "name": val["name"] }),
            Confidence::Observed,
            true,
        )
        .await;
        Ok(val)
    }

    pub async fn pseudocode(&self, target_id: Option<&str>, function: &str) -> ReResult<Value> {
        let mode = self.get_mode().await;
        Self::enforce_deep(mode, "pseudo-C decompilation")?;
        let (summary, val) = {
            let g = self.inner.read().await;
            let t = Self::resolve_target_ref(&g, target_id)?;
            let ann = g
                .annotations
                .get(&t.summary.sha256)
                .cloned()
                .unwrap_or_default();
            let ren = renames_map(&ann);
            (
                t.summary.clone(),
                pseudocode_function(t, &ren, &ann, function)?,
            )
        };
        self.record_observation(
            "re_pseudocode",
            &summary,
            json!({ "function": function }),
            json!({ "entry": val["entry"], "name": val["name"], "signature": val["signature"] }),
            Confidence::Inferred,
            true,
        )
        .await;
        Ok(val)
    }

    pub async fn xrefs(&self, target_id: Option<&str>, target_ref: &str) -> ReResult<Value> {
        let mode = self.get_mode().await;
        Self::enforce_deep(mode, "cross-references")?;
        let g = self.inner.read().await;
        let t = Self::resolve_target_ref(&g, target_id)?;
        let ann = g
            .annotations
            .get(&t.summary.sha256)
            .cloned()
            .unwrap_or_default();
        let ren = renames_map(&ann);
        function_xrefs(t, &ren, target_ref)
    }

    pub async fn call_path(
        &self,
        target_id: Option<&str>,
        from: &str,
        to: &str,
    ) -> ReResult<Value> {
        let mode = self.get_mode().await;
        Self::enforce_deep(mode, "call path tracing")?;
        let (summary, val) = {
            let g = self.inner.read().await;
            let t = Self::resolve_target_ref(&g, target_id)?;
            let ann = g
                .annotations
                .get(&t.summary.sha256)
                .cloned()
                .unwrap_or_default();
            let ren = renames_map(&ann);
            (t.summary.clone(), trace_call_path(t, &ren, from, to)?)
        };
        self.record_observation(
            "re_call_path",
            &summary,
            json!({ "from": from, "to": to }),
            val.clone(),
            Confidence::Derived,
            false,
        )
        .await;
        Ok(val)
    }

    pub async fn feature_paths(&self, target_id: Option<&str>, query: &str) -> ReResult<Value> {
        let mode = self.get_mode().await;
        Self::enforce_deep(mode, "feature string path discovery")?;
        let g = self.inner.read().await;
        let t = Self::resolve_target_ref(&g, target_id)?;
        let ann = g
            .annotations
            .get(&t.summary.sha256)
            .cloned()
            .unwrap_or_default();
        let ren = renames_map(&ann);
        search_feature_paths(t, &ren, query)
    }

    pub async fn strings(
        &self,
        target_id: Option<&str>,
        query: &str,
        offset: usize,
        limit: usize,
    ) -> ReResult<Value> {
        let mode = self.get_mode().await;
        Self::enforce_deep(mode, "string extraction")?;
        let g = self.inner.read().await;
        let t = Self::resolve_target_ref(&g, target_id)?;
        list_strings(t, query, offset, limit)
    }

    pub async fn binary_info(&self, target_id: Option<&str>) -> ReResult<Value> {
        let mode = self.get_mode().await;
        Self::enforce_deep(mode, "binary headers & imports")?;
        let g = self.inner.read().await;
        let t = Self::resolve_target_ref(&g, target_id)?;
        binary_details(t)
    }

    pub async fn js_analyze(&self, target_id: Option<&str>) -> ReResult<Value> {
        let mode = self.get_mode().await;
        Self::enforce_deep(mode, "JS/Electron bundle analysis")?;
        let g = self.inner.read().await;
        let t = Self::resolve_target_ref(&g, target_id)?;
        js_overview(t)
    }

    pub async fn js_source(
        &self,
        target_id: Option<&str>,
        path: &str,
        offset_line: usize,
        max_lines: usize,
    ) -> ReResult<Value> {
        let mode = self.get_mode().await;
        Self::enforce_deep(mode, "JS/sourcemap source inspection")?;
        let g = self.inner.read().await;
        let t = Self::resolve_target_ref(&g, target_id)?;
        js_module_source(t, path, offset_line, max_lines)
    }

    pub async fn js_trace(
        &self,
        target_id: Option<&str>,
        seed_kind: &str,
        query: &str,
        direction: &str,
    ) -> ReResult<Value> {
        let mode = self.get_mode().await;
        Self::enforce_deep(mode, "JS feature trace")?;
        let g = self.inner.read().await;
        let t = Self::resolve_target_ref(&g, target_id)?;
        js_trace(t, seed_kind, query, direction)
    }

    pub async fn js_diff_source(
        &self,
        target_id: Option<&str>,
        source_dir: &Path,
    ) -> ReResult<Value> {
        let mode = self.get_mode().await;
        Self::enforce_deep(mode, "source-to-bundle comparison")?;
        let g = self.inner.read().await;
        let t = Self::resolve_target_ref(&g, target_id)?;
        js_diff_source(t, source_dir)
    }

    pub async fn archive_list(
        &self,
        target_id: Option<&str>,
        query: &str,
        offset: usize,
        limit: usize,
    ) -> ReResult<Value> {
        let mode = self.get_mode().await;
        Self::enforce_deep(mode, "archive inspection")?;
        let g = self.inner.read().await;
        let t = Self::resolve_target_ref(&g, target_id)?;
        archive_entries(t, query, offset, limit)
    }

    pub async fn archive_read(
        &self,
        target_id: Option<&str>,
        entry_path: &str,
        max_bytes: usize,
    ) -> ReResult<Value> {
        let mode = self.get_mode().await;
        Self::enforce_deep(mode, "archive entry read")?;
        let g = self.inner.read().await;
        let t = Self::resolve_target_ref(&g, target_id)?;
        archive_read_entry(t, entry_path, max_bytes)
    }

    pub async fn sqlite_rows(
        &self,
        target_id: Option<&str>,
        table: &str,
        offset: usize,
        limit: usize,
    ) -> ReResult<Value> {
        let mode = self.get_mode().await;
        Self::enforce_deep(mode, "SQLite row inspection")?;
        let g = self.inner.read().await;
        let t = Self::resolve_target_ref(&g, target_id)?;
        sqlite_rows(t, table, offset, limit)
    }

    pub async fn format_details(&self, target_id: Option<&str>) -> ReResult<Value> {
        let mode = self.get_mode().await;
        Self::enforce_deep(mode, "format-specific inspection")?;
        let g = self.inner.read().await;
        let t = Self::resolve_target_ref(&g, target_id)?;
        format_detail(t)
    }

    pub async fn compare(&self, left_id: &str, right_id: &str) -> ReResult<Value> {
        let mode = self.get_mode().await;
        Self::enforce_deep(mode, "binary/version comparison")?;
        let (left_sum, val) = {
            let g = self.inner.read().await;
            let left = Self::resolve_target_ref(&g, Some(left_id))?;
            let right = Self::resolve_target_ref(&g, Some(right_id))?;
            (left.summary.clone(), compare_targets(left, right)?)
        };
        self.record_observation(
            "re_compare",
            &left_sum,
            json!({ "left": left_id, "right": right_id }),
            json!({ "summary": val["summary"] }),
            Confidence::Derived,
            false,
        )
        .await;
        Ok(val)
    }

    /// Annotate (rename a function, set/clear a comment, toggle a bookmark) on a target.
    pub async fn annotate(
        &self,
        target_id: Option<&str>,
        key: &str,
        name: Option<&str>,
        comment: Option<&str>,
        bookmark: Option<bool>,
    ) -> ReResult<TargetAnnotations> {
        let (sha, annotations) = {
            let mut g = self.inner.write().await;
            let t = Self::resolve_target_ref(&g, target_id)?;
            let sha = t.summary.sha256.clone();
            let canon_key = parse_addr(key)
                .map(|a| format!("{a:#x}"))
                .unwrap_or_else(|| key.trim().to_string());
            let entry = g.annotations.entry(sha.clone()).or_default();
            if let Some(new_name) = name {
                let clean = new_name.trim();
                if clean.is_empty() {
                    entry.renames.remove(&canon_key);
                } else {
                    entry.renames.insert(canon_key.clone(), clean.to_string());
                }
            }
            if let Some(note) = comment {
                let clean = note.trim();
                if clean.is_empty() {
                    entry.comments.remove(&canon_key);
                } else {
                    entry.comments.insert(canon_key.clone(), clean.to_string());
                }
            }
            if let Some(bm) = bookmark {
                if bm {
                    if !entry.bookmarks.contains(&canon_key) {
                        entry.bookmarks.push(canon_key);
                    }
                } else {
                    entry.bookmarks.retain(|b| b != &canon_key);
                }
            }
            (sha, entry.clone())
        };
        let _ = sha;
        self.persist().await;
        Ok(annotations)
    }

    pub async fn get_annotations(&self, target_id: Option<&str>) -> ReResult<TargetAnnotations> {
        let g = self.inner.read().await;
        let t = Self::resolve_target_ref(&g, target_id)?;
        Ok(g.annotations
            .get(&t.summary.sha256)
            .cloned()
            .unwrap_or_default())
    }

    /// Clean-Room website study (allowed in BOTH CleanRoom and Deep modes).
    pub async fn web_study(&self, url: &str, capture_screenshot: bool) -> ReResult<StudyReport> {
        let mode = self.get_mode().await;
        let report = study_website(url, &self.studies_dir, mode, capture_screenshot).await?;
        let summary_stub = TargetSummary {
            id: report.id.clone(),
            name: report.title.clone(),
            path: report.final_url.clone(),
            sha256: craft_anything_evidence::sha256_hex(report.final_url.as_bytes()),
            size: 0,
            kind: TargetKind::WebSite,
            format: "website".into(),
            arch: None,
            bits: 0,
            entry: None,
            summary: format!("Web study of {}", report.final_url),
            languages: report.frameworks.clone(),
            stats: Default::default(),
            mitigations: Value::Null,
            notes: report.notes.clone(),
            opened_at: report.created_at,
        };
        let ev = Self::make_evidence(
            "re_web_study",
            &summary_stub,
            mode,
            json!({ "url": url, "screenshot": capture_screenshot }),
            study_summary(&report),
            format!(
                "Clean-room web study: {} ({})",
                report.title, report.final_url
            ),
            Confidence::Observed,
            false,
        )?;
        {
            let mut g = self.inner.write().await;
            g.studies.insert(0, report.clone());
            g.studies.truncate(25);
            Self::push_evidence_locked(&mut g.evidence, ev);
        }
        self.persist().await;
        Ok(report)
    }

    pub async fn list_studies(&self) -> Vec<StudyReport> {
        self.inner.read().await.studies.clone()
    }

    pub async fn list_evidence(&self, query: &str) -> Vec<Value> {
        let g = self.inner.read().await;
        let q = query.trim().to_ascii_lowercase();
        g.evidence
            .iter()
            .filter(|e| {
                q.is_empty()
                    || e.operation.to_ascii_lowercase().contains(&q)
                    || e.summary.to_ascii_lowercase().contains(&q)
                    || e.id.to_ascii_lowercase().contains(&q)
            })
            .map(|e| {
                let mut v = e.summary_view();
                if let Some(obj) = v.as_object_mut() {
                    obj.insert("verified".into(), json!(e.verify()));
                    obj.insert("result".into(), e.result.clone());
                }
                v
            })
            .collect()
    }

    pub async fn list_unknowns(&self, status_filter: Option<&str>) -> Vec<Unknown> {
        let g = self.inner.read().await;
        let sf = status_filter.map(|s| s.trim().to_ascii_lowercase());
        g.unknowns
            .iter()
            .filter(|u| match sf.as_deref() {
                Some("") | None | Some("all") => true,
                Some("open") => u.status == UnknownStatus::Open,
                Some("investigating") => u.status == UnknownStatus::Investigating,
                Some("blocked") => u.status == UnknownStatus::Blocked,
                Some("resolved") => u.status == UnknownStatus::Resolved,
                Some("contradicted") => u.status == UnknownStatus::Contradicted,
                _ => true,
            })
            .cloned()
            .collect()
    }

    pub async fn create_unknown(&self, input: CreateUnknownInput) -> ReResult<Unknown> {
        let q = input.question.trim();
        let dom = input.domain.trim();
        if q.is_empty() || dom.is_empty() {
            return Err(ReError::InvalidInput(
                "question and domain are required".into(),
            ));
        }
        let sev = parse_severity(input.severity.as_deref());
        let mut unk = Unknown::new(q, dom, sev);
        unk.probes = input.probes;
        {
            let mut g = self.inner.write().await;
            if let Some(existing) = g.unknowns.iter().find(|u| u.id == unk.id) {
                return Ok(existing.clone());
            }
            g.unknowns.push(unk.clone());
        }
        self.persist().await;
        Ok(unk)
    }

    /// Optimistic concurrency update + `rea`-inspired resolution verification: marking an Unknown
    /// as `resolved` requires BOTH a non-empty resolution explanation AND at least one cited
    /// `evidence_for` ID that exists & passes SHA-256 tamper verification in the ledger!
    pub async fn update_unknown(&self, id: &str, input: UpdateUnknownInput) -> ReResult<Unknown> {
        let updated = {
            let mut g = self.inner.write().await;
            let evidence_ids: Vec<String> = g
                .evidence
                .iter()
                .filter(|e| e.verify())
                .map(|e| e.id.clone())
                .collect();

            let unk = g
                .unknowns
                .iter_mut()
                .find(|u| u.id == id)
                .ok_or_else(|| ReError::NotFound(format!("unknown '{id}'")))?;

            let mut next = unk.clone();
            if let Some(st) = input.status.as_deref() {
                next.status = parse_status(st)?;
            }
            if let Some(sev) = input.severity.as_deref() {
                next.severity = parse_severity(Some(sev));
            }
            if let Some(probes) = input.probes {
                next.probes = probes;
            }
            if let Some(ev_id) = input
                .add_evidence_for
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
            {
                if !evidence_ids.iter().any(|id| id == &ev_id) {
                    return Err(ReError::InvalidInput(format!(
                        "evidence ID '{ev_id}' not found or failed integrity check in ledger"
                    )));
                }
                if !next.evidence_for.contains(&ev_id) {
                    next.evidence_for.push(ev_id);
                }
            }
            if let Some(ev_id) = input
                .add_evidence_against
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
            {
                if !next.evidence_against.contains(&ev_id) {
                    next.evidence_against.push(ev_id);
                }
            }
            if let Some(res) = input.resolution {
                let trimmed = res.trim();
                next.resolution = if trimmed.is_empty() {
                    None
                } else {
                    Some(trimmed.to_string())
                };
            }

            if next.status == UnknownStatus::Resolved && !next.resolution_is_valid() {
                return Err(ReError::InvalidInput(
                    "Resolving an Unknown requires BOTH a resolution explanation and at least one verified evidence_for ID".into(),
                ));
            }

            unk.apply_update(input.based_on_revision, next)
                .map_err(|e| ReError::Conflict(e.to_string()))?;
            unk.clone()
        };
        self.persist().await;
        Ok(updated)
    }

    pub async fn run_host_tool(
        &self,
        target_id: Option<&str>,
        engine_id: &str,
        args: &[String],
    ) -> ReResult<Value> {
        let mode = self.get_mode().await;
        Self::enforce_deep(mode, &format!("host RE engine '{engine_id}'"))?;
        let target_path = {
            let g = self.inner.read().await;
            let t = Self::resolve_target_ref(&g, target_id)?;
            PathBuf::from(&t.summary.path)
        };
        run_host_engine(engine_id, &target_path, args).await
    }

    /// Generate a Clean-Room / Rebuild Verification Plan ("Study -> Build -> Check") for the active
    /// JS/Web target or most recent Web Study.
    pub async fn rebuild_plan(&self, target_id: Option<&str>) -> ReResult<Value> {
        let g = self.inner.read().await;
        if let Ok(t) = Self::resolve_target_ref(&g, target_id) {
            if let LoadedPayload::JavaScript(js) = &t.payload {
                let expectations = candidate_expectations(&js.graph);
                let proven_evidence: Vec<String> = g
                    .evidence
                    .iter()
                    .filter(|e| e.verify())
                    .map(|e| e.id.clone())
                    .collect();
                let open_unknowns: Vec<&Unknown> = g
                    .unknowns
                    .iter()
                    .filter(|u| u.status != UnknownStatus::Resolved)
                    .collect();
                return Ok(json!({
                    "mode": g.mode,
                    "source": t.summary,
                    "steps": [
                        { "phase": "Study", "status": "done", "details": t.summary.summary },
                        { "phase": "Resolve Unknowns", "status": if open_unknowns.is_empty() { "done" } else { "pending" }, "openUnknowns": open_unknowns.len() },
                        { "phase": "Build & Verify", "status": "ready", "expectationsCount": expectations.len() },
                    ],
                    "expectations": expectations,
                    "verifiedEvidenceCount": proven_evidence.len(),
                    "openUnknowns": open_unknowns,
                }));
            }
            return Ok(json!({
                "mode": g.mode,
                "source": t.summary,
                "steps": [
                    { "phase": "Study", "status": "done", "details": t.summary.summary },
                    { "phase": "Evidence Ledger", "status": "active", "evidenceCount": g.evidence.len() },
                    { "phase": "Verify Unknowns", "status": "active", "openUnknowns": g.unknowns.iter().filter(|u| u.status != UnknownStatus::Resolved).count() },
                ],
                "expectations": [],
                "openUnknowns": g.unknowns.iter().filter(|u| u.status != UnknownStatus::Resolved).collect::<Vec<_>>(),
            }));
        }

        if let Some(st) = g.studies.first() {
            return Ok(json!({
                "mode": g.mode,
                "study": study_summary(st),
                "expectations": st.expectations,
                "frameworks": st.frameworks,
                "routes": st.routes,
                "endpoints": st.endpoints,
                "openUnknowns": g.unknowns.iter().filter(|u| u.status != UnknownStatus::Resolved).collect::<Vec<_>>(),
            }));
        }

        Err(ReError::NotFound(
            "no open target or saved web study to build a rebuild plan from".into(),
        ))
    }

    async fn record_observation(
        &self,
        op: &str,
        summary: &TargetSummary,
        params: Value,
        result: Value,
        confidence: Confidence,
        carries_content: bool,
    ) {
        let mode = self.get_mode().await;
        if let Ok(ev) = Self::make_evidence(
            op,
            summary,
            mode,
            params,
            result,
            summary.summary.clone(),
            confidence,
            carries_content,
        ) {
            {
                let mut g = self.inner.write().await;
                Self::push_evidence_locked(&mut g.evidence, ev);
            }
            self.persist().await;
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn make_evidence(
        op: &str,
        summary: &TargetSummary,
        mode: ReMode,
        params: Value,
        result: Value,
        text_summary: String,
        confidence: Confidence,
        carries_content: bool,
    ) -> ReResult<Evidence> {
        let subj = Subject {
            kind: format!("{:?}", summary.kind).to_ascii_lowercase(),
            sha256: Some(summary.sha256.clone()),
            name: Some(summary.name.clone()),
        };
        let env = Environment::builtin(mode == ReMode::CleanRoom);
        let ev = EvidenceBuilder::new(op, subj, env)
            .params(params)
            .result(result)
            .summary(text_summary)
            .confidence(confidence)
            .authority(Authority::OriginalFiles)
            .coverage(Coverage::complete(1))
            .location(Location::new("path", summary.path.clone()))
            .target_content(carries_content)
            .build()?;
        Ok(ev)
    }

    fn push_evidence_locked(vec: &mut Vec<Evidence>, ev: Evidence) {
        if !vec.iter().any(|x| x.id == ev.id) {
            vec.push(ev);
            if vec.len() > 250 {
                let excess = vec.len() - 250;
                vec.drain(0..excess);
            }
        }
    }
}

fn parse_severity(raw: Option<&str>) -> Severity {
    match raw.map(|s| s.trim().to_ascii_lowercase()).as_deref() {
        Some("low") => Severity::Low,
        Some("high") => Severity::High,
        Some("critical") => Severity::Critical,
        _ => Severity::Medium,
    }
}

fn parse_status(raw: &str) -> ReResult<UnknownStatus> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "open" => Ok(UnknownStatus::Open),
        "investigating" => Ok(UnknownStatus::Investigating),
        "blocked" => Ok(UnknownStatus::Blocked),
        "contradicted" => Ok(UnknownStatus::Contradicted),
        "resolved" => Ok(UnknownStatus::Resolved),
        other => Err(ReError::InvalidInput(format!(
            "invalid unknown status '{other}' (expected open, investigating, blocked, contradicted, resolved)"
        ))),
    }
}
