import { For, Show, createEffect, createMemo, createSignal } from "solid-js";
import type { ModelInfo } from "../api";
import { createPresence } from "./effects";
import { BrandIcon, BRAND_COLORS, Icon } from "./icons";
import {
  composerModel,
  modelBrand,
  modelById,
  modelCatalogOpen,
  modelFavorites,
  modelPickerAnchor,
  modelPickerOpen,
  models,
  openSettings,
  providerBrand,
  providers,
  recentModels,
  selectModel,
  setModelCatalogOpen,
  setModelPickerOpen,
  toggleModelFavorite,
} from "./store";

function providerName(id: string, list: Record<string, { name?: string }>) {
  return list[id]?.name ?? id;
}

function modelId(model: ModelInfo) {
  return `${model.providerID}/${model.modelID}`;
}

function matches(model: ModelInfo, query: string) {
  const value = query.trim().toLowerCase();
  if (!value) return true;
  return `${model.providerID} ${model.modelID} ${model.name} ${model.family ?? ""}`.toLowerCase().includes(value);
}

function ModelRow(props: { model: ModelInfo; onPick: () => void }) {
  const id = () => modelId(props.model);
  const brand = () => modelBrand(props.model);
  const provider = () => providerBrand(props.model.providerID);
  const favorite = () => modelFavorites().includes(id());
  const selected = () => composerModel() === id();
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
            {providerName(props.model.providerID, providers())}
            {props.model.context ? ` · ${Math.round(props.model.context / 1000)}k` : ""}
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
        onClick={(e) => {
          e.stopPropagation();
          toggleModelFavorite(id());
        }}
      >
        <Icon name="star" size={13} />
      </button>
    </div>
  );
}

