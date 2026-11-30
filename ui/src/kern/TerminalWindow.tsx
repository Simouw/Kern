import { Show, createEffect, onCleanup, onMount } from "solid-js";
import { Terminal } from "@xterm/xterm";
import { FitAddon } from "@xterm/addon-fit";
import "@xterm/xterm/css/xterm.css";
import type { Session } from "../api";
import { token } from "../api";
import { Icon } from "./icons";
import { setTerminalOpen, t } from "./store";
import { kernTheme, type KernTheme } from "./themePrefs";

function terminalPalette(mode: KernTheme) {
  if (mode === "bone") {
    return {
      background: "#F7F3EA",
      foreground: "#181611",
      cursor: "#181611",
      cursorAccent: "#F7F3EA",
      selectionBackground: "rgba(24, 22, 17, 0.16)",
      black: "#181611",
      red: "#A63327",
      green: "#1D6E49",
      yellow: "#8D600B",
      blue: "#1D5FD6",
      magenta: "#5E38C7",
      cyan: "#146C78",
      white: "#F5F0E6",
      brightBlack: "#645D50",
      brightWhite: "#181611",
    };
  }
  return {
    background: "#0B0C0E",
    foreground: "#F5F3EE",
    cursor: "#F5F3EE",
    cursorAccent: "#0B0C0E",
    selectionBackground: "rgba(245, 243, 238, 0.18)",
    black: "#0B0C0E",
    red: "#EB6E63",
    green: "#5AC994",
    yellow: "#E7B34B",
    blue: "#6AA4FF",
    magenta: "#B197FC",
    cyan: "#72C7CE",
    white: "#F5F3EE",
    brightBlack: "#938C80",
    brightWhite: "#FFFFFF",
  };
}

export default function TerminalWindow(props: { session: Session }) {
  let host: HTMLDivElement | undefined;
  let term: Terminal | undefined;
  let fit: FitAddon | undefined;
  let socket: WebSocket | undefined;
  let observer: ResizeObserver | undefined;
  let lastSession = "";

  function disconnect() {
    if (socket) {
      try {
        socket.send(JSON.stringify({ type: "kill" }));
      } catch {
        /* socket already closed */
      }
      socket.close();
      socket = undefined;
    }
  }

  function connect() {
    disconnect();
    if (!term) return;
    const scheme = window.location.protocol === "https:" ? "wss" : "ws";
    const url = `${scheme}://${window.location.host}/api/session/${props.session.id}/terminal?token=${encodeURIComponent(token())}`;
    const next = new WebSocket(url);
    next.binaryType = "arraybuffer";
    next.onopen = () => {
      term?.writeln(`\x1b[2mKern terminal · ${props.session.directory}\x1b[0m`);
      fit?.fit();
      next.send(JSON.stringify({ type: "resize", cols: term?.cols ?? 80, rows: term?.rows ?? 24 }));
      term?.focus();
    };
    next.onmessage = (event) => {
      if (event.data instanceof ArrayBuffer) term?.write(new Uint8Array(event.data));
      else if (typeof event.data === "string") term?.write(event.data);
    };
    next.onclose = () => {
      term?.writeln("\r\n\x1b[2m[terminal closed]\x1b[0m");
    };
    next.onerror = () => {
      term?.writeln("\r\n\x1b[31m[terminal connection failed]\x1b[0m");
    };
    socket = next;
    const resize = () => {
      if (!term || !host) return;
      fit?.fit();
      if (socket?.readyState === WebSocket.OPEN) {
        socket.send(JSON.stringify({ type: "resize", cols: term.cols, rows: term.rows }));
      }
    };
    observer?.disconnect();
    observer = new ResizeObserver(resize);
    if (host) observer.observe(host);
  }

  onMount(() => {
    if (!host) return;
    term = new Terminal({
      cursorBlink: true,
      fontFamily: '"JetBrains Mono", ui-monospace, monospace',
      fontSize: 12,
      lineHeight: 1.35,
      scrollback: 5000,
      theme: terminalPalette(kernTheme()),
    });
    fit = new FitAddon();
    term.loadAddon(fit);
    term.open(host);
    fit.fit();
    term.onData((data) => {
      if (socket?.readyState === WebSocket.OPEN) {
        socket.send(JSON.stringify({ type: "input", data }));
      }
    });
    connect();
    onCleanup(() => {
      disconnect();
      observer?.disconnect();
      term?.dispose();
      term = undefined;
    });
  });

  createEffect(() => {
    const palette = terminalPalette(kernTheme());
    if (term) term.options.theme = palette;
  });

  createEffect(() => {
    const id = props.session.id;
    if (!lastSession) {
      lastSession = id;
      return;
    }
    if (id !== lastSession) {
      lastSession = id;
      connect();
    }
  });

  return (
    <div class="terminal-shell" role="dialog" aria-modal="true" aria-label={t("kern.terminal")}>
      <header class="terminal-head">
        <span class="terminal-head-icon" aria-hidden="true">
          <Icon name="terminal" size={14} />
        </span>
        <div class="terminal-copy">
          <b>{t("kern.terminal")}</b>
          <span>{props.session.title || t("kern.untitledThread")} · {props.session.directory}</span>
        </div>
        <span class="rc-meta-chip">shell</span>
        <button class="icon-btn" onClick={() => setTerminalOpen(false)} aria-label={t("kern.closeTerminal")}>
          <Icon name="x" size={16} />
        </button>
      </header>
      <div class="terminal-host" ref={host} />
      <div class="terminal-foot">
        <span>{t("kern.ctrlD")}</span>
        <span>{t("kern.confined")}</span>
      </div>
      <Show when={false}><span /></Show>
    </div>
  );
}
