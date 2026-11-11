import { createSignal } from "solid-js";
import type { T } from "../i18n";

type Props = {
  t: T;
  error: string;
  onUnlock: (token: string) => void;
};

export default function TokenGate(props: Props) {
  const [value, setValue] = createSignal("");
  return (
    <div class="gate">
      <form
        class="gate-card"
        onSubmit={(event) => {
          event.preventDefault();
          if (value().trim()) props.onUnlock(value().trim());
        }}
      >
        <div class="mark" aria-hidden="true">
          <span /><span /><span /><span /><span /><span />
        </div>
        <h1 class="display small">{props.t("gate.title")}</h1>
        <p class="micro faint">{props.t("gate.sub")}</p>
        <input
          class="input"
          type="password"
          autofocus
          placeholder="session token"
          value={value()}
          onInput={(event) => setValue(event.currentTarget.value)}
        />
        <button class="btn primary" type="submit">
          {props.t("gate.button")}
        </button>
        <p class="micro faint gate-hint">
          Le jeton est affiché par <code>rcode serve</code>.
        </p>
        {props.error ? <p class="error-text">{props.error}</p> : null}
      </form>
    </div>
  );
}
