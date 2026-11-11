import { createMemo, createSignal, For, Show } from "solid-js";
import type { AgentInfo, ModelInfo, Session } from "../api";
import type { T } from "../i18n";

type Props = {
  t: T;
  session: Session;
  models: ModelInfo[];
  agents: AgentInfo[];
  busy: boolean;
  disabled: boolean;
  onSend: (text: string, model: string | undefined, agent: string | undefined) => void;
  onStop: () => void;
};

function label(model: ModelInfo) {
  return `${model.providerID}/${model.modelID}`;
}

export default function Composer(props: Props) {
  const [text, setText] = createSignal("");
  const [model, setModel] = createSignal(
    props.session.model ? `${props.session.model.providerId}/${props.session.model.modelId}` : "",
  );
  const [agent, setAgent] = createSignal(props.session.agent ?? "build");
  let area: HTMLTextAreaElement | undefined;

  const modelValue = createMemo(() => {
    if (model() && props.models.some((item) => label(item) === model())) return model();
    const sessionModel = props.session.model;
    if (sessionModel) {
      const candidate = `${sessionModel.providerId}/${sessionModel.modelId}`;
      if (props.models.some((item) => label(item) === candidate)) return candidate;
    }
    const preferred =
      props.models.find(
        (item) => item.providerID === "opencode-go" && item.modelID === "deepseek-v4.1-flash",
      ) ??
      props.models.find((item) => item.providerID === "opencode-go") ??
      props.models[0];
    return preferred ? label(preferred) : "";
  });

  function submit() {
    const value = text().trim();
    if (!value || props.busy || props.disabled) return;
    props.onSend(value, modelValue() || undefined, agent() || undefined);
    setText("");
    if (area) area.style.height = "auto";
  }

  return (
    <div class="composer">
      <textarea
        ref={area}
        class="composer-input"
        placeholder={props.t("session.composer")}
        value={text()}
        disabled={props.disabled}
        rows={1}
        onInput={(event) => {
          setText(event.currentTarget.value);
          event.currentTarget.style.height = "auto";
          event.currentTarget.style.height = `${Math.min(event.currentTarget.scrollHeight, 220)}px`;
        }}
        onKeyDown={(event) => {
          if (event.key === "Enter" && !event.shiftKey) {
            event.preventDefault();
            submit();
          }
        }}
      />
      <div class="composer-bar">
        <div class="composer-selects">
          <label class="micro" for="model">
            {props.t("session.modelLabel")}
          </label>
          <select
            id="model"
            class="select"
            value={modelValue()}
            onChange={(event) => setModel(event.currentTarget.value)}
          >
            <For each={props.models}>
              {(item) => <option value={label(item)}>{label(item)}</option>}
            </For>
          </select>
          <label class="micro" for="agent">
            {props.t("session.agentLabel")}
          </label>
          <select
            id="agent"
            class="select"
            value={agent()}
            onChange={(event) => setAgent(event.currentTarget.value)}
          >
            <For each={props.agents.filter((item) => item.mode === "primary")}>
              {(item) => <option value={item.name}>{item.name}</option>}
            </For>
          </select>
        </div>
        <div class="composer-actions">
          <span class="micro faint">⇧⏎ ligne</span>
          <Show
            when={!props.busy}
            fallback={
              <button class="btn danger" onClick={props.onStop}>
                {props.t("session.stop")}
              </button>
            }
          >
            <button class="btn primary" disabled={props.disabled || !text().trim()} onClick={submit}>
              {props.t("session.send")}
            </button>
          </Show>
        </div>
      </div>
    </div>
  );
}
