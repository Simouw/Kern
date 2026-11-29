//! Pure-Rust inspection & analysis handlers built on `craft-anything-*` crates.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use craft_anything_analysis::function_match::match_programs;
use craft_anything_analysis::js_app::{
    analyze_application, AppFile, AppGraph, AppInput, AppOptions,
};
use craft_anything_analysis::js_compare::{compare_export_outlines, compare_versions};
use craft_anything_analysis::js_ledger::candidate_expectations;
use craft_anything_analysis::js_source::{build_source_graph, diff_source_and_bundle, Ignore};
use craft_anything_analysis::js_trace::{
    find_seeds, follow_feature, trace_semantics, Direction, SeedKind,
};
use craft_anything_analysis::native;
use craft_anything_disasm::pseudo::lift;
use craft_anything_disasm::{Function, Image, Limits as DisasmLimits, NoControl, Program};
use craft_anything_evidence::{sha256_hex, Confidence};
use craft_anything_formats::{
    ai_model, apk_sign, asar, axml, car, dex, evm, firmware, go, har, keyed_archive, nib, packed,
    pcap, plist, rust_bin, sqlite, strings as raw_strings, tarcpio, wasm, zip, zip_has_entry,
    Binary,
};
use craft_anything_js::{analyze as analyze_js, Limits as JsLimits};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::error::{ReError, ReResult};
use crate::types::{TargetAnnotations, TargetKind, TargetStats, TargetSummary};

pub const MAX_TARGET_BYTES: u64 = 128 * 1024 * 1024;
const MAX_DIR_FILES: usize = 3000;
const MAX_DIR_TOTAL_BYTES: usize = 64 * 1024 * 1024;
const MAX_DIR_DEPTH: usize = 10;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ArchiveEntrySummary {
    pub path: String,
    pub kind: String,
    pub size: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub compression: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub offset: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stored_size: Option<u64>,
}

pub struct NativePayload {
    pub data: Arc<[u8]>,
    pub image: Image,
    pub program: Program,
    pub triage: Value,
    pub extras: Value,
}

pub struct JsPayload {
    pub graph: AppGraph,
    pub files: Vec<AppFile>,
    pub raw_data: Option<Arc<[u8]>>,
    pub raw_kind: String,
    pub single_file: Option<Value>,
}

pub struct AndroidPayload {
    pub data: Arc<[u8]>,
    pub manifest: Option<Value>,
    pub signing: Option<Value>,
    pub dex_summary: Option<Value>,
    pub entries: Vec<ArchiveEntrySummary>,
}

pub struct ApplePayload {
    pub data: Arc<[u8]>,
    pub detail_kind: &'static str,
    pub detail: Value,
    pub native: Option<Box<NativePayload>>,
}

pub struct WasmPayload {
    pub data: Arc<[u8]>,
    pub report: Value,
    pub wat: String,
}

pub enum LoadedPayload {
    Native(Box<NativePayload>),
    JavaScript(Box<JsPayload>),
    Android(Box<AndroidPayload>),
    Apple(Box<ApplePayload>),
    Wasm(Box<WasmPayload>),
    Sqlite {
        data: Arc<[u8]>,
        overview: Value,
        tables: Vec<Value>,
    },
    Har {
        summary: Value,
        standin: Value,
        scripts_count: usize,
    },
    Pcap {
        summary: Value,
    },
    Archive {
        data: Arc<[u8]>,
        format: String,
        entries: Vec<ArchiveEntrySummary>,
        firmware: Option<Value>,
        packed_format: Option<String>,
        strings: Vec<Value>,
    },
    AiModel {
        report: Value,
    },
    Evm {
        report: Value,
    },
    Generic {
        data: Arc<[u8]>,
        strings: Vec<Value>,
        entropy: Vec<Value>,
    },
}

pub struct LoadedTarget {
    pub summary: TargetSummary,
    pub payload: LoadedPayload,
}

