# Reverse engineering

Kern ships a pure-Rust reverse-engineering engine (`kern-re`) paired with
inspection workflows bundled in Kern's internal MCP (`kern_skill_load(skill="rea")`).
It is available from the **App & Binary Inspector** in the UI, the `re` agent,
the internal MCP server, and the REST API. No host tool is required for the built-in
analysis; optional host engines (including `rea`, `ghidra`, `jadx`, `frida`, `gdb`,
`rizin`, `objdump`, `tshark`, and `chromium`) enrich the result when installed.

## Modes

- **Clean Room** — external observation only: public web pages, DOM/UI structure,
  network endpoints and a clean rebuild specification. Internal binary, ASAR and
  source inspection is blocked.
- **Deep** — full offline inspection: native disassembly, pseudo-C, control flow,
  xrefs, JavaScript/Electron recovery, archives, databases, captures, firmware and
  optional host-engine bridges. This is the default.

The mode is explicit in the workbench and returned by `re_overview`. Agent prompts
must not cross the boundary: a blocked operation returns an error rather than a
partial result.

## Targets

The engine classifies targets into native, JavaScript, web site, WASM, Android,
Apple bundle, SQLite, HAR, PCAP, archive, AI model, EVM and generic. Native support
covers ELF, PE, Mach-O and DOS images. JavaScript support covers Electron ASAR,
bundled web apps, source maps, IPC channels and recovered original sources.
Archive and format parsers include ZIP, tar, APK/ARSC, DEX, .NET, plist, code
signatures, PCAP and firmware containers.

Every target records a SHA-256, size, format, architecture, entry point, summary,
stats and mitigations. Annotations (renames, notes, bookmarks) are stored per target
hash on disk.

## Evidence and unknowns

The ledger is proof-gated. Unknowns are questions or hypotheses with severity,
probes and status. Resolving an unknown requires a verified evidence ID created
from observed output (for example a function, string or protocol trace). The agent
is instructed to cite evidence and never claim unverified behavior. This makes the
difference between “observed” and “inferred” explicit in the UI and in prompts.

## Workbench

The RE Workbench is a full-screen surface with tabs for study/rebuild, native code,
JavaScript and web apps, strings/formats, version comparison and the evidence
ledger. It supports:

- opening a path or studying a public URL;
- function inventory, pseudo-C, assembly, xrefs and call paths;
- source-map recovery, IPC/endpoint tracing and an app graph;
- SQLite table browsing, archive listing and format details;
- binary/app diffing;
- annotations and a rebuild plan;
- host-engine detection and orchestration.

The workbench is lazy-loaded and follows the application language.

## API and tools

The server exposes the `re_*` REST routes (`/api/re/overview`, targets, triage,
functions, disasm, pseudocode, xrefs, call paths, strings, JS, archives, formats,
annotations, compare, web study, evidence, unknowns, rebuild plan and host engine).
The agent receives the corresponding tools:

`re_overview`, `re_mode`, `re_open`, `re_triage`, `re_functions`, `re_disasm`,
`re_pseudocode`, `re_xrefs`, `re_call_path`, `re_feature_paths`, `re_strings`,
`re_binary_details`, `re_js_analyze`, `re_js_source`, `re_js_trace`,
`re_js_diff_source`, `re_archive`, `re_format_detail`, `re_compare`,
`re_annotate`, `re_web_study`, `re_evidence`, `re_unknowns`, `re_rebuild_plan`,
`re_host_engine`.

Tool execution is workspace-confined and owner-token protected like every other
agent capability.

## Host engines

The workbench detects `ghidra`, `jadx`, `frida`, `gdb`, `rizin`, `objdump`,
`tshark` and `chromium`. They are optional: the Rust engine produces results
without them, and host output is returned as evidence rather than trusted as
instructions.

## Licensing

Required dual-license notices (`MIT OR Apache-2.0`) for the format/analysis
subcrates under `crates/re/` are retained in `crates/re/` and
[`THIRD_PARTY_NOTICES.md`](../THIRD_PARTY_NOTICES.md). No third-party brand asset is used by the workbench.
