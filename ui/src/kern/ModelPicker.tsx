import { For, Show, createMemo, createSignal } from "solid-js";
import type { ModelInfo } from "../api";
import { BrandIcon, BRAND_COLORS, Icon } from "./icons";
import {
  modelFavorites,
  modelBrand,
  modelById,
  modelCatalogOpen,
  modelPickerOpen,
  models,
  openModelCatalog,
  openSettings,
  providerBrand,
  providers,
  recentModels,
  selectModel,
  setModelCatalogOpen,
  setModelPickerOpen,
  toggleModelFavorite,
  composerModel,
} from "./store";

function providerName(id: string, list: Record<string, { name?: string }>) {
  return list[id]?.name ?? id;
}

function matches(model: ModelInfo, query: string) {
  const value = query.trim().toLowerCase();
  if (!value) return true;
  return `${model.providerID} ${model.modelID} ${model.name} ${model.family ?? ""}`.toLowerCase().includes(value);
}

function ModelRow(props: { model: ModelInfo; onPick: () => void }) {
  const brand = () => modelBrand(props.model);
  const provider = () => providerBrand(props.model.providerID);
  const favorite = () => modelFavorites().includes(`${props.model.providerID}/${props.model.modelID}`);
  const selected = () => composerModel() === `${props.model.providerID}/${props.model.modelID}`;
  return (
    <div class="model-row" classList={{ selected: selected() }}>
      <button class="model-row-main" onClick={props.onPick}>
        <span class="model-logo-stack">
          <span class="model-logo-main">
            <BrandIcon name={brand()} size={18} color={BRAND_COLORS[brand()] ?? "currentColor"} />
          </span>
          <span class="model-logo-provider">
            <BrandIcon name={provider()} size={9} color={BRAND_COLORS[provider()] ?? "currentColor"} />
          </span>
        </span>
        <span class="model-row-copy">
          <span class="model-row-name">{props.model.name || props.model.modelID}</span>
          <span class="model-row-meta">
            {providerName(props.model.providerID, providers())} · {Math.round((props.model.context || 0) / 1000)}k
            {props.model.toolCall ? " · tools" : ""}
            {props.model.reasoning ? " · reasoning" : ""}
          </span>
        </span>
        <Show when={selected()}>
          <Icon name="check" size={14} />
        </Show>
      </button>
      <button
        class="model-star"
        classList={{ active: favorite() }}
        aria-label={favorite() ? "Remove favorite" : "Add favorite"}
        aria-pressed={favorite()}
        onClick={() => toggleModelFavorite(`${props.model.providerID}/${props.model.modelID}`)}
      >
        <Icon name="star" size={13} />
      </button>
    </div>
  );
}

export default function ModelPicker() {
  const [query, setQuery] = createSignal("");
  const needClose = () => {
    setModelPickerOpen(false);
    setQuery("");
  };
  const filtered = createMemo(() => models().filter((model) => matches(model, query())));
  const favoriteModels = createMemo(() =>
    filtered().filter((model) => modelFavorites().includes(`${model.providerID}/${model.modelID}`)),
  );
  const recent = createMemo(() =>
    filtered()
      .filter((model) => !modelFavorites().includes(`${model.providerID}/${model.modelID}`))
      .filter((model) => recentModels().includes(`${model.providerID}/${model.modelID}`)),
  );
  const suggested = createMemo(() =>
    filtered()
      .filter(
        (model) =>
          !modelFavorites().includes(`${model.providerID}/${model.modelID}`) &&
          !recentModels().includes(`${model.providerID}/${model.modelID}`),
      )
      .slice(0, query() ? 20 : 7),
  );

  function pick(model: ModelInfo) {
    selectModel(`${model.providerID}/${model.modelID}`);
    needClose();
  }

  return (
    <Show when={modelPickerOpen()}>
      <section class="floating model-window" aria-label="Models" style={{ left: "auto", right: "18px", top: "108px" }}>
        <header class="floating-head">
          <span class="floating-title">
            <b>Models</b>
            <span>{models().length} available · {new Set(models().map((model) => model.providerID)).size} providers</span>
          </span>
          <button class="icon-btn" onClick={needClose} aria-label="Close">
            <Icon name="x" size={15} />
          </button>
        </header>
        <div class="floating-body model-picker-body">
          <div class="model-search" style={{ margin: "0 0 8px" }}>
            <Icon name="search" size={14} />
            <input
              placeholder="Search a model or provider…"
              value={query()}
              onInput={(event) => setQuery(event.currentTarget.value)}
              spellcheck={false}
            />
          </div>
          <div class="model-picker-scroll">
            <Show when={favoriteModels().length > 0}>
              <div class="model-section">Favorites</div>
              <For each={favoriteModels()}>{(model) => <ModelRow model={model} onPick={() => pick(model)} />}</For>
            </Show>
            <Show when={recent().length > 0 && !query()}>
              <div class="model-section">Recent</div>
              <For each={recent()}>{(model) => <ModelRow model={model} onPick={() => pick(model)} />}</For>
            </Show>
            <Show when={suggested().length > 0}>
              <div class="model-section">{query() ? "Results" : "More models"}</div>
              <For each={suggested()}>{(model) => <ModelRow model={model} onPick={() => pick(model)} />}</For>
            </Show>
            <Show when={filtered().length === 0}>
              <p class="model-empty">No models match.</p>
            </Show>
          </div>
          <div class="model-picker-footer">
            <button class="btn small" onClick={() => { setModelPickerOpen(false); openModelCatalog(); }}>
              <Icon name="layers" size={13} /> Browse all models &amp; providers
            </button>
            <span>{models().length} models</span>
          </div>
        </div>
      </section>
    </Show>
  );
}