export default function ModelPicker() {
  const [query, setQuery] = createSignal("");
  const [showAllConfigured, setShowAllConfigured] = createSignal(false);
  let searchInput: HTMLInputElement | undefined;

  const needClose = () => {
    setModelPickerOpen(false);
    setQuery("");
    setShowAllConfigured(false);
  };

  createEffect(() => {
    if (modelPickerOpen()) {
      queueMicrotask(() => searchInput?.focus());
    }
  });

  // Strictly restrict selectable models to providers configured & ready for the user.
  const configuredProviderIds = createMemo(() => {
    const map = providers();
    return new Set(Object.values(map).filter((p) => p.configured).map((p) => p.id));
  });

  const configuredModels = createMemo(() => {
    const activeSet = configuredProviderIds();
    return models().filter((model) => activeSet.has(model.providerID));
  });

  // Favorites ordered by most recently used first, then user's favorite list order.
  const favoriteModels = createMemo(() => {
    const recents = recentModels();
    const favOrder = modelFavorites();
    return configuredModels()
      .filter((model) => favOrder.includes(modelId(model)))
      .filter((model) => matches(model, query()))
      .sort((a, b) => {
        const ra = recents.indexOf(modelId(a));
        const rb = recents.indexOf(modelId(b));
        if (ra !== -1 || rb !== -1) {
          if (ra === -1) return 1;
          if (rb === -1) return -1;
          return ra - rb;
        }
        return favOrder.indexOf(modelId(a)) - favOrder.indexOf(modelId(b));
      });
  });

  // Exactly 1 non-favorite "last used" model (falls back to current active model if not starred).
  const lastUsedNonFavorite = createMemo(() => {
    if (query().trim()) return null;
    const favs = new Set(modelFavorites());
    const candidates = [...recentModels(), composerModel()].filter(Boolean);
    for (const candidateId of candidates) {
      if (favs.has(candidateId)) continue;
      const found = configuredModels().find((model) => modelId(model) === candidateId);
      if (found) return found;
    }
    return null;
  });

  const otherConfiguredModels = createMemo(() => {
    const favs = new Set(modelFavorites());
    const lastId = lastUsedNonFavorite() ? modelId(lastUsedNonFavorite()!) : "";
    return configuredModels()
      .filter((model) => {
        const id = modelId(model);
        return !favs.has(id) && id !== lastId;
      })
      .filter((model) => matches(model, query()));
  });

  const hasSearch = () => query().trim().length > 0;
  const visibleOthers = createMemo(() =>
    hasSearch() || showAllConfigured() || (favoriteModels().length === 0 && !lastUsedNonFavorite())
      ? otherConfiguredModels()
      : [],
  );

  function pick(model: ModelInfo) {
    selectModel(modelId(model));
    needClose();
  }

  function openSetup() {
    needClose();
    openSettings("providers");
  }

  const anchorStyle = createMemo(() => {
    const a = modelPickerAnchor();
    if (!a || window.innerWidth <= 819) {
      return {
        left: "50%",
        bottom: "88px",
        top: "auto",
        transform: "translateX(-50%)",
      };
    }
    const panelWidth = Math.min(400, window.innerWidth - 24);
    const left = Math.max(12, Math.min(a.left, window.innerWidth - panelWidth - 12));
    const bottom = Math.max(12, window.innerHeight - a.top + 8);
    const maxHeight = Math.min(460, Math.max(220, a.top - 22));
    return {
      left: `${Math.round(left)}px`,
      bottom: `${Math.round(bottom)}px`,
      top: "auto",
      width: `${panelWidth}px`,
      height: "auto",
      "max-height": `${Math.round(maxHeight)}px`,
    };
  });

  const pickerPresence = createPresence(modelPickerOpen, 170);

  return (
    <Show when={pickerPresence.mounted()}>
      <div class="menu-scrim" data-state={pickerPresence.phase()} onClick={needClose} />
      <section
        class="floating model-window model-window-anchored"
        data-state={pickerPresence.phase()}
        aria-label="Models"
        style={anchorStyle()}
        onClick={(e) => e.stopPropagation()}
      >
        <header class="floating-head model-win-head">
          <span class="floating-title">
            <b>Models</b>
            <span>
              {configuredModels().length} available · {configuredProviderIds().size} configured provider{configuredProviderIds().size === 1 ? "" : "s"}
            </span>
          </span>
          <button class="icon-btn" onClick={needClose} aria-label="Close">
            <Icon name="x" size={15} />
          </button>
        </header>
        <div class="floating-body model-picker-body">
          <div class="model-search">
            <Icon name="search" size={14} />
            <input
              ref={searchInput}
              placeholder="Search your active models…"
              value={query()}
              onInput={(event) => setQuery(event.currentTarget.value)}
              onKeyDown={(event) => {
                if (event.key === "Escape") {
                  event.preventDefault();
                  needClose();
                }
              }}
              spellcheck={false}
            />
          </div>
          <div class="model-picker-scroll">
            <Show
              when={configuredModels().length > 0}
              fallback={
                <div class="model-empty-setup">
                  <p>No providers are connected yet.</p>
                  <button type="button" class="btn primary small" onClick={openSetup}>
                    <Icon name="sliders" size={13} /> Setup providers in Settings
                  </button>
                </div>
              }
            >
              <Show when={favoriteModels().length > 0}>
                <div class="model-section">Favorites</div>
                <For each={favoriteModels()}>
                  {(model) => <ModelRow model={model} onPick={() => pick(model)} />}
                </For>
              </Show>

              <Show when={lastUsedNonFavorite()}>
                {(model) => (
                  <>
                    <div class="model-section">Last used</div>
                    <ModelRow model={model()} onPick={() => pick(model())} />
                  </>
                )}
              </Show>

              <Show when={visibleOthers().length > 0}>
                <div class="model-section">
                  {hasSearch() ? "Matching models" : "Available from your providers"}
                </div>
                <For each={visibleOthers()}>
                  {(model) => <ModelRow model={model} onPick={() => pick(model)} />}
                </For>
              </Show>

              <Show
                when={
                  !hasSearch() &&
                  otherConfiguredModels().length > 0 &&
                  (favoriteModels().length > 0 || Boolean(lastUsedNonFavorite()))
                }
              >
                <button
                  type="button"
                  class="model-expand-btn"
                  onClick={() => setShowAllConfigured((v) => !v)}
                >
                  <Icon name={showAllConfigured() ? "chevron-up" : "chevron-down"} size={13} />
                  <span>
                    {showAllConfigured()
                      ? "Hide other models"
                      : `Show all models from configured providers (${otherConfiguredModels().length})`}
                  </span>
                </button>
              </Show>

              <Show
                when={
                  favoriteModels().length === 0 &&
                  !lastUsedNonFavorite() &&
                  visibleOthers().length === 0
                }
              >
                <p class="model-empty">No models match in your configured providers.</p>
              </Show>
            </Show>
          </div>
          <div class="model-picker-footer">
            <button type="button" class="btn small" onClick={openSetup}>
              <Icon name="sliders" size={13} /> Provider &amp; model setup
            </button>
            <Show when={modelById(composerModel())}>
              {(cur) => <span>Active: {cur().name || cur().modelID}</span>}
            </Show>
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
  const configuredIds = createMemo(
    () => new Set(Object.values(providers()).filter((p) => p.configured).map((p) => p.id)),
  );
  const providerIds = createMemo(() =>
    [...new Set(models().map((model) => model.providerID))].filter((id) => configuredIds().has(id)),
  );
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

  const catalogPresence = createPresence(modelCatalogOpen, 200);

  return (
    <Show when={catalogPresence.mounted()}>
      <div class="fullscreen catalog" data-state={catalogPresence.phase()} role="dialog" aria-modal="true" aria-label="Models and providers">
        <aside class="fullscreen-side">
          <div class="fullscreen-side-head">
            <b>Configured Providers</b>
            <button class="icon-btn" style={{ "margin-left": "auto" }} onClick={() => setModelCatalogOpen(false)} aria-label="Close">
              <Icon name="x" size={15} />
            </button>
          </div>
          <nav class="fullscreen-nav">
            <button classList={{ active: !provider() }} onClick={() => setProvider(null)}>
              <Icon name="layers" size={15} /> All active <span class="catalog-count">{providerIds().length}</span>
            </button>
            <For each={providerIds()}>
              {(id) => (
                <button classList={{ active: provider() === id }} onClick={() => setProvider(id)}>
                  <span class="catalog-provider-logo">
                    <BrandIcon name={providerBrand(id)} size={14} color={BRAND_COLORS[providerBrand(id)] ?? "currentColor"} />
                  </span>
                  {providerName(id, providers())}
                </button>
              )}
            </For>
          </nav>
          <div style={{ "margin-top": "auto", padding: "8px" }}>
            <button class="btn ghost small" style={{ width: "100%", "justify-content": "flex-start" }} onClick={() => { setModelCatalogOpen(false); openSettings("providers"); }}>
              <Icon name="plus" size={13} /> Setup providers
            </button>
          </div>
        </aside>
        <main class="fullscreen-main">
          <header class="fullscreen-head">
            <button class="icon-btn" onClick={() => setModelCatalogOpen(false)} aria-label="Back">
              <Icon name="arrow-left" size={16} />
            </button>
            <h2>Configured Models</h2>
            <div class="model-search" style={{ width: "260px", "margin-left": "auto" }}>
              <Icon name="search" size={14} />
              <input placeholder="Search models…" value={query()} onInput={(event) => setQuery(event.currentTarget.value)} spellcheck={false} />
            </div>
          </header>
          <div class="fullscreen-content">
            <Show
              when={groups().length > 0}
              fallback={
                <div class="model-empty-setup">
                  <p>No active provider models found.</p>
                  <button class="btn primary small" onClick={() => { setModelCatalogOpen(false); openSettings("providers"); }}>
                    Configure providers in Settings
                  </button>
                </div>
              }
            >
              <For each={groups()}>
                {(group) => (
                  <section class="catalog-group">
                    <div class="catalog-group-head">
                      <span class="catalog-provider-logo">
                        <BrandIcon name={providerBrand(group.id)} size={16} color={BRAND_COLORS[providerBrand(group.id)] ?? "currentColor"} />
                      </span>
                      <b>{providerName(group.id, providers())}</b>
                      <span>{group.models.length} {group.models.length === 1 ? "model" : "models"}</span>
                      <button class="btn ghost tiny" style={{ "margin-left": "auto" }} onClick={() => { setModelCatalogOpen(false); openSettings("providers"); }}>
                        Manage
                      </button>
                    </div>
                    <For each={query() || expanded()[group.id] ? group.models : group.models.slice(0, 8)}>
                      {(model) => (
                        <ModelRow
                          model={model}
                          onPick={() => {
                            selectModel(modelId(model));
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
