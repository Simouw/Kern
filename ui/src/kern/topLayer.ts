import { createEffect, createSignal, onCleanup } from "solid-js";

export const SUPPORTS_CLOSED_BY =
  typeof HTMLDialogElement !== "undefined" && "closedBy" in HTMLDialogElement.prototype;

export const SUPPORTS_POPOVER =
  typeof HTMLElement !== "undefined" && typeof HTMLElement.prototype.showPopover === "function";

export const SUPPORTS_ANCHOR =
  typeof CSS !== "undefined" &&
  typeof CSS.supports === "function" &&
  CSS.supports("anchor-name: --a") &&
  CSS.supports("position-area: center");

/**
 * Binds Solid open state to a native modal <dialog> invoked via .showModal(),
 * preserving top-layer modal isolation, closedby light-dismiss (plus pointer-bounds
 * fallback for browsers without closedBy), Escape cancel handling, and focus restoration.
 */
export function useModalDialog(
  isOpen: () => boolean,
  onDismiss: () => void,
  options: { lightDismiss?: boolean } = {},
) {
  const lightDismiss = options.lightDismiss ?? true;
  const [el, setEl] = createSignal<HTMLDialogElement | undefined>();
  let pointerStartedOutside = false;

  createEffect(() => {
    const dialog = el();
    if (!dialog) return;

    dialog.setAttribute("closedby", lightDismiss ? "any" : "closerequest");

    const openNow = isOpen();
    if (openNow && !dialog.open) {
      try {
        dialog.showModal();
      } catch {
        // Fallback if already open or detached during teardown
      }
    }
  });

  function ref(node: HTMLDialogElement) {
    setEl(node);
    onCleanup(() => {
      if (node.open) {
        try {
          node.close();
        } catch {
          // ignore cleanup close error
        }
      }
      setEl(undefined);
    });
  }

  function onCancel(event: Event) {
    event.preventDefault();
    onDismiss();
  }

  function onClose() {
    if (isOpen()) onDismiss();
  }

  function onPointerDown(event: PointerEvent) {
    const dialog = el();
    if (!dialog || SUPPORTS_CLOSED_BY || !lightDismiss) return;
    pointerStartedOutside = event.target === dialog;
  }

  function onPointerUp(event: PointerEvent) {
    const dialog = el();
    if (!dialog || SUPPORTS_CLOSED_BY || !lightDismiss) return;
    if (pointerStartedOutside && event.target === dialog) {
      onDismiss();
    }
    pointerStartedOutside = false;
  }

  return {
    ref,
    onCancel,
    onClose,
    onPointerDown,
    onPointerUp,
  };
}

/**
 * Connects a mounted popover element to native Popover API top-layer promotion
 * using popover="manual" with deterministic Escape + outside-pointerdown dismissal.
 */
export function useNativePopover(
  isOpen: () => boolean,
  onDismiss: () => void,
) {
  const [el, setEl] = createSignal<HTMLElement | undefined>();

  createEffect(() => {
    const node = el();
    if (!node || !SUPPORTS_POPOVER) return;
    const openNow = isOpen();
    if (openNow) {
      try {
        if (!node.matches(":popover-open")) node.showPopover();
      } catch {
        // ignore transient teardown errors
      }

      const onPointerDown = (event: PointerEvent) => {
        const target = event.target as Node | null;
        if (!target || node.contains(target)) return;
        onDismiss();
      };
      const onKeyDown = (event: KeyboardEvent) => {
        if (event.key === "Escape") {
          event.preventDefault();
          event.stopPropagation();
          onDismiss();
        }
      };

      const attachTimer = window.setTimeout(() => {
        if (!isOpen()) return;
        document.addEventListener("pointerdown", onPointerDown, true);
        window.addEventListener("keydown", onKeyDown, true);
      }, 0);

      onCleanup(() => {
        window.clearTimeout(attachTimer);
        document.removeEventListener("pointerdown", onPointerDown, true);
        window.removeEventListener("keydown", onKeyDown, true);
      });
    }
  });

  function ref(node: HTMLElement) {
    setEl(node);
    onCleanup(() => {
      if (SUPPORTS_POPOVER) {
        try {
          if (node.matches(":popover-open")) node.hidePopover();
        } catch {
          // ignore
        }
      }
      setEl(undefined);
    });
  }

  function onToggle(event: Event) {
    const e = event as Event & { newState?: string };
    if (e.newState === "closed" && isOpen()) {
      onDismiss();
    }
  }

  return { ref, onToggle };
}
