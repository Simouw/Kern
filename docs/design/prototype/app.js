const body = document.body;
const palette = document.querySelector("[data-palette]");
const paletteInput = document.querySelector("#palette-input");
const toast = document.querySelector("[data-toast]");
const toastText = document.querySelector("[data-toast-text]");
let toastTimer;

const titles = {
  inbox: ["Inbox", "3 need you"],
  sessions: ["Sessions", "24 active"],
  session: ["Session", "Needs approval"],
  review: ["Review", "4 files"],
  preview: ["Preview", "Live"],
  projects: ["Projects", "3 workspaces"],
  settings: ["Settings", "Local"],
};

function setView(view) {
  if (!titles[view]) return;
  body.dataset.view = view;

  const activeView = document.querySelector(`.view-${view}`);
  document.querySelectorAll(".view").forEach((el) => {
    el.hidden = el !== activeView;
  });
  const topbar = document.querySelector(`.topbar-${view}`) ||
    (["inbox", "sessions", "projects", "settings"].includes(view) ? document.querySelector(".topbar-inbox") : null);
  document.querySelectorAll(".topbar").forEach((el) => {
    el.hidden = el !== topbar;
  });
  const contextKey = { inbox: "inbox", sessions: "session", session: "session", review: "review", preview: "preview", projects: "projects", settings: "settings" }[view];
  document.querySelectorAll(".context-body").forEach((el) => {
    el.hidden = el.dataset.context !== contextKey;
  });

  const [title, count] = titles[view];
  const contextTitle = document.querySelector("#context-title");
  const contextCount = document.querySelector("#context-count");
  if (contextTitle) contextTitle.textContent = title;
  if (contextCount) contextCount.textContent = count;

  const railView = ["session", "review", "preview"].includes(view) ? "sessions" : view;
  document.querySelectorAll(".rail-item").forEach((item) => {
    item.classList.toggle("is-active", item.dataset.go === railView);
  });
  document.querySelectorAll(".mobile-nav button").forEach((item) => {
    item.classList.toggle("is-active", item.dataset.go === railView);
  });
  document.querySelectorAll(".tab").forEach((tab) => {
    const tabView = tab.dataset.go;
    const active = (view === "session" && tabView === "session") ||
      (view === "review" && tabView === "review") ||
      (view === "preview" && tabView === "preview");
    tab.classList.toggle("is-active", active);
    tab.setAttribute("aria-selected", active ? "true" : "false");
  });
  document.querySelector(".stage-scroll")?.scrollTo(0, 0);
  closePalette();
}

function showToast(message) {
  if (!toast || !toastText) return;
  toastText.textContent = message;
  toast.hidden = false;
  clearTimeout(toastTimer);
  toastTimer = setTimeout(() => { toast.hidden = true; }, 4200);
}

function openPalette() {
  if (!palette) return;
  palette.hidden = false;
  requestAnimationFrame(() => paletteInput?.focus());
}

function closePalette() {
  if (!palette) return;
  palette.hidden = true;
}

function setDetail(level) {
  body.dataset.detail = level;
  document.querySelectorAll("[data-detail]").forEach((button) => {
    button.classList.toggle("is-active", button.dataset.detail === level);
  });
  document.querySelectorAll("[data-group]").forEach((group) => {
    const trigger = group.querySelector("[data-toggle-group]");
    const children = group.querySelector(".activity-children");
    if (!trigger || !children) return;
    const open = level === "full";
    trigger.setAttribute("aria-expanded", open ? "true" : "false");
    children.hidden = !open;
  });
}