pub fn load_target(id: String, path: &Path) -> ReResult<LoadedTarget> {
    let canonical = path.canonicalize().map_err(|e| {
        if e.kind() == std::io::ErrorKind::NotFound {
            ReError::NotFound(path.display().to_string())
        } else {
            ReError::Io(e)
        }
    })?;
    let name = canonical
        .file_name()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| canonical.display().to_string());
    let path_str = canonical.to_string_lossy().into_owned();
    let opened_at = chrono::Utc::now().timestamp_millis();

    if canonical.is_dir() {
        return load_directory_target(id, canonical, name, path_str, opened_at);
    }

    let meta = fs::metadata(&canonical)?;
    if meta.len() > MAX_TARGET_BYTES {
        return Err(ReError::InvalidInput(format!(
            "file '{}' is {} bytes; RE in-memory cap is {} MB",
            canonical.display(),
            meta.len(),
            MAX_TARGET_BYTES / (1024 * 1024)
        )));
    }
    let bytes = fs::read(&canonical)?;
    let size = bytes.len() as u64;
    let sha256 = sha256_hex(&bytes);
    let data: Arc<[u8]> = Arc::from(bytes);
    let ext = canonical
        .extension()
        .and_then(|s| s.to_str())
        .map(str::to_ascii_lowercase)
        .unwrap_or_default();

    // 1. Electron ASAR archive
    if ext == "asar" || asar::looks_like_asar(&data) {
        return load_asar_target(id, name, path_str, sha256, size, data, opened_at);
    }

    // 2. Native executable / shared object / Mach-O / PE / ELF
    if let Ok(image) = Image::parse(Arc::clone(&data)) {
        return Ok(load_native_target(
            id, canonical, name, path_str, sha256, size, data, image, opened_at,
        ));
    }

    // 3. WebAssembly
    if ext == "wasm" || wasm::is_wasm(&data) {
        if let Ok(report) = wasm::inspect(&data) {
            let wat = wasm::to_wat(&data, 64_000)
                .map(|(text, _)| text)
                .unwrap_or_default();
            let report_val = serde_json::to_value(&report).unwrap_or(Value::Null);
            let funcs = report.functions.len();
            let imps = report.imports.len();
            let exps = report.exports.len();
            return Ok(LoadedTarget {
                summary: TargetSummary {
                    id,
                    name,
                    path: path_str,
                    sha256,
                    size,
                    kind: TargetKind::Wasm,
                    format: "wasm".into(),
                    arch: Some("wasm32".into()),
                    bits: 32,
                    entry: None,
                    summary: format!(
                        "WebAssembly module: {funcs} functions, {imps} imports, {exps} exports."
                    ),
                    languages: vec!["WebAssembly".into()],
                    stats: TargetStats {
                        functions: funcs,
                        imports: imps,
                        exports: exps,
                        ..Default::default()
                    },
                    mitigations: Value::Null,
                    notes: vec![],
                    opened_at,
                },
                payload: LoadedPayload::Wasm(Box::new(WasmPayload {
                    data,
                    report: report_val,
                    wat,
                })),
            });
        }
    }

    // 4. SQLite 3 database
    if sqlite::is_sqlite(&data) {
        if let Ok(db) = sqlite::SqliteDb::parse(&data) {
            let overview = db.overview();
            let tables: Vec<Value> = overview
                .schema
                .iter()
                .filter(|obj| obj.obj_type == "table")
                .map(|obj| {
                    let count = db.count_rows(obj.rootpage);
                    let cols = sqlite::parse_create_columns(&obj.sql);
                    json!({
                        "name": obj.name,
                        "rootpage": obj.rootpage,
                        "rowCount": count.count,
                        "bounded": count.bounded,
                        "columns": cols,
                        "sql": obj.sql,
                    })
                })
                .collect();
            let table_count = tables.len();
            let ov_val = serde_json::to_value(&overview).unwrap_or(Value::Null);
            return Ok(LoadedTarget {
                summary: TargetSummary {
                    id,
                    name,
                    path: path_str,
                    sha256,
                    size,
                    kind: TargetKind::Sqlite,
                    format: "sqlite3".into(),
                    arch: None,
                    bits: 0,
                    entry: None,
                    summary: format!(
                        "SQLite {} database ({table_count} tables, page size {}).",
                        overview.header.sqlite_version, overview.header.page_size
                    ),
                    languages: vec!["SQLite".into()],
                    stats: TargetStats {
                        tables: table_count,
                        ..Default::default()
                    },
                    mitigations: Value::Null,
                    notes: overview.integrity_notes.clone(),
                    opened_at,
                },
                payload: LoadedPayload::Sqlite {
                    data,
                    overview: ov_val,
                    tables,
                },
            });
        }
    }

    // 5. ZIP / APK / IPA / JAR / Electron/Web ZIP
    if matches!(ext.as_str(), "apk" | "zip" | "jar" | "ipa" | "msix" | "hap")
        || zip::looks_like_zip(&data)
    {
        if ext == "apk" || zip_has_entry(&data, "AndroidManifest.xml") {
            return load_apk_target(id, name, path_str, sha256, size, data, opened_at);
        }
        return load_zip_target(id, name, path_str, sha256, size, data, opened_at);
    }

    // 6. HAR HTTP Archive
    if ext == "har" {
        if let Ok(har_parsed) = har::parse(&data, 2000) {
            let summary = craft_anything_analysis::web_har::inspect_har(
                &data,
                &craft_anything_analysis::web_har::HarOptions {
                    limit: 200,
                    max_entries: 2000,
                    ..Default::default()
                },
            )
            .unwrap_or_else(|e| json!({ "error": e }));
            let standin = serde_json::to_value(craft_anything_analysis::standin::build(
                &har_parsed,
                &Default::default(),
            ))
            .unwrap_or(Value::Null);
            let scripts_count = craft_anything_analysis::web_scripts::scripts_from_har(&data, 2000)
                .map(|s| s.len())
                .unwrap_or(0);
            let req_count = har_parsed.entries.len();
            return Ok(LoadedTarget {
                summary: TargetSummary {
                    id,
                    name,
                    path: path_str,
                    sha256,
                    size,
                    kind: TargetKind::Har,
                    format: "har".into(),
                    arch: None,
                    bits: 0,
                    entry: None,
                    summary: format!(
                        "HTTP Archive (HAR): {req_count} recorded requests, {scripts_count} inline JS captures + Stand-In mock ready."
                    ),
                    languages: vec!["HTTP/JSON".into()],
                    stats: TargetStats {
                        requests: req_count,
                        ..Default::default()
                    },
                    mitigations: Value::Null,
                    notes: vec![],
                    opened_at,
                },
                payload: LoadedPayload::Har {
                    summary,
                    standin,
                    scripts_count,
                },
            });
        }
    }

    // 7. PCAP / PCAPNG capture
    if matches!(ext.as_str(), "pcap" | "pcapng" | "cap") || pcap::is_capture(&data) {
        if let Ok(cap_sum) = pcap::summarize(&data, &|| false) {
            let val = serde_json::to_value(&cap_sum).unwrap_or(Value::Null);
            let pkts = cap_sum.packets;
            let flows = cap_sum.flows.len();
            return Ok(LoadedTarget {
                summary: TargetSummary {
                    id,
                    name,
                    path: path_str,
                    sha256,
                    size,
                    kind: TargetKind::Pcap,
                    format: cap_sum.format.to_string(),
                    arch: None,
                    bits: 0,
                    entry: None,
                    summary: format!(
                        "{} network capture: {pkts} packets across {flows} flows.",
                        cap_sum.format
                    ),
                    languages: vec!["Network Capture".into()],
                    stats: TargetStats {
                        requests: flows,
                        ..Default::default()
                    },
                    mitigations: Value::Null,
                    notes: vec![],
                    opened_at,
                },
                payload: LoadedPayload::Pcap { summary: val },
            });
        }
    }

    // 8. AI Model (GGUF / Safetensors)
    if matches!(ext.as_str(), "gguf" | "safetensors") || ai_model::looks_like_model(&data) {
        if let Ok(rep) = ai_model::parse(&data, size) {
            let arch = rep.architecture.clone().unwrap_or_else(|| "unknown".into());
            let params = ai_model::plain_count(rep.parameters);
            let val = serde_json::to_value(&rep).unwrap_or(Value::Null);
            return Ok(LoadedTarget {
                summary: TargetSummary {
                    id,
                    name,
                    path: path_str,
                    sha256,
                    size,
                    kind: TargetKind::AiModel,
                    format: format!("{:?}", rep.format).to_ascii_lowercase(),
                    arch: Some(arch.clone()),
                    bits: 0,
                    entry: None,
                    summary: format!(
                        "AI Model ({arch}, ~{params} parameters, {} tensors).",
                        rep.tensors_read
                    ),
                    languages: vec!["AI Model Weights".into()],
                    stats: TargetStats::default(),
                    mitigations: Value::Null,
                    notes: rep.warnings,
                    opened_at,
                },
                payload: LoadedPayload::AiModel { report: val },
            });
        }
    }

    // 9. Android DEX / AXML standalone
    if dex::is_dex(&data) {
        if let Ok(parsed) = dex::parse(&data) {
            let val = json!({
                "header": parsed.header,
                "stringsCount": parsed.strings.len(),
                "classesCount": parsed.classes.len(),
                "classes": parsed.classes.iter().take(500).map(|c| format!("{c:?}")).collect::<Vec<_>>(),
                "strings": parsed.strings.iter().take(500).collect::<Vec<_>>(),
                "warnings": parsed.warnings,
            });
            return Ok(LoadedTarget {
                summary: TargetSummary {
                    id,
                    name,
                    path: path_str,
                    sha256,
                    size,
                    kind: TargetKind::Android,
                    format: "dex".into(),
                    arch: Some("dalvik".into()),
                    bits: 32,
                    entry: None,
                    summary: format!(
                        "Dalvik DEX bytecode: {} classes, {} strings.",
                        parsed.classes.len(),
                        parsed.strings.len()
                    ),
                    languages: vec!["Dalvik/Android".into()],
                    stats: TargetStats {
                        functions: parsed.classes.len(),
                        strings: parsed.strings.len(),
                        ..Default::default()
                    },
                    mitigations: Value::Null,
                    notes: parsed.warnings,
                    opened_at,
                },
                payload: LoadedPayload::Android(Box::new(AndroidPayload {
                    data,
                    manifest: None,
                    signing: None,
                    dex_summary: Some(val),
                    entries: Vec::new(),
                })),
            });
        }
    }
    if ext == "xml" {
        if let Ok(doc) = axml::parse(&data) {
            let man = axml::manifest(&doc);
            let pkg = man
                .package
                .clone()
                .unwrap_or_else(|| "android.manifest".into());
            let val = serde_json::to_value(&man).unwrap_or(Value::Null);
            return Ok(LoadedTarget {
                summary: TargetSummary {
                    id,
                    name,
                    path: path_str,
                    sha256,
                    size,
                    kind: TargetKind::Android,
                    format: "axml".into(),
                    arch: None,
                    bits: 0,
                    entry: None,
                    summary: format!(
                        "Android binary manifest ({pkg}): {} permissions, {} components.",
                        man.uses_permissions.len(),
                        man.components.len()
                    ),
                    languages: vec!["Android AXML".into()],
                    stats: TargetStats::default(),
                    mitigations: Value::Null,
                    notes: vec![],
                    opened_at,
                },
                payload: LoadedPayload::Android(Box::new(AndroidPayload {
                    data,
                    manifest: Some(val),
                    signing: None,
                    dex_summary: None,
                    entries: Vec::new(),
                })),
            });
        }
    }

    // 10. Apple Plist / CAR / KeyedArchive / Nib
    if ext == "car" || car::is_bom(&data) {
        if let Ok(asset) = car::parse(&data) {
            let val = serde_json::to_value(&asset).unwrap_or(Value::Null);
            return Ok(LoadedTarget {
                summary: TargetSummary {
                    id,
                    name,
                    path: path_str,
                    sha256,
                    size,
                    kind: TargetKind::AppleBundle,
                    format: "car".into(),
                    arch: None,
                    bits: 0,
                    entry: None,
                    summary: format!(
                        "Apple Asset Catalog (.car): {} renditions.",
                        asset.renditions.len()
                    ),
                    languages: vec!["Apple AssetCatalog".into()],
                    stats: TargetStats::default(),
                    mitigations: Value::Null,
                    notes: vec![],
                    opened_at,
                },
                payload: LoadedPayload::Apple(Box::new(ApplePayload {
                    data,
                    detail_kind: "car",
                    detail: val,
                    native: None,
                })),
            });
        }
    }
    if ext == "nib" || nib::is_nib_archive(&data) {
        if let Ok(doc) = nib::parse(&data) {
            let val = serde_json::to_value(&doc).unwrap_or(Value::Null);
            return Ok(LoadedTarget {
                summary: TargetSummary {
                    id,
                    name,
                    path: path_str,
                    sha256,
                    size,
                    kind: TargetKind::AppleBundle,
                    format: "nib".into(),
                    arch: None,
                    bits: 0,
                    entry: None,
                    summary: format!(
                        "Apple Interface Builder (.nib): {} objects.",
                        doc.objects.len()
                    ),
                    languages: vec!["Apple Nib".into()],
                    stats: TargetStats::default(),
                    mitigations: Value::Null,
                    notes: vec![],
                    opened_at,
                },
                payload: LoadedPayload::Apple(Box::new(ApplePayload {
                    data,
                    detail_kind: "nib",
                    detail: val,
                    native: None,
                })),
            });
        }
    }
    if ext == "plist" || plist::looks_like_plist(&data) {
        if let Ok(pv) = plist::parse(&data) {
            let (detail_kind, detail) = if keyed_archive::is_keyed_archive(&pv) {
                if let Ok(ka) = keyed_archive::from_plist(&pv) {
                    (
                        "keyed_archive",
                        json!({
                            "archiver": ka.archiver,
                            "version": ka.version,
                            "top": ka.top,
                            "rows": ka.rows_page(0, 500),
                        }),
                    )
                } else {
                    ("plist", pv.to_json())
                }
            } else {
                ("plist", pv.to_json())
            };
            return Ok(LoadedTarget {
                summary: TargetSummary {
                    id,
                    name,
                    path: path_str,
                    sha256,
                    size,
                    kind: TargetKind::AppleBundle,
                    format: detail_kind.into(),
                    arch: None,
                    bits: 0,
                    entry: None,
                    summary: format!("Apple {detail_kind} property list."),
                    languages: vec!["Apple Plist".into()],
                    stats: TargetStats::default(),
                    mitigations: Value::Null,
                    notes: vec![],
                    opened_at,
                },
                payload: LoadedPayload::Apple(Box::new(ApplePayload {
                    data,
                    detail_kind,
                    detail,
                    native: None,
                })),
            });
        }
    }

    // 11. EVM bytecode
    if matches!(ext.as_str(), "evm" | "bin-runtime") {
        if let Ok(iface) = evm::analyze(&data) {
            let fn_count = iface.functions.len();
            let val = serde_json::to_value(&iface).unwrap_or(Value::Null);
            return Ok(LoadedTarget {
                summary: TargetSummary {
                    id,
                    name,
                    path: path_str,
                    sha256,
                    size,
                    kind: TargetKind::Evm,
                    format: "evm".into(),
                    arch: Some("evm".into()),
                    bits: 256,
                    entry: Some("0x0".into()),
                    summary: format!("Ethereum EVM bytecode: {fn_count} function selectors."),
                    languages: vec!["EVM".into()],
                    stats: TargetStats {
                        functions: fn_count,
                        ..Default::default()
                    },
                    mitigations: Value::Null,
                    notes: vec![],
                    opened_at,
                },
                payload: LoadedPayload::Evm { report: val },
            });
        }
    }

    // 12. JavaScript / TypeScript / HTML source
    if matches!(
        ext.as_str(),
        "js" | "mjs" | "cjs" | "ts" | "tsx" | "jsx" | "html" | "htm"
    ) {
        return load_single_js_target(id, name, path_str, sha256, size, data, opened_at);
    }

    // 13. TAR / CPIO / Packed carrier / Firmware
    if tarcpio::tar_header_ok(&data) || matches!(ext.as_str(), "tar") {
        if let Some(listing) = tarcpio::tar(&data, 10_000) {
            if !listing.members.is_empty() {
                let entries: Vec<ArchiveEntrySummary> = listing
                    .members
                    .iter()
                    .map(|m| ArchiveEntrySummary {
                        path: m.name.clone(),
                        kind: format!("{:?}", m.kind).to_ascii_lowercase(),
                        size: m.size,
                        compression: Some("none".into()),
                        offset: Some(m.data_offset),
                        stored_size: Some(m.size),
                    })
                    .collect();
                let count = entries.len();
                return Ok(LoadedTarget {
                    summary: TargetSummary {
                        id,
                        name,
                        path: path_str,
                        sha256,
                        size,
                        kind: TargetKind::Archive,
                        format: "tar".into(),
                        arch: None,
                        bits: 0,
                        entry: None,
                        summary: format!("TAR archive with {count} members."),
                        languages: vec!["Archive".into()],
                        stats: TargetStats {
                            archive_entries: count,
                            ..Default::default()
                        },
                        mitigations: Value::Null,
                        notes: listing.warnings,
                        opened_at,
                    },
                    payload: LoadedPayload::Archive {
                        data,
                        format: "tar".into(),
                        entries,
                        firmware: None,
                        packed_format: None,
                        strings: Vec::new(),
                    },
                });
            }
        }
    }

    if let Some(reader) = packed::detect(&data) {
        if let Ok(listing) = reader.list(&data) {
            let entries: Vec<ArchiveEntrySummary> = listing
                .entries
                .iter()
                .map(|e| ArchiveEntrySummary {
                    path: e.path.clone(),
                    kind: e.kind.clone().unwrap_or_else(|| "file".into()),
                    size: e.size.unwrap_or(e.stored_size),
                    compression: Some(format!("{:?}", e.compression).to_ascii_lowercase()),
                    offset: Some(e.offset),
                    stored_size: Some(e.stored_size),
                })
                .collect();
            let count = entries.len();
            let pf = reader.id().to_string();
            return Ok(LoadedTarget {
                summary: TargetSummary {
                    id,
                    name,
                    path: path_str,
                    sha256,
                    size,
                    kind: TargetKind::Archive,
                    format: pf.clone(),
                    arch: None,
                    bits: 0,
                    entry: None,
                    summary: format!("{} ({count} packed members).", reader.title()),
                    languages: vec![reader.title().to_string()],
                    stats: TargetStats {
                        archive_entries: count,
                        ..Default::default()
                    },
                    mitigations: Value::Null,
                    notes: listing.notes,
                    opened_at,
                },
                payload: LoadedPayload::Archive {
                    data,
                    format: pf.clone(),
                    entries,
                    firmware: None,
                    packed_format: Some(pf),
                    strings: Vec::new(),
                },
            });
        }
    }

    // 14. Firmware / Generic binary fallback (strings + firmware signature scan + entropy map)
    let fw = firmware::scan(&data, &firmware::ScanOptions::default(), &|| false);
    let found_strings = raw_strings::extract(&data, 0, 5, 2000);
    let str_vals: Vec<Value> = found_strings
        .iter()
        .filter_map(|s| serde_json::to_value(s).ok())
        .collect();
    let (ent, _) = firmware::entropy_map(&data, (data.len() / 64).max(256), 128);
    let ent_vals: Vec<Value> = ent
        .iter()
        .filter_map(|e| serde_json::to_value(e).ok())
        .collect();
    let str_len = str_vals.len();

    if !fw.regions.is_empty() {
        let regions_len = fw.regions.len();
        let fw_val = serde_json::to_value(&fw).unwrap_or(Value::Null);
        return Ok(LoadedTarget {
            summary: TargetSummary {
                id,
                name,
                path: path_str,
                sha256,
                size,
                kind: TargetKind::Archive,
                format: "firmware".into(),
                arch: None,
                bits: 0,
                entry: None,
                summary: format!(
                    "Firmware/container image: {regions_len} embedded region(s), {str_len} strings."
                ),
                languages: vec!["Firmware".into()],
                stats: TargetStats {
                    strings: str_len,
                    archive_entries: regions_len,
                    ..Default::default()
                },
                mitigations: Value::Null,
                notes: vec![],
                opened_at,
            },
            payload: LoadedPayload::Archive {
                data,
                format: "firmware".into(),
                entries: Vec::new(),
                firmware: Some(fw_val),
                packed_format: None,
                strings: str_vals,
            },
        });
    }

    Ok(LoadedTarget {
        summary: TargetSummary {
            id,
            name,
            path: path_str,
            sha256,
            size,
            kind: TargetKind::Generic,
            format: "raw".into(),
            arch: None,
            bits: 0,
            entry: None,
            summary: format!("Raw artifact ({size} bytes, {str_len} printable strings)."),
            languages: vec![],
            stats: TargetStats {
                strings: str_len,
                ..Default::default()
            },
            mitigations: Value::Null,
            notes: vec![],
            opened_at,
        },
        payload: LoadedPayload::Generic {
            data,
            strings: str_vals,
            entropy: ent_vals,
        },
    })
}

