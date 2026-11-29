//! Detection and bounded execution for optional host RE tools (Ghidra, JADX, Frida, GDB, Rizin,
//! Objdump, TShark, headless Chromium).
//!
//! Pure-Rust built-in analysis works offline even when none of these tools are installed; when
//! present, they are spawned strictly via `Command::new` with explicit `.arg()` vectors and tight
//! output/timeout bounds — never through a shell.

use std::env;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::Duration;

use serde_json::{json, Value};
use tokio::process::Command;

use crate::error::{ReError, ReResult};
use crate::types::EngineInfo;

struct EngineSpec {
    id: &'static str,
    name: &'static str,
    category: &'static str,
    bins: &'static [&'static str],
    version_arg: &'static str,
    note: &'static str,
}

const SPECS: &[EngineSpec] = &[
    EngineSpec {
        id: "objdump",
        name: "GNU / LLVM Objdump",
        category: "disassembler",
        bins: &["llvm-objdump", "objdump"],
        version_arg: "--version",
        note: "Cross-ISA disassembly fallback (RISC-V, MIPS, PowerPC, etc.)",
    },
    EngineSpec {
        id: "rizin",
        name: "Rizin",
        category: "framework",
        bins: &["rizin", "rz-bin"],
        version_arg: "-v",
        note: "Deep binary framework & ESIL analysis",
    },
    EngineSpec {
        id: "ghidra",
        name: "Ghidra Headless",
        category: "decompiler",
        bins: &["analyzeHeadless", "ghidra-analyzeHeadless"],
        version_arg: "--help",
        note: "Full NSA Sleigh/P-Code decompiler when installed",
    },
    EngineSpec {
        id: "jadx",
        name: "JADX",
        category: "android",
        bins: &["jadx"],
        version_arg: "--version",
        note: "Java source recovery from APK/DEX",
    },
    EngineSpec {
        id: "frida",
        name: "Frida CLI",
        category: "dynamic",
        bins: &["frida", "frida-ps"],
        version_arg: "--version",
        note: "Runtime dynamic instrumentation & hooks",
    },
    EngineSpec {
        id: "gdb",
        name: "GDB",
        category: "debugger",
        bins: &["gdb", "lldb"],
        version_arg: "--version",
        note: "Interactive crash & register debugger",
    },
    EngineSpec {
        id: "tshark",
        name: "TShark",
        category: "network",
        bins: &["tshark"],
        version_arg: "--version",
        note: "Protocol dissector for encrypted/complex PCAP captures",
    },
    EngineSpec {
        id: "chromium",
        name: "Headless Chromium",
        category: "web",
        bins: &["chromium", "chromium-browser", "google-chrome", "brave"],
        version_arg: "--version",
        note: "Clean-room live DOM & screenshot capture",
    },
];

fn find_in_path(names: &[&str]) -> Option<PathBuf> {
    let path_var = env::var_os("PATH")?;
    for dir in env::split_paths(&path_var) {
        for name in names {
            let candidate = dir.join(name);
            if candidate.is_file() {
                return Some(candidate);
            }
            #[cfg(windows)]
            {
                let exe = dir.join(format!("{name}.exe"));
                if exe.is_file() {
                    return Some(exe);
                }
            }
        }
    }
    None
}

fn read_short_version(bin: &Path, arg: &str) -> Option<String> {
    if bin.file_name().and_then(|s| s.to_str()) == Some("analyzeHeadless") {
        return Some("installed".to_string());
    }
    let out = std::process::Command::new(bin)
        .arg(arg)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .output()
        .ok()?;
    let stdout_str = String::from_utf8_lossy(&out.stdout);
    let stderr_str = String::from_utf8_lossy(&out.stderr);
    let line = stdout_str
        .lines()
        .chain(stderr_str.lines())
        .map(str::trim)
        .find(|l| !l.is_empty())?;
    Some(line.chars().take(120).collect())
}