function approve(scope) {
  const card = document.querySelector(".approval");
  if (!card) return;
  const label = scope === "session" ? "Allowed for this session" : "Allowed once";
  card.outerHTML = `<div class="decision-row"><span class="status-dot ok"></span><span>${label} · shell · <code>npm test -- --runInBand</code></span><span class="dim">just now</span></div>`;
  const pill = document.querySelector(".topbar-session .status-pill");
  if (pill) {
    pill.className = "status-pill ok";
    pill.innerHTML = `<span class="status-dot ok"></span>Working <span class="pill-age">0m</span>`;
  }
  document.querySelectorAll(".signal .status-pill").forEach((item) => {
    item.className = "status-pill ok";
    item.innerHTML = `<span class="status-dot ok"></span>Working`;
  });
  showToast(scope === "session" ? "Allowed for this session. Running the test suite." : "Approved. Running the test suite.");
}

function deny(note) {
  const card = document.querySelector(".approval");
  if (!card) return;
  card.outerHTML = `<div class="decision-row"><span class="status-dot warn"></span><span>Denied · shell · <code>npm test -- --runInBand</code>${note ? " · note queued" : ""}</span><span class="dim">just now</span></div>`;
  showToast(note ? "Denied. Tell the agent what to do instead." : "Denied. The agent will continue without running the command.");
  if (note) {
    const input = document.querySelector(".composer-input");
    input?.focus();
    if (input) input.placeholder = "Tell the agent what to do instead…";
  }
}

document.addEventListener("click", (event) => {
  const target = event.target.closest("button, a, [data-go]");
  if (!target) return;

  if (target.matches("[data-go]")) {
    event.preventDefault();
    setView(target.dataset.go);
    return;
  }
  if (target.matches("[data-open-palette]")) {
    event.preventDefault();
    openPalette();
    return;
  }
  if (target.matches("[data-toggle-group]")) {
    const expanded = target.getAttribute("aria-expanded") === "true";
    target.setAttribute("aria-expanded", expanded ? "false" : "true");
    const children = target.parentElement?.querySelector(".activity-children");
    if (children) children.hidden = expanded;
    return;
  }
  if (target.matches("[data-toggle-signal]")) {
    body.classList.toggle("signal-hidden");
    return;
  }
  if (target.matches("[data-detail]")) {
    setDetail(target.dataset.detail);
    return;
  }
  if (target.matches("[data-approve]")) {
    approve("once");
    return;
  }
  if (target.matches("[data-approve-scope]")) {
    approve("session");
    return;
  }
  if (target.matches("[data-deny]")) {
    deny(false);
    return;
  }
  if (target.matches("[data-deny-note]")) {
    deny(true);
    return;
  }
  if (target.matches("[data-toast-dismiss]")) {
    toast.hidden = true;
    return;
  }
});

document.addEventListener("keydown", (event) => {
  const mod = event.metaKey || event.ctrlKey;
  if (mod && event.key.toLowerCase() === "k") {
    event.preventDefault();
    palette?.hidden ? openPalette() : closePalette();
    return;
  }
  if (event.key === "Escape") {
    if (palette && !palette.hidden) {
      event.preventDefault();
      closePalette();
    }
  }
  if (palette && !palette.hidden) {
    const rows = [...palette.querySelectorAll(".palette-row")];
    const active = rows.findIndex((row) => row.classList.contains("is-active"));
    if (event.key === "ArrowDown" || event.key === "ArrowUp") {
      event.preventDefault();
      rows.forEach((row) => row.classList.remove("is-active"));
      const next = (active + (event.key === "ArrowDown" ? 1 : -1) + rows.length) % rows.length;
      rows[next]?.classList.add("is-active");
      rows[next]?.scrollIntoView({ block: "nearest" });
    }
    if (event.key === "Enter") {
      event.preventDefault();
      rows[active]?.click();
    }
  }
});

palette?.addEventListener("click", (event) => {
  if (event.target === palette) closePalette();
  const row = event.target.closest(".palette-row");
  if (!row) return;
  if (row.dataset.go) setView(row.dataset.go);
  closePalette();
});

// Pause the toast timer while the pointer is over it.
toast?.addEventListener("pointerenter", () => clearTimeout(toastTimer));
toast?.addEventListener("pointerleave", () => {
  if (!toast.hidden) toastTimer = setTimeout(() => { toast.hidden = true; }, 2400);
});

setView("inbox");