#[allow(clippy::too_many_arguments)]
fn load_native_target(
    id: String,
    canonical: PathBuf,
    name: String,
    path_str: String,
    sha256: String,
    size: u64,
    data: Arc<[u8]>,
    image: Image,
    opened_at: i64,
) -> LoadedTarget {
    let program =
        Program::analyze(&image, &DisasmLimits::default(), &NoControl).unwrap_or_else(|_| {
            Program::analyze(
                &image,
                &DisasmLimits {
                    max_functions: 1,
                    ..Default::default()
                },
                &NoControl,
            )
            .unwrap_or_else(|_| {
                let empty = Image::raw(Arc::from([]), craft_anything_formats::Arch::X86_64, 0);
                Program::analyze(&empty, &DisasmLimits::default(), &NoControl)
                    .unwrap_or_else(|_| unreachable!())
            })
        });

    let mut beside = Vec::new();
    if let Some(parent) = canonical.parent() {
        for ff in native::flutter_files_beside(image.bin.format) {
            let candidate = parent.join(ff.path);
            if (ff.dir && candidate.is_dir()) || (!ff.dir && candidate.is_file()) {
                beside.push((*ff, candidate.to_string_lossy().into_owned()));
            }
        }
    }
    let triage_rep = native::triage_beside(&image.bin, &data, &name, &beside);
    let hints = craft_anything_formats::hints::detect(&image.bin, &data);
    let langs: Vec<String> = hints.iter().map(|h| h.label.clone()).collect();

    let mut extras = serde_json::Map::new();
    if hints.iter().any(|h| h.id == "go") {
        if let Ok(gr) = go::inspect(&data, Some(image.bin.arch.name())) {
            extras.insert("go".into(), serde_json::to_value(gr).unwrap_or(Value::Null));
        }
    }
    if hints.iter().any(|h| h.id == "rust") {
        extras.insert(
            "rust".into(),
            serde_json::to_value(rust_bin::inspect(&data, Some(&image.bin))).unwrap_or(Value::Null),
        );
    }
    if image.bin.format == craft_anything_formats::Format::MachO {
        extras.insert(
            "objcClasses".into(),
            native::objc_classes(&image, "").result,
        );
        extras.insert(
            "objcProtocols".into(),
            native::objc_protocols(&image).result,
        );
        extras.insert(
            "swiftTypes".into(),
            native::swift_types(&image.bin, None, None).result,
        );
    }
    if let Some(packed_reader) = packed::detect(&data) {
        if let Ok(listing) = packed_reader.list(&data) {
            extras.insert(
                "packed".into(),
                json!({
                    "format": packed_reader.id(),
                    "title": packed_reader.title(),
                    "entriesCount": listing.entries.len(),
                    "entries": listing.entries.iter().take(200).collect::<Vec<_>>(),
                }),
            );
        }
    }

    let summary = TargetSummary {
        id,
        name,
        path: path_str,
        sha256,
        size,
        kind: TargetKind::Native,
        format: image.bin.format.plain().to_ascii_lowercase(),
        arch: Some(image.bin.arch_name.clone()),
        bits: u16::from(image.bin.bits),
        entry: image.bin.entry.map(|a| format!("{a:#x}")),
        summary: triage_rep.summary.clone(),
        languages: langs,
        stats: TargetStats {
            functions: program.functions.len(),
            strings: program.strings.len(),
            imports: image.bin.imports.len(),
            exports: image.bin.exports.len(),
            ..Default::default()
        },
        mitigations: serde_json::to_value(&image.bin.mitigations).unwrap_or(Value::Null),
        notes: image.bin.warnings.clone(),
        opened_at,
    };

    LoadedTarget {
        summary,
        payload: LoadedPayload::Native(Box::new(NativePayload {
            data,
            image,
            program,
            triage: triage_rep.result,
            extras: Value::Object(extras),
        })),
    }
}