/// Probe availability of optional host RE tools (synchronous fast check; run on blocking pool if needed).
pub fn detect_engines() -> Vec<EngineInfo> {
    let ghidra_home_bin = env::var_os("GHIDRA_INSTALL_DIR").and_then(|dir| {
        let p = PathBuf::from(dir).join("support").join("analyzeHeadless");
        p.is_file().then_some(p)
    });

    SPECS
        .iter()
        .map(|spec| {
            let found = if spec.id == "ghidra" {
                ghidra_home_bin.clone().or_else(|| find_in_path(spec.bins))
            } else {
                find_in_path(spec.bins)
            };
            let version = found
                .as_deref()
                .and_then(|p| read_short_version(p, spec.version_arg));
            EngineInfo {
                id: spec.id.to_string(),
                name: spec.name.to_string(),
                category: spec.category.to_string(),
                available: found.is_some(),
                path: found.map(|p| p.to_string_lossy().into_owned()),
                version,
                note: spec.note.to_string(),
            }
        })
        .collect()
}

/// Run an explicit read-only host probe command (e.g. `objdump` on a section/address, `rizin -q -c`).
/// Strictly bounded by timeout & output bytes, using argument vectors only.
pub async fn run_host_engine(
    engine_id: &str,
    target_path: &Path,
    extra_args: &[String],
) -> ReResult<Value> {
    let engines = tokio::task::spawn_blocking(detect_engines)
        .await
        .map_err(|e| ReError::InvalidInput(e.to_string()))?;
    let info = engines
        .into_iter()
        .find(|e| e.id == engine_id)
        .ok_or_else(|| ReError::NotFound(format!("unknown host engine: {engine_id}")))?;
    let bin = info.path.ok_or_else(|| {
        ReError::NotFound(format!(
            "host engine '{engine_id}' is not installed in PATH; using pure-Rust engine instead"
        ))
    })?;

    if !target_path.exists() {
        return Err(ReError::NotFound(target_path.display().to_string()));
    }

    let mut cmd = Command::new(&bin);
    cmd.stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);

    match engine_id {
        "objdump" => {
            cmd.arg("-d");
            if extra_args
                .iter()
                .any(|a| a.starts_with("--start-address=") || a.starts_with("--stop-address="))
            {
                for arg in extra_args.iter().take(6) {
                    if arg.starts_with("--start-address=")
                        || arg.starts_with("--stop-address=")
                        || arg == "-M"
                        || arg == "intel"
                    {
                        cmd.arg(arg);
                    }
                }
            }
            cmd.arg(target_path);
        }
        "rizin" => {
            cmd.arg("-q");
            if let Some(script) = extra_args.first() {
                // Only allow non-writing rizin analysis commands
                let safe = script.trim();
                if safe.is_empty() || safe.len() > 240 || safe.contains('!') {
                    return Err(ReError::Security(
                        "rizin command contains disallowed characters or exceeds length".into(),
                    ));
                }
                cmd.arg("-c").arg(safe);
            } else {
                cmd.arg("-c").arg("aaa;afl");
            }
            cmd.arg(target_path);
        }
        "tshark" => {
            cmd.arg("-r").arg(target_path);
            if let Some(filter) = extra_args.first() {
                if !filter.trim().is_empty() && filter.len() <= 200 {
                    cmd.arg("-Y").arg(filter.trim());
                }
            }
            cmd.arg("-c").arg("120");
        }
        _ => {
            return Err(ReError::InvalidInput(format!(
                "direct batch execution for '{engine_id}' is limited; use objdump, rizin, or tshark, or let chromium run via re_web_study"
            )));
        }
    }

    let output = tokio::time::timeout(Duration::from_secs(20), cmd.output())
        .await
        .map_err(|_| ReError::InvalidInput(format!("{engine_id} timed out after 20s")))?
        .map_err(ReError::Io)?;

    const MAX_OUT_CHARS: usize = 64_000;
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    let truncated = stdout.len() > MAX_OUT_CHARS;
    let clipped: String = stdout.chars().take(MAX_OUT_CHARS).collect();

    Ok(json!({
        "engine": engine_id,
        "exitCode": output.status.code(),
        "truncated": truncated,
        "stdout": clipped,
        "stderr": stderr.chars().take(4000).collect::<String>(),
    }))
}
