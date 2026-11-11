import { createSignal, For, onMount, Show } from "solid-js";
import { api, loadToken, type Meter } from "../api";
import type { Lang, T } from "../i18n";

type Props = {
  t: T;
  lang: Lang;
  onLanguage: (lang: Lang) => void;
  onToken: (token: string) => void;
};

type Usage = {
  connected: boolean;
  org?: { id?: string; name?: string };
  go?: { rolling: Meter; weekly: Meter; monthly: Meter };
  budgets?: unknown[];
};

export default function Settings(props: Props) {
  const [providers, setProviders] = createSignal<Record<string, { id: string; name: string; models: Record<string, unknown> }>>({});
  const [usage, setUsage] = createSignal<Usage | null>(null);
  const [tokenInput, setTokenInput] = createSignal("");
  const [saved, setSaved] = createSignal(false);

  onMount(() => {
    void api.providers().then(setProviders).catch(() => undefined);
    void api.usage().then(setUsage).catch(() => undefined);
  });

  function meterList(u: Usage) {
    if (!u.go) return [];
    return [
      { key: "ROLLING", meter: u.go.rolling },
      { key: "WEEKLY", meter: u.go.weekly },
      { key: "MONTHLY", meter: u.go.monthly },
    ];
  }

  return (
    <div class="settings">
      <header class="settings-head">
        <p class="micro">R-CODE · CONFIG</p>
        <h1 class="display small">{props.t("settings.title")}</h1>
      </header>

      <section class="settings-block">
        <div class="section-head">
          <p class="micro">{props.t("settings.appearance")}</p>
        </div>
        <div class="form-row">
          <label class="micro" for="lang">
            {props.t("settings.language")}
          </label>
          <div class="segmented">
            <button classList={{ active: props.lang === "fr" }} onClick={() => props.onLanguage("fr")}>
              FR
            </button>
            <button classList={{ active: props.lang === "en" }} onClick={() => props.onLanguage("en")}>
              EN
            </button>
          </div>
        </div>
        <div class="form-row">
          <span class="micro">{props.t("settings.token")}</span>
          <div class="row">
            <input
              class="input"
              type="password"
              placeholder={loadToken() ? "••••••••••••" : ""}
              value={tokenInput()}
              onInput={(event) => setTokenInput(event.currentTarget.value)}
            />
            <button
              class="btn ghost"
              onClick={() => {
                if (!tokenInput().trim()) return;
                props.onToken(tokenInput().trim());
                setTokenInput("");
                setSaved(true);
                window.setTimeout(() => setSaved(false), 1600);
              }}
            >
              {props.t("settings.save")}
            </button>
          </div>
          <p class="micro faint">{props.t("settings.tokenHelp")}</p>
          <Show when={saved()}>
            <p class="micro ok-text">OK</p>
          </Show>
        </div>
      </section>

      <section class="settings-block">
        <div class="section-head">
          <p class="micro">{props.t("settings.providers")}</p>
          <span class="micro faint">{Object.keys(providers()).length.toString().padStart(2, "0")}</span>
        </div>
        <div class="provider-list">
          <For each={Object.values(providers())}>
            {(provider) => (
              <div class="provider-row">
                <span class="provider-name">{provider.name || provider.id}</span>
                <span class="micro faint">
                  {Object.keys(provider.models).length} {props.t("settings.models")}
                </span>
                <span class="micro">{provider.id === "opencode-go" ? "CONSOLE" : ""}</span>
              </div>
            )}
          </For>
        </div>
      </section>

      <section class="settings-block">
        <div class="section-head">
          <p class="micro">{props.t("settings.usage")}</p>
          <span class="badge" classList={{ live: usage()?.connected }}>
            <span class="status-dot" classList={{ ok: usage()?.connected }} />
            {usage()?.connected ? props.t("settings.connected") : props.t("settings.disconnected")}
          </span>
        </div>
        <Show when={usage()?.connected}>
          <p class="micro faint">{usage()?.org?.name ?? usage()?.org?.id ?? ""}</p>
          <div class="meters">
            <For each={usage() ? meterList(usage()!) : []}>
              {(entry) => (
                <div class="meter-row">
                  <span class="micro">{entry.key}</span>
                  <div class="meter">
                    <span style={{ width: `${Math.min(100, entry.meter.percent)}%` }} />
                  </div>
                  <span class="micro tabular">{entry.meter.percent.toFixed(1)}%</span>
                  <span class="micro faint">{entry.meter.status}</span>
                </div>
              )}
            </For>
          </div>
        </Show>
        <Show when={usage() && !usage()?.connected}>
          <p class="micro faint">
            Connectez OpenCode Console avec <code>rcode auth login opencode</code>.
          </p>
        </Show>
      </section>
    </div>
  );
}