fn load_asar_target(
    id: String,
    name: String,
    path_str: String,
    sha256: String,
    size: u64,
    data: Arc<[u8]>,
    opened_at: i64,
) -> ReResult<LoadedTarget> {
    let archive = asar::parse(&data, 20_000).map_err(|e| {
        ReError::Format(craft_anything_formats::FormatError::Malformed(
            e.to_string(),
        ))
    })?;
    let mut files = Vec::new();
    let mut listing = Vec::new();
    let mut total = 0usize;
    for entry in &archive.entries {
        if entry.kind == asar::AsarKind::File && !entry.unpacked {
            listing.push((entry.path.clone(), entry.size));
            if total < MAX_DIR_TOTAL_BYTES && is_js_or_manifest(&entry.path) {
                if let Some(slice) = asar::file_bytes(&data, &archive, entry) {
                    total += slice.len();
                    files.push(AppFile {
                        path: entry.path.clone(),
                        bytes: slice.to_vec(),
                    });
                }
            }
        }
    }
    let input = AppInput {
        label: name.clone(),
        format: "asar".into(),
        files: files.clone(),
        listing,
        notes: archive.rejected_names,
    };
    let graph = analyze_application(&input, &AppOptions::default(), &|| false).unwrap_or_default();
    Ok(build_js_loaded_target(
        id,
        name,
        path_str,
        sha256,
        size,
        graph,
        files,
        Some(data),
        "asar",
        None,
        opened_at,
    ))
}

fn load_apk_target(
    id: String,
    name: String,
    path_str: String,
    sha256: String,
    size: u64,
    data: Arc<[u8]>,
    opened_at: i64,
) -> ReResult<LoadedTarget> {
    let z = zip::parse(&data, 20_000).map_err(|e| {
        ReError::Format(craft_anything_formats::FormatError::Malformed(
            e.to_string(),
        ))
    })?;
    let entries: Vec<ArchiveEntrySummary> = z
        .entries
        .iter()
        .map(|e| ArchiveEntrySummary {
            path: e.name.clone(),
            kind: if e.is_dir {
                "dir".into()
            } else {
                "file".into()
            },
            size: e.uncompressed_size,
            compression: Some(e.method_name().into()),
            offset: None,
            stored_size: Some(e.compressed_size),
        })
        .collect();

    let manifest = z
        .entries
        .iter()
        .find(|e| e.name == "AndroidManifest.xml")
        .and_then(|e| zip::read_entry(&data, e, 4 * 1024 * 1024).ok())
        .and_then(|b| axml::parse(&b).ok())
        .map(|doc| axml::manifest(&doc));

    let dex_summary = z
        .entries
        .iter()
        .find(|e| e.name == "classes.dex")
        .and_then(|e| zip::read_entry(&data, e, 32 * 1024 * 1024).ok())
        .and_then(|b| {
            dex::parse(&b).ok().map(|d| {
                json!({
                    "header": d.header,
                    "stringsCount": d.strings.len(),
                    "classesCount": d.classes.len(),
                    "classes": d.classes.iter().take(400).map(|c| format!("{c:?}")).collect::<Vec<_>>(),
                    "warnings": d.warnings,
                })
            })
        });

    let signing = apk_sign::parse(&data).map(|s| serde_json::to_value(s).unwrap_or(Value::Null));
    let pkg = manifest
        .as_ref()
        .and_then(|m| m.package.clone())
        .unwrap_or_else(|| name.clone());
    let perm_count = manifest
        .as_ref()
        .map(|m| m.uses_permissions.len())
        .unwrap_or(0);
    let comp_count = manifest.as_ref().map(|m| m.components.len()).unwrap_or(0);
    let entry_count = entries.len();
    let manifest_val = manifest.and_then(|m| serde_json::to_value(m).ok());

    Ok(LoadedTarget {
        summary: TargetSummary {
            id,
            name,
            path: path_str,
            sha256,
            size,
            kind: TargetKind::Android,
            format: "apk".into(),
            arch: Some("android".into()),
            bits: 0,
            entry: None,
            summary: format!(
                "Android APK ({pkg}): {entry_count} files, {perm_count} permissions, {comp_count} components."
            ),
            languages: vec!["Android".into()],
            stats: TargetStats {
                archive_entries: entry_count,
                ..Default::default()
            },
            mitigations: Value::Null,
            notes: vec![],
            opened_at,
        },
        payload: LoadedPayload::Android(Box::new(AndroidPayload {
            data,
            manifest: manifest_val,
            signing,
            dex_summary,
            entries,
        })),
    })
}

fn load_zip_target(
    id: String,
    name: String,
    path_str: String,
    sha256: String,
    size: u64,
    data: Arc<[u8]>,
    opened_at: i64,
) -> ReResult<LoadedTarget> {
    let z = zip::parse(&data, 20_000).map_err(|e| {
        ReError::Format(craft_anything_formats::FormatError::Malformed(
            e.to_string(),
        ))
    })?;
    let entries: Vec<ArchiveEntrySummary> = z
        .entries
        .iter()
        .map(|e| ArchiveEntrySummary {
            path: e.name.clone(),
            kind: if e.is_dir {
                "dir".into()
            } else {
                "file".into()
            },
            size: e.uncompressed_size,
            compression: Some(e.method_name().into()),
            offset: None,
            stored_size: Some(e.compressed_size),
        })
        .collect();

    let js_like_count = z
        .entries
        .iter()
        .filter(|e| !e.is_dir && is_js_or_manifest(&e.name))
        .count();
    if js_like_count >= 2 || z.entries.iter().any(|e| e.name.ends_with("package.json")) {
        let mut files = Vec::new();
        let mut listing = Vec::new();
        let mut total = 0usize;
        for e in &z.entries {
            if !e.is_dir {
                listing.push((e.name.clone(), e.uncompressed_size));
                if total < MAX_DIR_TOTAL_BYTES
                    && is_js_or_manifest(&e.name)
                    && e.uncompressed_size <= 8 * 1024 * 1024
                {
                    if let Ok(buf) = zip::read_entry(&data, e, 8 * 1024 * 1024) {
                        total += buf.len();
                        files.push(AppFile {
                            path: e.name.clone(),
                            bytes: buf,
                        });
                    }
                }
            }
        }
        let input = AppInput {
            label: name.clone(),
            format: "zip".into(),
            files: files.clone(),
            listing,
            notes: Vec::new(),
        };
        let graph =
            analyze_application(&input, &AppOptions::default(), &|| false).unwrap_or_default();
        return Ok(build_js_loaded_target(
            id,
            name,
            path_str,
            sha256,
            size,
            graph,
            files,
            Some(data),
            "zip",
            None,
            opened_at,
        ));
    }

    let count = entries.len();
    Ok(LoadedTarget {
        summary: TargetSummary {
            id,
            name,
            path: path_str,
            sha256,
            size,
            kind: TargetKind::Archive,
            format: "zip".into(),
            arch: None,
            bits: 0,
            entry: None,
            summary: format!("ZIP archive with {count} entries."),
            languages: vec!["Archive".into()],
            stats: TargetStats {
                archive_entries: count,
                ..Default::default()
            },
            mitigations: Value::Null,
            notes: vec![],
            opened_at,
        },
        payload: LoadedPayload::Archive {
            data,
            format: "zip".into(),
            entries,
            firmware: None,
            packed_format: None,
            strings: Vec::new(),
        },
    })
}

