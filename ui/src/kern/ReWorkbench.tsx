import { createEffect, createMemo, createSignal, For, onCleanup, onMount, Show } from "solid-js";
import {
  reApi,
  type ReEngineInfo,
  type ReEvidenceSummary,
  type ReMode,
  type ReOverview,
  type ReStudyReport,
  type ReTargetSummary,
  type ReUnknown,
} from "../api";
import { notify } from "../toast";
import { ShellIcon } from "./shellIcons";
import {
  activeProject,
  closeRe,
  current,
  reInitialPath,
  sendPromptToComposer,
  setReInitialPath,
  t,
} from "./store";

type ReTab = "study" | "native" | "js" | "formats" | "compare" | "ledger";

function formatBytes(n: number): string {
  if (n < 1024) return `${n} B`;
  if (n < 1024 * 1024) return `${(n / 1024).toFixed(1)} KB`;
  return `${(n / (1024 * 1024)).toFixed(2)} MB`;
}

export default function ReWorkbench() {
  const [overview, setOverview] = createSignal<ReOverview | null>(null);
  const [tab, setTab] = createSignal<ReTab>("study");
  const [openPathInput, setOpenPathInput] = createSignal("");
  const [webUrlInput, setWebUrlInput] = createSignal("");
  const [busy, setBusy] = createSignal(false);
  const [statusError, setStatusError] = createSignal("");

  // Active target data
  const [triageData, setTriageData] = createSignal<Record<string, unknown> | null>(null);
  const [rebuildData, setRebuildData] = createSignal<Record<string, unknown> | null>(null);

  // Native state
  const [fnQuery, setFnQuery] = createSignal("");
  const [functions, setFunctions] = createSignal<Awaited<ReturnType<typeof reApi.functions>>["functions"]>([]);
  const [functionsTotal, setFunctionsTotal] = createSignal(0);
  const [selectedFn, setSelectedFn] = createSignal<string>("");
  const [nativeSubView, setNativeSubView] = createSignal<"pseudo" | "disasm" | "xrefs">("pseudo");
  const [pseudoData, setPseudoData] = createSignal<Awaited<ReturnType<typeof reApi.pseudocode>> | null>(null);
  const [disasmData, setDisasmData] = createSignal<Awaited<ReturnType<typeof reApi.disasm>> | null>(null);
  const [xrefsData, setXrefsData] = createSignal<Record<string, unknown> | null>(null);
  const [renameValue, setRenameValue] = createSignal("");
  const [commentValue, setCommentValue] = createSignal("");
  const [callPathTo, setCallPathTo] = createSignal("");
  const [callPathResult, setCallPathResult] = createSignal<Record<string, unknown> | null>(null);

  // JS / Web state
  const [jsData, setJsData] = createSignal<Record<string, unknown> | null>(null);
  const [jsModulePath, setJsModulePath] = createSignal("");
  const [jsSourceData, setJsSourceData] = createSignal<Awaited<ReturnType<typeof reApi.jsSource>> | null>(null);
  const [jsTraceQuery, setJsTraceQuery] = createSignal("");
  const [jsTraceResult, setJsTraceResult] = createSignal<Record<string, unknown> | null>(null);

  // Strings & Formats / Archive / SQLite state
  const [strQuery, setStrQuery] = createSignal("");
  const [strings, setStrings] = createSignal<{ addr: string; section?: string; encoding?: string; text: string }[]>([]);
  const [formatDetail, setFormatDetail] = createSignal<Record<string, unknown> | null>(null);
  const [archiveEntries, setArchiveEntries] = createSignal<{ path: string; kind: string; size: number; compression?: string }[]>([]);
  const [archivePreview, setArchivePreview] = createSignal<{ path: string; content: string; isText: boolean } | null>(null);
  const [sqliteTableData, setSqliteTableData] = createSignal<Record<string, unknown> | null>(null);
  const [hostOut, setHostOut] = createSignal<Record<string, unknown> | null>(null);

  // Compare state
  const [compareLeft, setCompareLeft] = createSignal("");
  const [compareRight, setCompareRight] = createSignal("");
  const [compareResult, setCompareResult] = createSignal<Record<string, unknown> | null>(null);

  // Studies & Ledger state
  const [studies, setStudies] = createSignal<ReStudyReport[]>([]);
  const [selectedStudyId, setSelectedStudyId] = createSignal("");
  const [evidence, setEvidence] = createSignal<ReEvidenceSummary[]>([]);
  const [unknowns, setUnknowns] = createSignal<ReUnknown[]>([]);
  const [newUnkQuestion, setNewUnkQuestion] = createSignal("");
  const [newUnkDomain, setNewUnkDomain] = createSignal("native");
  const [resolveTargetId, setResolveTargetId] = createSignal("");
  const [resolveText, setResolveText] = createSignal("");
  const [resolveEvId, setResolveEvId] = createSignal("");

  const activeTarget = createMemo<ReTargetSummary | null>(() => {
    const ov = overview();
    if (!ov) return null;
    return ov.targets.find((t) => t.id === ov.activeTargetId) ?? ov.targets[0] ?? null;
  });

  const activeStudy = createMemo<ReStudyReport | null>(() => {
    const list = studies();
    return list.find((s) => s.id === selectedStudyId()) ?? list[0] ?? null;
  });

  const mode = createMemo<ReMode>(() => overview()?.mode ?? "deep");

  async function refreshOverview() {
    try {
      const [ov, st, ev, unk] = await Promise.all([
        reApi.overview(),
        reApi.studies().then((r) => r.studies).catch(() => []),
        reApi.evidence().then((r) => r.evidence).catch(() => []),
        reApi.unknowns("all").then((r) => r.unknowns).catch(() => []),
      ]);
      setOverview(ov);
      setStudies(st);
      setEvidence(ev);
      setUnknowns(unk);
      if (ov.targets.length >= 2 && (!compareLeft() || !compareRight())) {
        setCompareLeft(ov.targets[0].id);
        setCompareRight(ov.targets[1].id);
      } else if (ov.targets.length === 1 && !compareLeft()) {
        setCompareLeft(ov.targets[0].id);
      }
      return ov;
    } catch (err) {
      setStatusError(String(err));
      return null;
    }
  }

  async function loadTargetDetails(target: ReTargetSummary | null) {
    if (!target) {
      setTriageData(null);
      setFunctions([]);
      setJsData(null);
      setFormatDetail(null);
      return;
    }
    setStatusError("");
    if (overview()?.mode === "clean_room") {
      setTriageData(null);
      return;
    }
    try {
      const [tr, plan] = await Promise.all([
        reApi.triage(target.id).catch(() => null),
        reApi.rebuildPlan(target.id).catch(() => null),
      ]);
      setTriageData(tr);
      setRebuildData(plan);

      if (target.kind === "native") {
        const [fnRes, fmt, strs] = await Promise.all([
          reApi.functions(target.id, fnQuery(), 0, 150).catch(() => null),
          reApi.binary(target.id).catch(() => null),
          reApi.strings(target.id, strQuery(), 0, 150).catch(() => null),
        ]);
        if (fnRes) {
          setFunctions(fnRes.functions);
          setFunctionsTotal(fnRes.total);
          if (fnRes.functions.length > 0) {
            void inspectFunction(target.id, fnRes.functions[0].entry);
          }
        }
        if (fmt) setFormatDetail(fmt);
        if (strs) setStrings(strs.strings);
      } else if (target.kind === "java_script") {
        const [js, ar, strs] = await Promise.all([
          reApi.jsOverview(target.id).catch(() => null),
          reApi.archiveList(target.id, "", 0, 200).catch(() => null),
          reApi.strings(target.id, strQuery(), 0, 150).catch(() => null),
        ]);
        setJsData(js);
        if (ar) setArchiveEntries(ar.entries);
        if (strs) setStrings(strs.strings);
        const graph = js?.graph as { modules?: { path: string }[] } | undefined;
        if (graph?.modules?.length) {
          void openJsSource(target.id, graph.modules[0].path);
        }
      } else {
        const fmt = await reApi.formatDetail(target.id).catch(() => null);
        setFormatDetail(fmt);
        if (target.kind === "archive" || target.kind === "android") {
          const ar = await reApi.archiveList(target.id, "", 0, 200).catch(() => null);
          if (ar) setArchiveEntries(ar.entries);
        }
        const strs = await reApi.strings(target.id, strQuery(), 0, 150).catch(() => null);
        if (strs) setStrings(strs.strings);
      }
    } catch (err) {
      setStatusError(String(err));
    }
  }

  async function inspectFunction(targetId: string, entryOrName: string) {
    setSelectedFn(entryOrName);
    setCallPathResult(null);
    try {
      const [p, d, x] = await Promise.all([
        reApi.pseudocode(targetId, entryOrName),
        reApi.disasm(targetId, entryOrName),
        reApi.xrefs(targetId, entryOrName).catch(() => null),
      ]);
      setPseudoData(p);
      setDisasmData(d);
      setXrefsData(x);
      setRenameValue(p.name);
      setCommentValue(p.comment ?? "");
      await refreshOverview();
    } catch (err) {
      setStatusError(String(err));
    }
  }

  async function openJsSource(targetId: string, path: string) {
    setJsModulePath(path);
    try {
      const res = await reApi.jsSource(targetId, path, 0, 350);
      setJsSourceData(res);
    } catch (err) {
      setStatusError(String(err));
    }
  }

  async function handleOpenPath(customPath?: string) {
    const raw = (customPath ?? openPathInput()).trim();
    if (!raw) return;
    setBusy(true);
    setStatusError("");
    try {
      const res = await reApi.openTarget(raw, current()?.id);
      setOpenPathInput(res.target.path);
      await refreshOverview();
      await loadTargetDetails(res.target);
      if (res.target.kind === "native") setTab("native");
      else if (res.target.kind === "java_script") setTab("js");
      else if (res.target.kind === "sqlite" || res.target.kind === "har" || res.target.kind === "pcap" || res.target.kind === "android" || res.target.kind === "archive" || res.target.kind === "wasm" || res.target.kind === "ai_model") setTab("formats");
      else setTab("study");
      notify(t("kern.reLoadedTarget", { name: res.target.name }), { tone: "success", timeout: 2000 });
    } catch (err) {
      setStatusError(String(err));
    } finally {
      setBusy(false);
    }
  }

  async function handleWebStudy() {
    const raw = webUrlInput().trim();
    if (!raw) return;
    setBusy(true);
    setStatusError("");
    try {
      const res = await reApi.webStudy(raw, true);
      await refreshOverview();
      setSelectedStudyId(res.study.id);
      setTab("study");
      notify(t("kern.reStudiedSite", { title: res.study.title }), { tone: "success", timeout: 2200 });
    } catch (err) {
      setStatusError(String(err));
    } finally {
      setBusy(false);
    }
  }

  async function handleSwitchMode(next: ReMode) {
    try {
      await reApi.setMode(next);
      const ov = await refreshOverview();
      if (next === "clean_room") {
        setTab("study");
      } else if (ov?.targets.length) {
        const cur = ov.targets.find((t) => t.id === ov.activeTargetId) ?? ov.targets[0];
        await loadTargetDetails(cur);
      }
    } catch (err) {
      setStatusError(String(err));
    }
  }

  async function handleSaveAnnotation() {
    const target = activeTarget();
    const fnRef = pseudoData()?.entry ?? selectedFn();
    if (!target || !fnRef) return;
    try {
      await reApi.annotate(target.id, {
        key: fnRef,
        name: renameValue().trim(),
        comment: commentValue(),
      });
      await inspectFunction(target.id, fnRef);
      const list = await reApi.functions(target.id, fnQuery(), 0, 150);
      setFunctions(list.functions);
      notify(t("kern.save"), { tone: "success", timeout: 1800 });
    } catch (err) {
      setStatusError(String(err));
    }
  }

  async function handleAddUnknown() {
    const q = newUnkQuestion().trim();
    if (!q) return;
    try {
      await reApi.createUnknown({ question: q, domain: newUnkDomain() || "general", severity: "medium" });
      setNewUnkQuestion("");
      await refreshOverview();
    } catch (err) {
      setStatusError(String(err));
    }
  }

  async function handleResolveUnknown(unk: ReUnknown) {
    try {
      await reApi.updateUnknown(unk.id, {
        basedOnRevision: unk.revision,
        status: "resolved",
        addEvidenceFor: resolveEvId().trim() || undefined,
        resolution: resolveText().trim(),
      });
      setResolveTargetId("");
      setResolveText("");
      setResolveEvId("");
      await refreshOverview();
      notify(t("kern.tabEvidence"), { tone: "success", timeout: 2000 });
    } catch (err) {
      setStatusError(String(err));
    }
  }

  function askAiAbout(prompt: string) {
    sendPromptToComposer(prompt);
    closeRe();
  }

  onMount(() => {
    const onTourTab = (event: Event) => {
      const next = (event as CustomEvent<ReTab>).detail;
      if (next) setTab(next);
    };
    window.addEventListener("kern:re-tab", onTourTab);
    onCleanup(() => window.removeEventListener("kern:re-tab", onTourTab));

    void (async () => {
      const initial = reInitialPath().trim();
      if (initial) {
        setOpenPathInput(initial);
        setReInitialPath("");
      } else {
        const workspaceDir = current()?.directory ?? activeProject()?.worktree ?? "";
        if (workspaceDir) setOpenPathInput(workspaceDir);
      }
      const ov = await refreshOverview();
      if (initial) {
        await handleOpenPath(initial);
      } else if (ov?.targets.length) {
        const t = ov.targets.find((x) => x.id === ov.activeTargetId) ?? ov.targets[0];
        await loadTargetDetails(t);
      }
    })();
  });

  createEffect(() => {
    const t = activeTarget();
    const q = fnQuery();
    if (!t || t.kind !== "native" || mode() === "clean_room") return;
    const timer = window.setTimeout(() => {
      void reApi.functions(t.id, q, 0, 150).then((r) => {
        setFunctions(r.functions);
        setFunctionsTotal(r.total);
      });
    }, 140);
    return () => window.clearTimeout(timer);
  });

  createEffect(() => {
    const t = activeTarget();
    const q = strQuery();
    if (!t || mode() === "clean_room") return;
    const timer = window.setTimeout(() => {
      void reApi.strings(t.id, q, 0, 150).then((r) => setStrings(r.strings));
    }, 150);
    return () => window.clearTimeout(timer);
  });

  const enginesAvailable = createMemo<ReEngineInfo[]>(() => overview()?.engines ?? []);

  return (
    <div class="re-workbench">
      {/* Top Bar */}
      <header class="re-header">
        <div class="re-header-left">
          <h1 class="re-title">
            <ShellIcon name="re" size={16} />
            <span>{t("kern.reTitle")}</span>
          </h1>
          <div class="re-mode-switch" data-tour="re-mode-switch" role="group" aria-label={t("kern.reMode")}>
            <button
              type="button"
              class="re-mode-btn"
              classList={{ active: mode() === "clean_room" }}
              onClick={() => void handleSwitchMode("clean_room")}
              title={t("kern.cleanRoomHint")}
            >
              {t("kern.cleanRoom")}
            </button>
            <button
              type="button"
              class="re-mode-btn"
              classList={{ active: mode() === "deep" }}
              onClick={() => void handleSwitchMode("deep")}
              title={t("kern.deepHint")}
            >
              {t("kern.deep")}
            </button>
          </div>
        </div>

        <div class="re-inputs-row" data-tour="re-inputs">
          <form
            class="re-input-group"
            onSubmit={(e) => {
              e.preventDefault();
              void handleOpenPath();
            }}
          >
            <input
              class="re-input"
              aria-label={t("kern.reTargetPathAria")}
              value={openPathInput()}
              onInput={(e) => setOpenPathInput(e.currentTarget.value)}
              placeholder={t("kern.openPathPlaceholder")}
              disabled={busy()}
            />
            <button type="submit" class="btn primary tiny" disabled={busy() || mode() === "clean_room"}>
              {t("kern.inspect")}
            </button>
          </form>

          <form
            class="re-input-group"
            onSubmit={(e) => {
              e.preventDefault();
              void handleWebStudy();
            }}
          >
            <input
              class="re-input"
              aria-label={t("kern.reStudyUrlAria")}
              value={webUrlInput()}
              onInput={(e) => setWebUrlInput(e.currentTarget.value)}
              placeholder={t("kern.reStudyUrlPlaceholder")}
              disabled={busy()}
            />
            <button type="submit" class="btn tiny" disabled={busy()}>
              {t("kern.studySite")}
            </button>
          </form>
        </div>

        <div class="re-header-right">
          <button type="button" class="icon-btn" onClick={closeRe} aria-label={t("kern.closeRe")}>
            <ShellIcon name="close" size={16} />
          </button>
        </div>
      </header>

      {/* Open targets strip + Host Engines */}
      <div class="re-subbar">
        <div class="re-target-tabs">
          <Show when={(overview()?.targets.length ?? 0) === 0 && studies().length === 0}>
            <span class="re-muted">{t("kern.noTarget")}</span>
          </Show>
          <For each={overview()?.targets ?? []}>
            {(tgt) => (
              <div
                class="re-target-pill"
                classList={{ active: activeTarget()?.id === tgt.id }}
                onClick={async () => {
                  await reApi.selectTarget(tgt.id);
                  await refreshOverview();
                  await loadTargetDetails(tgt);
                }}
              >
                <span class="re-kind-tag">{tgt.format}</span>
                <span class="re-target-name">{tgt.name}</span>
                <button
                  type="button"
                  class="re-pill-close"
                  onClick={(e) => {
                    e.stopPropagation();
                    void reApi.closeTarget(tgt.id).then(() => refreshOverview());
                  }}
                  title={t("kern.closeTarget")}
                >
                  ×
                </button>
              </div>
            )}
          </For>
        </div>

        <div class="re-engines-strip" title={t("kern.hostEngines")}>
          <For each={enginesAvailable()}>
            {(eng) => (
              <span class="re-engine-chip" classList={{ ready: eng.available }} title={eng.version ?? eng.note}>
                {eng.id}
              </span>
            )}
          </For>
        </div>
      </div>

      {/* Mode tabs */}
      <nav class="re-tabs" data-tour="re-tabs" role="tablist" aria-label={t("kern.reTitle")}>
        <button type="button" role="tab" aria-selected={tab() === "study"} class="re-tab" classList={{ active: tab() === "study" }} onClick={() => setTab("study")}>
          {t("kern.tabStudy")}
        </button>
        <button type="button" role="tab" aria-selected={tab() === "native"} class="re-tab" classList={{ active: tab() === "native" }} onClick={() => setTab("native")}>
          {t("kern.tabNative")}
          <Show when={activeTarget()?.kind === "native"}>
            <span class="re-tab-badge">{activeTarget()!.stats.functions}</span>
          </Show>
        </button>
        <button type="button" role="tab" aria-selected={tab() === "js"} class="re-tab" classList={{ active: tab() === "js" }} onClick={() => setTab("js")}>
          {t("kern.tabJs")}
          <Show when={activeTarget()?.kind === "java_script"}>
            <span class="re-tab-badge">{activeTarget()!.stats.modules}</span>
          </Show>
        </button>
        <button type="button" role="tab" aria-selected={tab() === "formats"} class="re-tab" classList={{ active: tab() === "formats" }} onClick={() => setTab("formats")}>
          {t("kern.tabFormats")}
        </button>
        <button type="button" role="tab" aria-selected={tab() === "compare"} class="re-tab" classList={{ active: tab() === "compare" }} onClick={() => setTab("compare")}>
          {t("kern.tabCompare")}
        </button>
        <button type="button" class="re-tab" classList={{ active: tab() === "ledger" }} onClick={() => setTab("ledger")}>
          {t("kern.tabEvidence")}
          <Show when={(overview()?.openUnknowns ?? 0) > 0}>
            <span class="re-tab-badge warn">{overview()!.openUnknowns}</span>
          </Show>
        </button>
      </nav>

      <Show when={statusError()}>
        <div class="re-banner-error">
          <span>{statusError()}</span>
          <button type="button" class="btn ghost tiny" onClick={() => setStatusError("")}>
            {t("kern.dismiss")}
          </button>
        </div>
      </Show>

      {/* Main Content */}
      <div class="re-content">
        {/* TAB 1: STUDY & REBUILD */}
        <Show when={tab() === "study"}>
          <div class="re-scroll-pane">
            <div class="re-cards-grid">
              <Show when={activeTarget()} fallback={
                <div class="re-card" data-tour="re-ai-card">
                  <h3>{t("kern.quickStart")}</h3>
                  <p class="re-muted">{t("kern.quickStartBody")}</p>
                  <div class="re-btn-row">
                    <Show when={current()?.directory || activeProject()?.worktree}>
                      <button
                        type="button"
                        class="btn primary tiny"
                        disabled={mode() === "clean_room"}
                        onClick={() => void handleOpenPath(current()?.directory ?? activeProject()?.worktree)}
                      >
                        {t("kern.analyzeCurrentSpace")}
                      </button>
                    </Show>
                    <button
                      type="button"
                      class="btn tiny"
                      onClick={() =>
                        askAiAbout(
                          "Use the `re_*` tools (`re_overview`, `re_triage`, `re_js_analyze`, `re_unknowns`) to inspect the current workspace or open RE target and summarize its architecture.",
                        )
                      }
                    >
                      {t("kern.askAiInvestigate")}
                    </button>
                  </div>
                </div>
              }>
                {(tgt) => (
                  <div class="re-card" data-tour="re-ai-card">
                    <div class="re-card-top">
                      <div>
                        <h3>{tgt().name}</h3>
                        <span class="re-muted">
                          {tgt().format.toUpperCase()} · {tgt().arch ?? tgt().kind} · {formatBytes(tgt().size)}
                        </span>
                      </div>
                      <button
                        type="button"
                        class="btn primary tiny"
                        onClick={() =>
                          askAiAbout(
                            `Investigate RE target "${tgt().name}" (id: ${tgt().id}, path: ${tgt().path}). Start with re_triage and summarize key components, entry points, and unknowns.`,
                          )
                        }
                      >
                        {t("kern.askAiTarget")}
                      </button>
                    </div>
                    <p class="re-summary-text">{tgt().summary}</p>
                    <Show when={tgt().languages.length > 0}>
                      <div class="re-chip-list">
                        <For each={tgt().languages}>{(l) => <span class="re-tag">{l}</span>}</For>
                      </div>
                    </Show>
                    <Show when={tgt().mitigations}>
                      <pre class="re-mini-pre">{JSON.stringify(tgt().mitigations, null, 2)}</pre>
                    </Show>
                  </div>
                )}
              </Show>

              <Show when={activeStudy()}>
                {(study) => (
                  <div class="re-card">
                    <div class="re-card-top">
                      <div>
                        <h3>{study().title}</h3>
                        <span class="re-muted">{study().finalUrl} · HTTP {study().status}</span>
                      </div>
                      <button
                        type="button"
                        class="btn primary tiny"
                        onClick={() =>
                          askAiAbout(
                            `Rebuild an original, clean implementation inspired by the Clean-Room Web Study "${study().title}" (${study().url}). Frameworks detected: ${study().frameworks.join(", ") || "vanilla web"}. Routes: ${study().routes.length}, Endpoints: ${study().endpoints.length}.`,
                          )
                        }
                      >
                        {t("kern.buildClone")}
                      </button>
                    </div>
                    <Show when={study().screenshotBase64}>
                      <img
                        class="re-study-shot"
                        src={`data:image/png;base64,${study().screenshotBase64}`}
                        alt={`Screenshot of ${study().title}`}
                      />
                    </Show>
                    <div class="re-chip-list">
                      <For each={study().frameworks}>{(f) => <span class="re-tag">{f}</span>}</For>
                      <For each={study().fontsDetected}>{(f) => <span class="re-tag muted">{f}</span>}</For>
                    </div>
                    <Show when={study().colorsDetected.length > 0}>
                      <div class="re-palette-row">
                        <For each={study().colorsDetected}>
                          {(hex) => (
                            <span class="re-swatch" title={hex}>
                              <i style={{ background: hex }} />
                              {hex}
                            </span>
                          )}
                        </For>
                      </div>
                    </Show>
                    <Show when={study().expectations.length > 0}>
                      <div class="re-subhead">Candidate Rebuild Expectations ({study().expectations.length})</div>
                      <div class="re-expect-list">
                        <For each={study().expectations.slice(0, 12)}>
                          {(exp) => (
                            <div class="re-expect-row">
                              <span class="re-tag">{String(exp.layer ?? "app")}</span>
                              <span>{String(exp.title ?? exp.target ?? "")}</span>
                            </div>
                          )}
                        </For>
                      </div>
                    </Show>
                  </div>
                )}
              </Show>

              <Show when={rebuildData()}>
                {(plan) => (
                  <div class="re-card re-card-wide">
                    <h3>{t("kern.studyResolvePlan")}</h3>
                    <pre class="re-code-pre">{JSON.stringify(plan(), null, 2)}</pre>
                  </div>
                )}
              </Show>

              <Show when={triageData()}>
                {(tr) => (
                  <div class="re-card re-card-wide">
                    <h3>{t("kern.triageDossier")}</h3>
                    <pre class="re-code-pre">{JSON.stringify(tr(), null, 2)}</pre>
                  </div>
                )}
              </Show>
            </div>
          </div>
        </Show>

        {/* TAB 2: NATIVE CODE */}
        <Show when={tab() === "native"}>
          <Show
            when={activeTarget()?.kind === "native"}
            fallback={<div class="re-empty-state">{t("kern.selectNative")}</div>}
          >
            <div class="re-split">
              <aside class="re-side-list">
                <div class="re-side-search">
                  <input
                    class="re-input"
                    value={fnQuery()}
                    onInput={(e) => setFnQuery(e.currentTarget.value)}
                    placeholder={t("kern.filterFunctions", { count: functionsTotal() })}
                  />
                </div>
                <div class="re-list-scroll">
                  <For each={functions()}>
                    {(f) => (
                      <button
                        type="button"
                        class="re-fn-row"
                        classList={{ active: selectedFn() === f.entry }}
                        onClick={() => activeTarget() && void inspectFunction(activeTarget()!.id, f.entry)}
                      >
                        <div class="re-fn-top">
                          <span class="re-fn-name" classList={{ renamed: f.renamed }}>{f.name}</span>
                          <span class="re-fn-addr">{f.entry}</span>
                        </div>
                        <div class="re-fn-meta">
                          {f.size}B · {f.blocks} blk · {f.calls} calls · {f.callers} refs
                        </div>
                      </button>
                    )}
                  </For>
                </div>
              </aside>

              <section class="re-detail-pane">
                <div class="re-detail-toolbar">
                  <div class="re-seg">
                    <button
                      type="button"
                      classList={{ active: nativeSubView() === "pseudo" }}
                      onClick={() => setNativeSubView("pseudo")}
                    >
                      {t("kern.pseudoC")}
                    </button>
                    <button
                      type="button"
                      classList={{ active: nativeSubView() === "disasm" }}
                      onClick={() => setNativeSubView("disasm")}
                    >
                      {t("kern.assembly")}
                    </button>
                    <button
                      type="button"
                      classList={{ active: nativeSubView() === "xrefs" }}
                      onClick={() => setNativeSubView("xrefs")}
                    >
                      {t("kern.xrefsPath")}
                    </button>
                  </div>

                  <div class="re-annot-group">
                    <input
                      class="re-input tiny"
                      value={renameValue()}
                      onInput={(e) => setRenameValue(e.currentTarget.value)}
                      placeholder={t("kern.renameSymbol")}
                    />
                    <input
                      class="re-input tiny"
                      value={commentValue()}
                      onInput={(e) => setCommentValue(e.currentTarget.value)}
                      placeholder={t("kern.addNote")}
                    />
                    <button type="button" class="btn tiny" onClick={() => void handleSaveAnnotation()}>
                      {t("kern.save")}
                    </button>
                    <button
                      type="button"
                      class="btn primary tiny"
                      onClick={() => {
                        const t = activeTarget();
                        const fnRef = pseudoData()?.name ?? selectedFn();
                        if (!t) return;
                        askAiAbout(
                          `Analyze function \`${fnRef}\` (${pseudoData()?.entry ?? ""}) in "${t.name}". Here is the current pseudo-C:\n\`\`\`c\n${(pseudoData()?.pseudocode ?? "").slice(0, 6000)}\n\`\`\`\nExplain what it does, suggest meaningful renames via re_annotate, and check callers via re_xrefs.`,
                        );
                      }}
                    >
                      Ask AI
                    </button>
                  </div>
                </div>

                <div class="re-detail-scroll">
                  <Show when={nativeSubView() === "pseudo" && pseudoData()}>
                    {(p) => (
                      <div class="re-code-block">
                        <div class="re-code-meta">
                          <strong>{p().signature}</strong>
                          <span>{p().summary}</span>
                        </div>
                        <pre class="re-code-pre">{p().pseudocode}</pre>
                      </div>
                    )}
                  </Show>

                  <Show when={nativeSubView() === "disasm" && disasmData()}>
                    {(d) => (
                      <div class="re-asm-table">
                        <For each={d().instructions}>
                          {(ins) => (
                            <div class="re-asm-row">
                              <span class="re-asm-addr">{ins.address}</span>
                              <span class="re-asm-mnem">{ins.mnemonic}</span>
                              <span class="re-asm-ops">{ins.operands}</span>
                            </div>
                          )}
                        </For>
                      </div>
                    )}
                  </Show>

                  <Show when={nativeSubView() === "xrefs"}>
                    <div class="re-xref-panel">
                      <form
                        class="re-input-group"
                        onSubmit={async (e) => {
                          e.preventDefault();
                          const t = activeTarget();
                          if (!t || !callPathTo().trim()) return;
                          const res = await reApi.callPath(t.id, selectedFn(), callPathTo().trim());
                          setCallPathResult(res);
                        }}
                      >
                        <input
                          class="re-input"
                          value={callPathTo()}
                          onInput={(e) => setCallPathTo(e.currentTarget.value)}
                          placeholder={t("kern.findPathPlaceholder")}
                        />
                        <button type="submit" class="btn tiny">{t("kern.findPath")}</button>
                      </form>
                      <Show when={callPathResult()}>
                        {(cp) => <pre class="re-code-pre">{JSON.stringify(cp(), null, 2)}</pre>}
                      </Show>
                      <Show when={xrefsData()}>
                        {(xr) => <pre class="re-code-pre">{JSON.stringify(xr(), null, 2)}</pre>}
                      </Show>
                    </div>
                  </Show>
                </div>
              </section>
            </div>
          </Show>
        </Show>

        {/* TAB 3: JS & WEB APP */}
        <Show when={tab() === "js"}>
          <Show
            when={activeTarget()?.kind === "java_script"}
            fallback={<div class="re-empty-state">{t("kern.openJs")}</div>}
          >
            <div class="re-split">
              <aside class="re-side-list">
                <div class="re-side-search">
                  <form
                    class="re-input-group"
                    onSubmit={async (e) => {
                      e.preventDefault();
                      const t = activeTarget();
                      if (!t || !jsTraceQuery().trim()) return;
                      const res = await reApi.jsTrace(t.id, jsTraceQuery().trim(), "any", "both");
                      setJsTraceResult(res);
                    }}
                  >
                    <input
                      class="re-input"
                      value={jsTraceQuery()}
                      onInput={(e) => setJsTraceQuery(e.currentTarget.value)}
                      placeholder={t("kern.tracePlaceholder")}
                    />
                    <button type="submit" class="btn tiny">{t("kern.trace")}</button>
                  </form>
                </div>
                <div class="re-list-scroll">
                  <div class="re-group-label">{t("kern.modulesSourcemaps")}</div>
                  <For each={((jsData()?.graph as { modules?: { path: string; role: string; bytes: number }[] } | undefined)?.modules) ?? []}>
                    {(m) => (
                      <button
                        type="button"
                        class="re-fn-row"
                        classList={{ active: jsModulePath() === m.path }}
                        onClick={() => activeTarget() && void openJsSource(activeTarget()!.id, m.path)}
                      >
                        <div class="re-fn-top">
                          <span class="re-fn-name">{m.path}</span>
                          <span class="re-fn-addr">{m.role}</span>
                        </div>
                        <div class="re-fn-meta">{formatBytes(m.bytes)}</div>
                      </button>
                    )}
                  </For>
                </div>
              </aside>

              <section class="re-detail-pane">
                <Show when={jsTraceResult()}>
                  {(tr) => (
                    <div class="re-card">
                      <div class="re-card-top">
                        <h3>{t("kern.featureTrace")}</h3>
                        <button type="button" class="btn ghost tiny" onClick={() => setJsTraceResult(null)}>
                          Clear
                        </button>
                      </div>
                      <pre class="re-code-pre">{JSON.stringify(tr(), null, 2)}</pre>
                    </div>
                  )}
                </Show>
                <div class="re-detail-scroll">
                  <Show when={jsSourceData()}>
                    {(src) => (
                      <div class="re-code-block">
                        <div class="re-code-meta">
                          <strong>{src().path}</strong>
                          <span>
                            {src().sourceKind} · lines {src().startLine}-{src().endLine} / {src().totalLines}
                          </span>
                        </div>
                        <pre class="re-code-pre">{src().content}</pre>
                      </div>
                    )}
                  </Show>
                  <Show when={jsData()}>
                    {(g) => (
                      <div class="re-card" style={{ "margin-top": "12px" }}>
                        <h3>{t("kern.appGraph")}</h3>
                        <pre class="re-code-pre">
                          {JSON.stringify(
                            {
                              appKind: (g().graph as Record<string, unknown>)?.app_kind,
                              entryPoints: (g().graph as Record<string, unknown>)?.entry_points,
                              ipc: (g().graph as Record<string, unknown>)?.ipc,
                              endpoints: (g().graph as Record<string, unknown>)?.endpoints,
                              routes: (g().graph as Record<string, unknown>)?.routes,
                              apiOperations: (g().graph as Record<string, unknown>)?.api_operations,
                              sourceMaps: (g().graph as Record<string, unknown>)?.source_maps,
                            },
                            null,
                            2,
                          )}
                        </pre>
                      </div>
                    )}
                  </Show>
                </div>
              </section>
            </div>
          </Show>
        </Show>

        {/* TAB 4: STRINGS & FORMATS */}
        <Show when={tab() === "formats"}>
          <div class="re-scroll-pane">
            <div class="re-cards-grid">
              <div class="re-card">
                <div class="re-card-top">
                  <h3>{t("kern.extractedStrings")}</h3>
                  <input
                    class="re-input tiny"
                    value={strQuery()}
                    onInput={(e) => setStrQuery(e.currentTarget.value)}
                    placeholder={t("kern.filterStrings")}
                  />
                </div>
                <div class="re-mini-scroll">
                  <For each={strings()}>
                    {(s) => (
                      <div class="re-str-row">
                        <span class="re-asm-addr">{s.addr}</span>
                        <span class="re-str-text">{s.text}</span>
                      </div>
                    )}
                  </For>
                </div>
              </div>

              <Show when={archiveEntries().length > 0}>
                <div class="re-card">
                  <h3>Archive Entries ({archiveEntries().length})</h3>
                  <div class="re-mini-scroll">
                    <For each={archiveEntries()}>
                      {(e) => (
                        <button
                          type="button"
                          class="re-fn-row"
                          onClick={async () => {
                            const t = activeTarget();
                            if (!t) return;
                            const res = await reApi.archiveEntry(t.id, e.path);
                            setArchivePreview(res);
                          }}
                        >
                          <div class="re-fn-top">
                            <span class="re-fn-name">{e.path}</span>
                            <span class="re-fn-addr">{formatBytes(e.size)}</span>
                          </div>
                        </button>
                      )}
                    </For>
                  </div>
                  <Show when={archivePreview()}>
                    {(p) => (
                      <div class="re-code-block" style={{ "margin-top": "10px" }}>
                        <div class="re-code-meta">
                          <strong>{p().path}</strong>
                        </div>
                        <pre class="re-code-pre">{p().content}</pre>
                      </div>
                    )}
                  </Show>
                </div>
              </Show>

              <Show when={activeTarget()?.kind === "sqlite" && formatDetail()}>
                {(fmt) => (
                  <div class="re-card re-card-wide">
                    <h3>{t("kern.sqliteTables")}</h3>
                    <div class="re-btn-row">
                      <For each={((fmt().tables as { name: string; rowCount: number }[]) ?? [])}>
                        {(tbl) => (
                          <button
                            type="button"
                            class="btn tiny"
                            onClick={async () => {
                              const t = activeTarget();
                              if (!t) return;
                              setSqliteTableData(await reApi.sqliteRows(t.id, tbl.name, 0, 50));
                            }}
                          >
                            {tbl.name} ({tbl.rowCount})
                          </button>
                        )}
                      </For>
                    </div>
                    <Show when={sqliteTableData()}>
                      {(rows) => <pre class="re-code-pre">{JSON.stringify(rows(), null, 2)}</pre>}
                    </Show>
                  </div>
                )}
              </Show>

              <Show when={activeTarget()}>
                {(t) => (
                  <div class="re-card re-card-wide">
                    <div class="re-card-top">
                      <h3>Full Format Report ({t().format})</h3>
                      <Show when={t().kind === "native"}>
                        <div class="re-btn-row">
                          <For each={["objdump", "rizin"]}>
                            {(eng) => (
                              <button
                                type="button"
                                class="btn tiny"
                                disabled={!enginesAvailable().some((x) => x.id === eng && x.available)}
                                onClick={async () => {
                                  const out = await reApi.hostEngine(t().id, eng, []);
                                  setHostOut(out);
                                }}
                              >
                                Run {eng}
                              </button>
                            )}
                          </For>
                        </div>
                      </Show>
                    </div>
                    <Show when={hostOut()}>
                      {(ho) => <pre class="re-code-pre">{String(ho().stdout ?? ho().stderr ?? "")}</pre>}
                    </Show>
                    <pre class="re-code-pre">{JSON.stringify(formatDetail(), null, 2)}</pre>
                  </div>
                )}
              </Show>
            </div>
          </div>
        </Show>

        {/* TAB 5: COMPARE DIFF */}
        <Show when={tab() === "compare"}>
          <div class="re-scroll-pane">
            <div class="re-card">
              <h3>{t("kern.compareVersions")}</h3>
              <p class="re-muted">
                Pair functions across builds (exact bytes, masked relocations, Rust demangled names, CFG structure) or compare two JS/Electron bundles.
              </p>
              <div class="re-compare-bar">
                <select class="re-input" value={compareLeft()} onChange={(e) => setCompareLeft(e.currentTarget.value)}>
                  <For each={overview()?.targets ?? []}>{(t) => <option value={t.id}>{t.name} ({t.format})</option>}</For>
                </select>
                <span>vs</span>
                <select class="re-input" value={compareRight()} onChange={(e) => setCompareRight(e.currentTarget.value)}>
                  <For each={overview()?.targets ?? []}>{(t) => <option value={t.id}>{t.name} ({t.format})</option>}</For>
                </select>
                <button
                  type="button"
                  class="btn primary tiny"
                  disabled={!compareLeft() || !compareRight() || compareLeft() === compareRight()}
                  onClick={async () => {
                    try {
                      setCompareResult(await reApi.compare(compareLeft(), compareRight()));
                    } catch (err) {
                      setStatusError(String(err));
                    }
                  }}
                >
                  Run Diff
                </button>
              </div>
              <Show when={compareResult()}>
                {(diff) => (
                  <div style={{ "margin-top": "12px" }}>
                    <p><strong>{String(diff().summary ?? "")}</strong></p>
                    <pre class="re-code-pre">{JSON.stringify(diff(), null, 2)}</pre>
                  </div>
                )}
              </Show>
            </div>
          </div>
        </Show>

        {/* TAB 6: EVIDENCE & UNKNOWNS */}
        <Show when={tab() === "ledger"}>
          <div class="re-split equal">
            <section class="re-card-col">
              <h3>Verified Evidence Ledger ({evidence().length})</h3>
              <div class="re-list-scroll">
                <For each={evidence()}>
                  {(ev) => (
                    <div class="re-ledger-item">
                      <div class="re-fn-top">
                        <span class="re-kind-tag">{ev.operation}</span>
                        <span class="re-badge" classList={{ ok: ev.verified }}>
                          {ev.verified ? t("kern.shaVerified") : t("kern.tamperWarning")}
                        </span>
                      </div>
                      <p class="re-summary-text">{ev.summary}</p>
                      <div class="re-ledger-foot">
                        <code>{ev.evidence_id.slice(0, 18)}…</code>
                        <button
                          type="button"
                          class="btn ghost tiny"
                          onClick={() => {
                            setResolveEvId(ev.evidence_id);
                            notify(t("kern.copiedEvidence"), { tone: "info", timeout: 1400 });
                          }}
                        >
                          {t("kern.reCiteId")}
                        </button>
                      </div>
                    </div>
                  )}
                </For>
              </div>
            </section>

            <section class="re-card-col">
              <h3>{t("kern.unknownsTitle")} ({unknowns().length})</h3>
              <form
                class="re-unk-form"
                onSubmit={(e) => {
                  e.preventDefault();
                  void handleAddUnknown();
                }}
              >
                <input
                  class="re-input"
                  aria-label={t("kern.recordQuestion")}
                  value={newUnkQuestion()}
                  onInput={(e) => setNewUnkQuestion(e.currentTarget.value)}
                  placeholder={t("kern.recordQuestion")}
                />
                <input
                  class="re-input tiny"
                  aria-label={t("kern.reDomain")}
                  value={newUnkDomain()}
                  onInput={(e) => setNewUnkDomain(e.currentTarget.value)}
                  placeholder={t("kern.reDomain")}
                />
                <button type="submit" class="btn primary tiny">{t("kern.add")}</button>
              </form>

              <div class="re-list-scroll">
                <For each={unknowns()}>
                  {(u) => (
                    <div class="re-ledger-item">
                      <div class="re-fn-top">
                        <span class="re-kind-tag">{u.domain} · {u.severity}</span>
                        <span class="re-badge" classList={{ ok: u.status === "resolved" }}>
                          {u.status} (r{u.revision})
                        </span>
                      </div>
                      <p class="re-summary-text"><strong>{u.question}</strong></p>
                      <Show when={u.resolution}>
                        <p class="re-muted">{u.resolution}</p>
                      </Show>
                      <Show when={u.status !== "resolved"}>
                        <div class="re-btn-row">
                          <button
                            type="button"
                            class="btn tiny"
                            onClick={() => setResolveTargetId(resolveTargetId() === u.id ? "" : u.id)}
                          >
                            {t("kern.reResolveEvidence")}
                          </button>
                          <button
                            type="button"
                            class="btn ghost tiny"
                            onClick={() =>
                              askAiAbout(
                                `Investigate RE Unknown "${u.question}" (id: ${u.id}, rev: ${u.revision}, domain: ${u.domain}). Gather concrete Evidence via \`re_*\` tools, then update \`re_unknowns\` with \`add_evidence_for\` and \`resolution\`.`,
                              )
                            }
                          >
                            {t("kern.reInvestigateAi")}
                          </button>
                        </div>
                        <Show when={resolveTargetId() === u.id}>
                          <div class="re-resolve-box">
                            <input
                              class="re-input"
                              aria-label={t("kern.evidencePlaceholder")}
                              value={resolveEvId()}
                              onInput={(e) => setResolveEvId(e.currentTarget.value)}
                              placeholder={t("kern.evidencePlaceholder")}
                            />
                            <input
                              class="re-input"
                              aria-label={t("kern.resolutionPlaceholder")}
                              value={resolveText()}
                              onInput={(e) => setResolveText(e.currentTarget.value)}
                              placeholder={t("kern.resolutionPlaceholder")}
                            />
                            <button type="button" class="btn primary tiny" onClick={() => void handleResolveUnknown(u)}>
                              {t("kern.reConfirmResolution")}
                            </button>
                          </div>
                        </Show>
                      </Show>
                    </div>
                  )}
                </For>
              </div>
            </section>
          </div>
        </Show>
      </div>
    </div>
  );
}