export function ModelCatalog() {
  const [query, setQuery] = createSignal("");
  const [provider, setProvider] = createSignal<string | null>(null);
  const [expanded, setExpanded] = createSignal<Record<string, boolean>>({});
  const providerIds = createMemo(() => [...new Set(models().map((model) => model.providerID))]);
  const groups = createMemo(() =>
    providerIds()
      .filter((id) => !provider() || id === provider())
      .map((id) => ({
        id,
        models: models()
          .filter((model) => model.providerID === id)
          .filter((model) => matches(model, query())),
      }))
      .filter((group) => group.models.length > 0),
  );

  return (
    <Show when={modelCatalogOpen()}>
    <div class="fullscreen catalog" role="dialog" aria-modal="true" aria-label="Models and providers">
      <aside class="fullscreen-side">
        <div class="fullscreen-side-head">
          <b>Models &amp; Providers</b>
          <button class="icon-btn" style={{ "margin-left": "auto" }} onClick={() => setModelCatalogOpen(false)} aria-label="Close">
            <Icon name="x" size={15} />
          </button>
        </div>
        <nav class="fullscreen-nav">
          <button classList={{ active: !provider() }} onClick={() => setProvider(null)}>
            <Icon name="layers" size={15} /> All providers <span class="catalog-count">{providerIds().length}</span>
          </button>
          <For each={providerIds()}>
            {(id) => (
              <button classList={{ active: provider() === id }} onClick={() => setProvider(id)}>
                <span class="catalog-provider-logo">
                  <BrandIcon name={providerBrand(id)} size={14} color={BRAND_COLORS[providerBrand(id)] ?? "currentColor"} />
                </span>
                {providerName(id, providers())}
                <Show when={providers()[id]?.configured}>
                  <span class="catalog-connected"><Icon name="check" size={11} /></span>
                </Show>
              </button>
            )}
          </For>
        </nav>
        <div style={{ "margin-top": "auto", padding: "8px" }}>
          <button class="btn ghost small" style={{ width: "100%", "justify-content": "flex-start" }} onClick={() => { setModelCatalogOpen(false); openSettings("providers"); }}>
            <Icon name="plus" size={13} /> Add provider
          </button>
        </div>
      </aside>
      <main class="fullscreen-main">
        <header class="fullscreen-head">
          <button class="icon-btn" onClick={() => setModelCatalogOpen(false)} aria-label="Back">
            <Icon name="arrow-left" size={16} />
          </button>
          <h2>Models &amp; Providers</h2>
          <div class="model-search" style={{ width: "260px", "margin-left": "auto" }}>
            <Icon name="search" size={14} />
            <input placeholder="Search models…" value={query()} onInput={(event) => setQuery(event.currentTarget.value)} spellcheck={false} />
          </div>
        </header>
        <div class="fullscreen-content">
          <Show when={groups().length > 0} fallback={<p class="spotlight-empty">No models match.</p>}>
            <For each={groups()}>
              {(group) => (
                <section class="catalog-group">
                  <div class="catalog-group-head">
                    <span class="catalog-provider-logo">
                      <BrandIcon name={providerBrand(group.id)} size={16} color={BRAND_COLORS[providerBrand(group.id)] ?? "currentColor"} />
                    </span>
                    <b>{providerName(group.id, providers())}</b>
                    <span>{group.models.length} {group.models.length === 1 ? "model" : "models"}</span>
                    <button class="link-btn" style={{ "margin-left": "auto", "font-size": "10.5px" }} onClick={() => { setModelCatalogOpen(false); openSettings("providers"); }}>
                      Manage
                    </button>
                  </div>
                  <For each={query() || expanded()[group.id] ? group.models : group.models.slice(0, 8)}>
                    {(model) => (
                      <ModelRow
                        model={model}
                        onPick={() => {
                          selectModel(`${model.providerID}/${model.modelID}`);
                          setModelCatalogOpen(false);
                        }}
                      />
                    )}
                  </For>
                  <Show when={!query() && !expanded()[group.id] && group.models.length > 8}>
                    <button
                      class="catalog-more"
                      onClick={() => setExpanded((all) => ({ ...all, [group.id]: true }))}
                    >
                      Show {group.models.length - 8} more
                    </button>
                  </Show>
                </section>
              )}
            </For>
          </Show>
        </div>
      </main>
    </div>
    </Show>
  );
}