fn load_single_js_target(
    id: String,
    name: String,
    path_str: String,
    sha256: String,
    size: u64,
    data: Arc<[u8]>,
    opened_at: i64,
) -> ReResult<LoadedTarget> {
    let text = String::from_utf8_lossy(&data);
    let single =
        serde_json::to_value(analyze_js(&name, &text, &JsLimits::default())).unwrap_or(Value::Null);
    let files = vec![AppFile {
        path: name.clone(),
        bytes: data.to_vec(),
    }];
    let input = AppInput {
        label: name.clone(),
        format: "file".into(),
        files: files.clone(),
        listing: vec![(name.clone(), size)],
        notes: vec![],
    };
    let graph = analyze_application(&input, &AppOptions::default(), &|| false).unwrap_or_default();
    Ok(build_js_loaded_target(
        id,
        name,
        path_str,
        sha256,
        size,
        graph,
        files,
        Some(data),
        "file",
        Some(single),
        opened_at,
    ))
}

fn load_directory_target(
    id: String,
    canonical: PathBuf,
    name: String,
    path_str: String,
    opened_at: i64,
) -> ReResult<LoadedTarget> {
    // Check if directory contains an Electron `resources/app.asar` first!
    let asar_candidate = canonical.join("resources").join("app.asar");
    if asar_candidate.is_file() {
        return load_target(id, &asar_candidate);
    }
    let macos_asar = canonical
        .join("Contents")
        .join("Resources")
        .join("app.asar");
    if macos_asar.is_file() {
        return load_target(id, &macos_asar);
    }

    let mut files = Vec::new();
    let mut listing = Vec::new();
    let mut total_bytes = 0usize;
    let mut visited = 0usize;
    walk_js_dir(
        &canonical,
        &canonical,
        0,
        &mut visited,
        &mut total_bytes,
        &mut files,
        &mut listing,
    );

    let sha_seed = listing
        .iter()
        .map(|(p, sz)| format!("{p}:{sz}"))
        .collect::<Vec<_>>()
        .join("\n");
    let sha256 = sha256_hex(sha_seed.as_bytes());
    let total_size: u64 = listing.iter().map(|(_, s)| *s).sum();

    let input = AppInput {
        label: name.clone(),
        format: "directory".into(),
        files: files.clone(),
        listing,
        notes: vec![],
    };
    let graph = analyze_application(&input, &AppOptions::default(), &|| false).unwrap_or_default();
    Ok(build_js_loaded_target(
        id,
        name,
        path_str,
        sha256,
        total_size,
        graph,
        files,
        None,
        "directory",
        None,
        opened_at,
    ))
}

#[allow(clippy::too_many_arguments)]
fn build_js_loaded_target(
    id: String,
    name: String,
    path_str: String,
    sha256: String,
    size: u64,
    graph: AppGraph,
    files: Vec<AppFile>,
    raw_data: Option<Arc<[u8]>>,
    raw_kind: &str,
    single_file: Option<Value>,
    opened_at: i64,
) -> LoadedTarget {
    let mut langs = graph.bundlers.clone();
    if !langs.iter().any(|x| x.eq_ignore_ascii_case("JavaScript")) {
        langs.insert(0, format!("{} ({})", graph.app_kind, raw_kind));
    }
    let summary_text = format!(
        "{} ({raw_kind}): {} modules, {} IPC channels, {} endpoints, {} routes, {} source maps.",
        graph.app_kind,
        graph.modules.len(),
        graph.ipc.len(),
        graph.endpoints.len(),
        graph.routes.len(),
        graph.source_maps.len()
    );
    let stats = TargetStats {
        modules: graph.modules.len(),
        endpoints: graph.endpoints.len(),
        ipc_channels: graph.ipc.len(),
        archive_entries: files.len(),
        ..Default::default()
    };
    LoadedTarget {
        summary: TargetSummary {
            id,
            name,
            path: path_str,
            sha256,
            size,
            kind: TargetKind::JavaScript,
            format: raw_kind.into(),
            arch: None,
            bits: 0,
            entry: graph.entry_points.main.clone(),
            summary: summary_text,
            languages: langs,
            stats,
            mitigations: Value::Null,
            notes: graph.limitations.iter().map(|(_, m)| m.clone()).collect(),
            opened_at,
        },
        payload: LoadedPayload::JavaScript(Box::new(JsPayload {
            graph,
            files,
            raw_data,
            raw_kind: raw_kind.to_string(),
            single_file,
        })),
    }
}

fn walk_js_dir(
    root: &Path,
    dir: &Path,
    depth: usize,
    visited: &mut usize,
    total_bytes: &mut usize,
    files: &mut Vec<AppFile>,
    listing: &mut Vec<(String, u64)>,
) {
    if depth > MAX_DIR_DEPTH || *visited >= MAX_DIR_FILES {
        return;
    }
    let Ok(rd) = fs::read_dir(dir) else {
        return;
    };
    for entry in rd.flatten() {
        if *visited >= MAX_DIR_FILES {
            break;
        }
        let fname = entry.file_name();
        let name = fname.to_string_lossy();
        if name.starts_with('.')
            || matches!(
                name.as_ref(),
                "node_modules" | "target" | "dist-electron" | ".git"
            )
        {
            continue;
        }
        let path = entry.path();
        let Ok(rel) = path.strip_prefix(root) else {
            continue;
        };
        let rel_str = rel.to_string_lossy().replace('\\', "/");
        let Ok(meta) = entry.metadata() else {
            continue;
        };
        if meta.file_type().is_symlink() {
            continue;
        }
        if meta.is_dir() {
            walk_js_dir(root, &path, depth + 1, visited, total_bytes, files, listing);
        } else if meta.is_file() {
            *visited += 1;
            let len = meta.len();
            listing.push((rel_str.clone(), len));
            if is_js_or_manifest(&rel_str)
                && len <= 4 * 1024 * 1024
                && *total_bytes < MAX_DIR_TOTAL_BYTES
            {
                if let Ok(bytes) = fs::read(&path) {
                    *total_bytes += bytes.len();
                    files.push(AppFile {
                        path: rel_str,
                        bytes,
                    });
                }
            }
        }
    }
}

fn is_js_or_manifest(path: &str) -> bool {
    let l = path.to_ascii_lowercase();
    l.ends_with(".js")
        || l.ends_with(".mjs")
        || l.ends_with(".cjs")
        || l.ends_with(".ts")
        || l.ends_with(".tsx")
        || l.ends_with(".jsx")
        || l.ends_with(".html")
        || l.ends_with(".htm")
        || l.ends_with(".map")
        || l.ends_with("package.json")
        || l.ends_with(".css")
}

pub fn renames_map(ann: &TargetAnnotations) -> BTreeMap<u64, String> {
    let mut out = BTreeMap::new();
    for (k, v) in &ann.renames {
        if let Some(addr) = parse_addr(k) {
            out.insert(addr, v.clone());
        }
    }
    out
}

pub fn parse_addr(raw: &str) -> Option<u64> {
    let s = raw.trim();
    if let Some(hex) = s.strip_prefix("0x").or_else(|| s.strip_prefix("0X")) {
        return u64::from_str_radix(hex, 16).ok();
    }
    if s.chars().all(|c| c.is_ascii_hexdigit()) && s.chars().any(|c| c.is_ascii_alphabetic()) {
        return u64::from_str_radix(s, 16).ok();
    }
    s.parse::<u64>().ok()
}

pub fn resolve_function<'a>(
    nat: &'a NativePayload,
    renames: &BTreeMap<u64, String>,
    query_or_addr: &str,
) -> Option<&'a Function> {
    let q = query_or_addr.trim();
    if let Some(addr) = parse_addr(q) {
        if let Some(f) = nat.program.functions.get(&addr) {
            return Some(f);
        }
        if let Some(f) = nat.program.function_containing(addr) {
            return Some(f);
        }
    }
    if let Some(addr) = native::resolve_name(&nat.program, renames, q) {
        return nat.program.functions.get(&addr);
    }
    let ql = q.to_ascii_lowercase();
    nat.program.functions.values().find(|f| {
        f.name.to_ascii_lowercase().contains(&ql)
            || renames
                .get(&f.entry)
                .is_some_and(|r| r.to_ascii_lowercase().contains(&ql))
    })
}

pub fn require_native(target: &LoadedTarget) -> ReResult<&NativePayload> {
    match &target.payload {
        LoadedPayload::Native(n) => Ok(n),
        LoadedPayload::Apple(a) => a.native.as_deref().ok_or_else(|| {
            ReError::InvalidInput("target does not contain native machine code".into())
        }),
        _ => Err(ReError::InvalidInput(format!(
            "target '{}' ({:?}) is not a native binary",
            target.summary.name, target.summary.kind
        ))),
    }
}

pub fn require_js(target: &LoadedTarget) -> ReResult<&JsPayload> {
    match &target.payload {
        LoadedPayload::JavaScript(j) => Ok(j),
        _ => Err(ReError::InvalidInput(format!(
            "target '{}' ({:?}) is not a JavaScript/Electron/web bundle",
            target.summary.name, target.summary.kind
        ))),
    }
}

pub fn triage_report(target: &LoadedTarget) -> ReResult<Value> {
    match &target.payload {
        LoadedPayload::Native(n) => {
            let ov = native::overview(&n.image, &n.program, &target.summary.name);
            Ok(json!({
                "summary": ov.summary,
                "triage": n.triage,
                "overview": ov.result,
                "extras": n.extras,
                "limitations": ov.limitations,
            }))
        }
        LoadedPayload::JavaScript(j) => {
            let exps = candidate_expectations(&j.graph);
            Ok(json!({
                "summary": target.summary.summary,
                "appKind": j.graph.app_kind,
                "entryPoints": j.graph.entry_points,
                "bundlers": j.graph.bundlers,
                "ipcCount": j.graph.ipc.len(),
                "endpointsCount": j.graph.endpoints.len(),
                "routesCount": j.graph.routes.len(),
                "modulesCount": j.graph.modules.len(),
                "sourceMapsCount": j.graph.source_maps.len(),
                "nativeModules": j.graph.native_modules,
                "vendors": j.graph.vendors,
                "expectationsPreview": exps.into_iter().take(20).collect::<Vec<_>>(),
            }))
        }
        _ => format_detail(target),
    }
}

pub fn list_functions(
    target: &LoadedTarget,
    renames: &BTreeMap<u64, String>,
    query: &str,
    offset: usize,
    limit: usize,
) -> ReResult<Value> {
    let nat = require_native(target)?;
    let q = query.trim().to_ascii_lowercase();
    let limit = limit.clamp(1, 500);
    let filtered: Vec<Value> = nat
        .program
        .functions
        .values()
        .filter_map(|f| {
            let custom = renames.get(&f.entry);
            let display = custom.map(String::as_str).unwrap_or(&f.name);
            let addr_hex = format!("{:#x}", f.entry);
            if !q.is_empty()
                && !display.to_ascii_lowercase().contains(&q)
                && !f.name.to_ascii_lowercase().contains(&q)
                && !addr_hex.contains(&q)
            {
                return None;
            }
            Some(json!({
                "entry": addr_hex,
                "name": display,
                "originalName": f.name,
                "renamed": custom.is_some(),
                "nameSource": f.name_source,
                "discoveredBy": f.discovered_by,
                "size": f.size(),
                "blocks": f.blocks.len(),
                "insns": f.insn_count,
                "calls": f.calls.len(),
                "callers": nat.program.callers(f.entry).len(),
                "returns": f.returns,
                "thunkOf": f.thunk_of,
            }))
        })
        .collect();
    let total = filtered.len();
    let page: Vec<Value> = filtered.into_iter().skip(offset).take(limit).collect();
    Ok(json!({
        "total": total,
        "offset": offset,
        "limit": limit,
        "functions": page,
    }))
}

pub fn disasm_function(
    target: &LoadedTarget,
    renames: &BTreeMap<u64, String>,
    query_or_addr: &str,
) -> ReResult<Value> {
    let nat = require_native(target)?;
    let func = resolve_function(nat, renames, query_or_addr)
        .ok_or_else(|| ReError::NotFound(format!("function '{query_or_addr}'")))?;
    let insns = nat.program.instructions(&nat.image, func, true);
    let rows: Vec<Value> = insns
        .iter()
        .map(|i| {
            json!({
                "address": format!("{:#x}", i.addr),
                "len": i.len,
                "mnemonic": i.mnemonic,
                "operands": i.operands,
                "text": i.text(),
                "flow": i.flow,
                "refs": i.refs.iter().map(|r| format!("{r:#x}")).collect::<Vec<_>>(),
            })
        })
        .collect();
    let name = renames
        .get(&func.entry)
        .cloned()
        .unwrap_or_else(|| func.name.clone());
    Ok(json!({
        "entry": format!("{:#x}", func.entry),
        "name": name,
        "originalName": func.name,
        "blocks": func.blocks,
        "jumpTables": func.jump_tables,
        "instructions": rows,
    }))
}

pub fn pseudocode_function(
    target: &LoadedTarget,
    renames: &BTreeMap<u64, String>,
    annotations: &TargetAnnotations,
    query_or_addr: &str,
) -> ReResult<Value> {
    let nat = require_native(target)?;
    let func = resolve_function(nat, renames, query_or_addr)
        .ok_or_else(|| ReError::NotFound(format!("function '{query_or_addr}'")))?;
    let names_fn = |a: u64| renames.get(&a).cloned();
    let pseudo = lift(&nat.image, &nat.program, func, &names_fn);
    let dos = native::dossier(&nat.image, &nat.program, func, &names_fn);
    let key = format!("{:#x}", func.entry);
    Ok(json!({
        "entry": key,
        "name": renames.get(&func.entry).cloned().unwrap_or_else(|| func.name.clone()),
        "originalName": func.name,
        "comment": annotations.comments.get(&key),
        "signature": pseudo.signature,
        "pseudocode": pseudo.text,
        "calls": pseudo.calls,
        "strings": pseudo.strings,
        "gotos": pseudo.gotos,
        "asmFallbacks": pseudo.asm_fallbacks,
        "structured": pseudo.structured,
        "confidence": Confidence::Inferred,
        "summary": dos.summary,
        "dossier": dos.result,
        "limitations": dos.limitations,
    }))
}

pub fn function_xrefs(
    target: &LoadedTarget,
    renames: &BTreeMap<u64, String>,
    query_or_addr: &str,
) -> ReResult<Value> {
    let nat = require_native(target)?;
    let names_fn = |a: u64| renames.get(&a).cloned();
    if let Some(func) = resolve_function(nat, renames, query_or_addr) {
        let cg = native::call_graph(&nat.program, func.entry, true, 2, 120, &names_fn);
        let back = native::call_graph(&nat.program, func.entry, false, 2, 120, &names_fn);
        let name = renames
            .get(&func.entry)
            .cloned()
            .unwrap_or_else(|| func.name.clone());
        return Ok(json!({
            "entry": format!("{:#x}", func.entry),
            "name": name,
            "forward": cg.result,
            "backward": back.result,
            "summary": format!("{} | {}", cg.summary, back.summary),
        }));
    }
    let rep = native::xrefs_to_name(&nat.program, renames, query_or_addr, &names_fn);
    Ok(json!({
        "query": query_or_addr,
        "summary": rep.summary,
        "result": rep.result,
    }))
}

pub fn trace_call_path(
    target: &LoadedTarget,
    renames: &BTreeMap<u64, String>,
    from: &str,
    to: &str,
) -> ReResult<Value> {
    let nat = require_native(target)?;
    let names_fn = |a: u64| renames.get(&a).cloned();
    let start = resolve_function(nat, renames, from)
        .map(|f| f.entry)
        .ok_or_else(|| ReError::NotFound(format!("start function '{from}'")))?;
    let goal = if let Some(dest) = resolve_function(nat, renames, to) {
        native::Goal::Function(dest.entry)
    } else {
        native::Goal::Import(to)
    };
    let rep = native::call_path(&nat.program, start, Some(goal), true, &names_fn);
    Ok(json!({
        "summary": rep.summary,
        "result": rep.result,
        "limitations": rep.limitations,
    }))
}

pub fn search_feature_paths(
    target: &LoadedTarget,
    renames: &BTreeMap<u64, String>,
    query: &str,
) -> ReResult<Value> {
    let nat = require_native(target)?;
    let names_fn = |a: u64| renames.get(&a).cloned();
    let rep = native::feature_paths(&nat.program, query, false, &names_fn);
    Ok(json!({
        "summary": rep.summary,
        "result": rep.result,
    }))
}

pub fn list_strings(
    target: &LoadedTarget,
    query: &str,
    offset: usize,
    limit: usize,
) -> ReResult<Value> {
    let q = query.trim().to_ascii_lowercase();
    let limit = limit.clamp(1, 500);
    let rows: Vec<Value> = match &target.payload {
        LoadedPayload::Native(nat) => nat
            .program
            .strings
            .iter()
            .filter(|s| q.is_empty() || s.text.to_ascii_lowercase().contains(&q))
            .map(|s| {
                json!({
                    "addr": format!("{:#x}", s.addr),
                    "fileOffset": format!("{:#x}", s.file_offset),
                    "section": s.section,
                    "encoding": format!("{:?}", s.encoding).to_ascii_lowercase(),
                    "text": s.text,
                })
            })
            .collect(),
        LoadedPayload::JavaScript(js) => {
            let mut out = Vec::new();
            for m in &js.graph.modules {
                for s in &m.strings {
                    if q.is_empty() || s.to_ascii_lowercase().contains(&q) {
                        out.push(json!({
                            "addr": m.path,
                            "section": m.role,
                            "encoding": "utf8",
                            "text": s,
                        }));
                    }
                }
            }
            out
        }
        LoadedPayload::Archive { strings, .. } | LoadedPayload::Generic { strings, .. } => strings
            .iter()
            .filter(|v| {
                q.is_empty()
                    || v.get("text")
                        .and_then(Value::as_str)
                        .is_some_and(|t| t.to_ascii_lowercase().contains(&q))
            })
            .cloned()
            .collect(),
        _ => Vec::new(),
    };
    let total = rows.len();
    let page: Vec<Value> = rows.into_iter().skip(offset).take(limit).collect();
    Ok(json!({
        "total": total,
        "offset": offset,
        "limit": limit,
        "strings": page,
    }))
}

pub fn binary_details(target: &LoadedTarget) -> ReResult<Value> {
    let nat = require_native(target)?;
    let bin: &Binary = &nat.image.bin;
    Ok(json!({
        "format": bin.format.plain(),
        "kind": bin.kind,
        "arch": bin.arch_name,
        "bits": bin.bits,
        "littleEndian": bin.little_endian,
        "entry": bin.entry.map(|e| format!("{e:#x}")),
        "imageBase": format!("{:#x}", bin.image_base),
        "sections": bin.sections,
        "segments": bin.segments,
        "imports": bin.imports.iter().take(1000).collect::<Vec<_>>(),
        "exports": bin.exports.iter().take(1000).collect::<Vec<_>>(),
        "libraries": bin.libraries,
        "mitigations": bin.mitigations,
        "info": bin.info,
        "extras": nat.extras,
    }))
}

pub fn js_overview(target: &LoadedTarget) -> ReResult<Value> {
    let js = require_js(target)?;
    let exps = candidate_expectations(&js.graph);
    Ok(json!({
        "graph": js.graph,
        "singleFile": js.single_file,
        "expectations": exps,
    }))
}

pub fn js_module_source(
    target: &LoadedTarget,
    path: &str,
    offset_line: usize,
    max_lines: usize,
) -> ReResult<Value> {
    let js = require_js(target)?;
    let clean = path.trim().trim_start_matches("./");
    let max_lines = max_lines.clamp(10, 600);

    // 1. Direct module in files
    if let Some(f) = js
        .files
        .iter()
        .find(|f| f.path == clean || f.path.ends_with(&format!("/{clean}")))
    {
        return slice_source(
            &f.path,
            &String::from_utf8_lossy(&f.bytes),
            offset_line,
            max_lines,
            "file",
        );
    }

    // 2. Recover from `.map` embedded `sourcesContent`
    for f in js.files.iter().filter(|f| f.path.ends_with(".map")) {
        if let Ok(v) = serde_json::from_slice::<Value>(&f.bytes) {
            if let (Some(sources), Some(contents)) = (
                v.get("sources").and_then(Value::as_array),
                v.get("sourcesContent").and_then(Value::as_array),
            ) {
                for (src_v, content_v) in sources.iter().zip(contents.iter()) {
                    if let (Some(src), Some(content)) = (src_v.as_str(), content_v.as_str()) {
                        if src == clean || src.ends_with(clean) {
                            return slice_source(src, content, offset_line, max_lines, "sourcemap");
                        }
                    }
                }
            }
        }
    }

    Err(ReError::NotFound(format!(
        "module or sourcemap source '{path}'"
    )))
}

fn slice_source(
    path: &str,
    text: &str,
    offset_line: usize,
    max_lines: usize,
    source_kind: &str,
) -> ReResult<Value> {
    let lines: Vec<&str> = text.lines().collect();
    let total_lines = lines.len();
    let start = offset_line.min(total_lines);
    let end = (start + max_lines).min(total_lines);
    let snippet = lines[start..end].join("\n");
    Ok(json!({
        "path": path,
        "sourceKind": source_kind,
        "startLine": start + 1,
        "endLine": end,
        "totalLines": total_lines,
        "truncated": end < total_lines,
        "content": snippet,
    }))
}

pub fn js_trace(
    target: &LoadedTarget,
    seed_kind: &str,
    query: &str,
    direction: &str,
) -> ReResult<Value> {
    let js = require_js(target)?;
    let sk = match seed_kind.trim().to_ascii_lowercase().as_str() {
        "module" => SeedKind::Module,
        "function" => SeedKind::Function,
        "string" => SeedKind::String,
        "ipc" | "ipc-channel" | "ipc_channel" => SeedKind::IpcChannel,
        "endpoint" => SeedKind::Endpoint,
        "route" => SeedKind::Route,
        "api" => SeedKind::Api,
        "node" => SeedKind::Node,
        _ => SeedKind::Any,
    };
    let dir = match direction.trim().to_ascii_lowercase().as_str() {
        "outgoing" => Direction::Outgoing,
        "incoming" => Direction::Incoming,
        _ => Direction::Both,
    };
    let seeds = find_seeds(&js.graph, sk, query.trim(), false);
    if seeds.is_empty() {
        return Ok(json!({
            "seeds": [],
            "message": format!("no matching graph nodes for '{query}'"),
        }));
    }
    let trace = follow_feature(&js.graph, &seeds, dir, 4, 80);
    let sem = trace_semantics(&js.graph, &seeds, 3, 24);
    Ok(json!({
        "seeds": seeds,
        "trace": trace,
        "semantics": sem,
    }))
}

pub fn js_diff_source(target: &LoadedTarget, source_dir: &Path) -> ReResult<Value> {
    let js = require_js(target)?;
    let canon = source_dir
        .canonicalize()
        .map_err(|_| ReError::NotFound(source_dir.display().to_string()))?;
    if !canon.is_dir() {
        return Err(ReError::InvalidInput(
            "source_dir must be a directory".into(),
        ));
    }
    let ignore = Ignore::default();
    let _ = &ignore;
    let mut files = Vec::new();
    let mut total_bytes = 0usize;
    let mut visited = 0usize;
    let mut listing = Vec::new();
    walk_js_dir(
        &canon,
        &canon,
        0,
        &mut visited,
        &mut total_bytes,
        &mut files,
        &mut listing,
    );
    let pairs: Vec<(String, Vec<u8>)> = files.into_iter().map(|f| (f.path, f.bytes)).collect();
    let sg = build_source_graph(
        &canon.display().to_string(),
        &pairs,
        0,
        visited >= MAX_DIR_FILES,
        &JsLimits::default(),
        &|| false,
    )
    .map_err(|_| ReError::Cancelled)?;
    let diff = diff_source_and_bundle(&sg, &js.graph, 500);
    Ok(json!({
        "sourceGraph": sg,
        "diff": diff,
    }))
}

pub fn archive_entries(
    target: &LoadedTarget,
    query: &str,
    offset: usize,
    limit: usize,
) -> ReResult<Value> {
    let entries: Vec<ArchiveEntrySummary> = match &target.payload {
        LoadedPayload::Archive { entries, .. } => entries.clone(),
        LoadedPayload::Android(a) => a.entries.clone(),
        LoadedPayload::JavaScript(j) => j
            .files
            .iter()
            .map(|f| ArchiveEntrySummary {
                path: f.path.clone(),
                kind: "file".into(),
                size: f.bytes.len() as u64,
                compression: None,
                offset: None,
                stored_size: None,
            })
            .collect(),
        _ => {
            return Err(ReError::InvalidInput(format!(
                "target '{}' does not expose archive entries",
                target.summary.name
            )))
        }
    };
    let q = query.trim().to_ascii_lowercase();
    let filtered: Vec<ArchiveEntrySummary> = entries
        .into_iter()
        .filter(|e| q.is_empty() || e.path.to_ascii_lowercase().contains(&q))
        .collect();
    let total = filtered.len();
    let limit = limit.clamp(1, 500);
    let page: Vec<ArchiveEntrySummary> = filtered.into_iter().skip(offset).take(limit).collect();
    Ok(json!({
        "total": total,
        "offset": offset,
        "limit": limit,
        "entries": page,
    }))
}

pub fn archive_read_entry(
    target: &LoadedTarget,
    entry_path: &str,
    max_bytes: usize,
) -> ReResult<Value> {
    let cap = max_bytes.clamp(64, 512 * 1024);
    let clean = entry_path.trim().trim_start_matches("./");

    let bytes: Vec<u8> = match &target.payload {
        LoadedPayload::JavaScript(j) => {
            if let Some(f) = j.files.iter().find(|f| f.path == clean) {
                f.bytes.iter().copied().take(cap).collect()
            } else if let Some(raw) = &j.raw_data {
                read_from_container_bytes(raw, &j.raw_kind, clean, cap)?
            } else {
                return Err(ReError::NotFound(clean.to_string()));
            }
        }
        LoadedPayload::Android(a) => read_from_container_bytes(&a.data, "zip", clean, cap)?,
        LoadedPayload::Archive {
            data,
            format,
            entries,
            packed_format,
            ..
        } => {
            if let Some(pf) = packed_format {
                let reader = packed::by_id(pf)
                    .ok_or_else(|| ReError::NotFound(format!("packed reader {pf}")))?;
                let listing = reader.list(data)?;
                let item = listing
                    .entries
                    .iter()
                    .find(|e| e.path == clean)
                    .ok_or_else(|| ReError::NotFound(clean.to_string()))?;
                reader.read(data, item, cap as u64)?
            } else if format == "tar" {
                let listing = tarcpio::tar(data, 10_000)
                    .ok_or_else(|| ReError::NotFound(clean.to_string()))?;
                let m = listing
                    .members
                    .iter()
                    .find(|m| m.name == clean)
                    .ok_or_else(|| ReError::NotFound(clean.to_string()))?;
                tarcpio::member_data(data, m)
                    .unwrap_or(&[])
                    .iter()
                    .copied()
                    .take(cap)
                    .collect()
            } else {
                let _ = entries;
                read_from_container_bytes(data, format, clean, cap)?
            }
        }
        _ => return Err(ReError::InvalidInput("target is not an archive".into())),
    };

    let utf8_ok = std::str::from_utf8(&bytes).is_ok();
    let preview = if utf8_ok {
        String::from_utf8_lossy(&bytes).into_owned()
    } else {
        bytes
            .chunks(16)
            .take(128)
            .enumerate()
            .map(|(row, chunk)| {
                let hex_part = chunk
                    .iter()
                    .map(|b| format!("{b:02x}"))
                    .collect::<Vec<_>>()
                    .join(" ");
                let ascii: String = chunk
                    .iter()
                    .map(|&b| {
                        if (0x20..0x7f).contains(&b) {
                            b as char
                        } else {
                            '.'
                        }
                    })
                    .collect();
                format!("{:06x}: {:47}  {}", row * 16, hex_part, ascii)
            })
            .collect::<Vec<_>>()
            .join("\n")
    };

    Ok(json!({
        "path": clean,
        "bytes": bytes.len(),
        "isText": utf8_ok,
        "content": preview,
    }))
}

fn read_from_container_bytes(
    data: &[u8],
    kind: &str,
    clean: &str,
    cap: usize,
) -> ReResult<Vec<u8>> {
    if kind == "asar" {
        let a = asar::parse(data, 20_000).map_err(|e| {
            ReError::Format(craft_anything_formats::FormatError::Malformed(
                e.to_string(),
            ))
        })?;
        let e = a
            .get(clean)
            .ok_or_else(|| ReError::NotFound(clean.to_string()))?;
        let slice =
            asar::file_bytes(data, &a, e).ok_or_else(|| ReError::NotFound(clean.to_string()))?;
        return Ok(slice.iter().copied().take(cap).collect());
    }
    let z = zip::parse(data, 20_000).map_err(|e| {
        ReError::Format(craft_anything_formats::FormatError::Malformed(
            e.to_string(),
        ))
    })?;
    let e = z
        .entries
        .iter()
        .find(|e| e.name == clean)
        .ok_or_else(|| ReError::NotFound(clean.to_string()))?;
    zip::read_entry(data, e, cap as u64).map_err(|e| {
        ReError::Format(craft_anything_formats::FormatError::Malformed(
            e.to_string(),
        ))
    })
}

pub fn sqlite_rows(
    target: &LoadedTarget,
    table: &str,
    offset: usize,
    limit: usize,
) -> ReResult<Value> {
    let LoadedPayload::Sqlite { data, .. } = &target.payload else {
        return Err(ReError::InvalidInput(
            "target is not a SQLite database".into(),
        ));
    };
    let db = sqlite::SqliteDb::parse(data)?;
    let (schema, _, _) = db.schema();
    let obj = schema
        .into_iter()
        .find(|o| o.obj_type == "table" && o.name == table)
        .ok_or_else(|| ReError::NotFound(format!("table '{table}'")))?;
    let cols = sqlite::parse_create_columns(&obj.sql);
    let page = db.read_rows(obj.rootpage, offset, limit.clamp(1, 200));
    Ok(json!({
        "table": table,
        "columns": cols,
        "rows": page,
    }))
}

pub fn format_detail(target: &LoadedTarget) -> ReResult<Value> {
    Ok(match &target.payload {
        LoadedPayload::Native(_) => binary_details(target)?,
        LoadedPayload::JavaScript(_) => js_overview(target)?,
        LoadedPayload::Android(a) => json!({
            "kind": "android",
            "manifest": a.manifest,
            "signing": a.signing,
            "dex": a.dex_summary,
            "entriesCount": a.entries.len(),
            "entriesSample": a.entries.iter().take(200).collect::<Vec<_>>(),
        }),
        LoadedPayload::Apple(a) => json!({
            "kind": "apple",
            "detailKind": a.detail_kind,
            "detail": a.detail,
        }),
        LoadedPayload::Wasm(w) => json!({
            "kind": "wasm",
            "report": w.report,
            "watPreview": w.wat,
        }),
        LoadedPayload::Sqlite {
            overview, tables, ..
        } => json!({
            "kind": "sqlite",
            "overview": overview,
            "tables": tables,
        }),
        LoadedPayload::Har {
            summary,
            standin,
            scripts_count,
        } => json!({
            "kind": "har",
            "summary": summary,
            "standin": standin,
            "scriptsCount": scripts_count,
        }),
        LoadedPayload::Pcap { summary } => json!({
            "kind": "pcap",
            "summary": summary,
        }),
        LoadedPayload::Archive {
            format,
            entries,
            firmware,
            packed_format,
            strings,
            ..
        } => json!({
            "kind": "archive",
            "format": format,
            "packedFormat": packed_format,
            "entriesCount": entries.len(),
            "entriesSample": entries.iter().take(300).collect::<Vec<_>>(),
            "firmware": firmware,
            "stringsSample": strings.iter().take(200).collect::<Vec<_>>(),
        }),
        LoadedPayload::AiModel { report } => json!({
            "kind": "ai_model",
            "report": report,
        }),
        LoadedPayload::Evm { report } => json!({
            "kind": "evm",
            "report": report,
        }),
        LoadedPayload::Generic {
            strings, entropy, ..
        } => json!({
            "kind": "generic",
            "stringsCount": strings.len(),
            "stringsSample": strings.iter().take(200).collect::<Vec<_>>(),
            "entropy": entropy,
        }),
    })
}

pub fn compare_targets(left: &LoadedTarget, right: &LoadedTarget) -> ReResult<Value> {
    if let (LoadedPayload::Native(l), LoadedPayload::Native(r)) = (&left.payload, &right.payload) {
        let matched = match_programs((&l.image, &l.program), (&r.image, &r.program), &NoControl)?;
        let l_imps: BTreeSet<&str> = l
            .image
            .bin
            .imports
            .iter()
            .map(|i| i.name.as_str())
            .collect();
        let r_imps: BTreeSet<&str> = r
            .image
            .bin
            .imports
            .iter()
            .map(|i| i.name.as_str())
            .collect();
        let l_strs: BTreeSet<&str> = l.program.strings.iter().map(|s| s.text.as_str()).collect();
        let r_strs: BTreeSet<&str> = r.program.strings.iter().map(|s| s.text.as_str()).collect();

        let added_imports: Vec<&&str> = r_imps.difference(&l_imps).take(200).collect();
        let removed_imports: Vec<&&str> = l_imps.difference(&r_imps).take(200).collect();
        let added_strings: Vec<&&str> = r_strs.difference(&l_strs).take(200).collect();
        let removed_strings: Vec<&&str> = l_strs.difference(&r_strs).take(200).collect();

        return Ok(json!({
            "mode": "native",
            "left": left.summary,
            "right": right.summary,
            "summary": format!(
                "{} paired functions ({} unambiguous, {} ambiguous), {} only-left, {} only-right, +{} / -{} imports, +{} / -{} strings.",
                matched.pairs.len(),
                matched.pairs.len(),
                matched.ambiguous.len(),
                matched.only_left.len(),
                matched.only_right.len(),
                added_imports.len(),
                removed_imports.len(),
                added_strings.len(),
                removed_strings.len()
            ),
            "functionMatch": matched,
            "importsDiff": { "added": added_imports, "removed": removed_imports },
            "stringsDiff": { "added": added_strings, "removed": removed_strings },
        }));
    }

    if let (LoadedPayload::JavaScript(l), LoadedPayload::JavaScript(r)) =
        (&left.payload, &right.payload)
    {
        let vdiff = compare_versions(&l.graph, &r.graph);
        let outlines = compare_export_outlines(&l.graph, &r.graph);
        return Ok(json!({
            "mode": "javascript",
            "left": left.summary,
            "right": right.summary,
            "summary": format!("Compared JS/Electron graphs: {} vs {} modules.", l.graph.modules.len(), r.graph.modules.len()),
            "versionsDiff": vdiff,
            "exportOutlinesDiff": outlines,
        }));
    }

    Ok(json!({
        "mode": "generic",
        "left": left.summary,
        "right": right.summary,
        "summary": format!(
            "{} ({} bytes) vs {} ({} bytes); same sha256: {}.",
            left.summary.name,
            left.summary.size,
            right.summary.name,
            right.summary.size,
            left.summary.sha256 == right.summary.sha256
        ),
        "sameSha256": left.summary.sha256 == right.summary.sha256,
        "sizeDelta": (right.summary.size as i64) - (left.summary.size as i64),
    }))
}
