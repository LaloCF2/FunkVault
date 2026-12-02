// Estado compartido de la app (Svelte 5).
import { api, load, save, log, errorText, engineStyle } from "./api.js";

export const SETTINGS_DEFAULTS = {
  // Instalación
  deleteAfterInstall: false,
  openAfterInstall: false,
  confirmDelete: true,
  checkAfterInstall: true,
  blockIncompatible: false,
  // Explorar
  showPorts: true,
  showGameBanana: true,
  // Apariencia
  accent: "morado",
  animations: true,
  background: true,
  // App
  checkUpdates: true,
  haptics: true,
  useTrash: true,
  trashDays: 7,
  modUpdates: true,
  newModsAlert: true,
  // Modo creador (para porters)
  creatorMode: false,
  exportSheet: false,
  creatorName: "",
};

export const app = $state({
  root: "",
  engines: [],
  scanning: false,
  extraPaths: load("extraPaths", []),
  // Datos por motor: { [path]: { pkg, auto, fnf } }
  meta: load("engineMeta", {}),
  apps: [],
  appsLoaded: false,
  appsLoading: false,
  toast: null,
  // Ajustes (los que falten toman su valor por defecto)
  settings: { ...SETTINGS_DEFAULTS, ...load("settings", {}) },
  rar: false,
});

export function saveSettings() {
  save("settings", app.settings);
  applyLook();
}

/** Cambia un ajuste y lo guarda. */
export function setSetting(key, value) {
  app.settings[key] = value;
  saveSettings();
}

/** Colores de acento (principal, secundario, brillo). */
export const ACCENTS = {
  morado: ["#b388ff", "#ff5fb0", "#2ee6ff"],
  rosa: ["#ff5fb0", "#c24b99", "#ffb3d9"],
  cian: ["#2ee6ff", "#00e5ff", "#b388ff"],
  verde: ["#4ade80", "#12fa05", "#2ee6ff"],
  rojo: ["#ff6b7a", "#f9393f", "#ffb86b"],
  naranja: ["#ff9f43", "#facc15", "#ff5fb0"],
};

/** Aplica color, animaciones y fondo según los ajustes. */
export function applyLook() {
  if (typeof document === "undefined") return;
  const root = document.documentElement;
  const [a, b, c] = ACCENTS[app.settings.accent] || ACCENTS.morado;
  root.style.setProperty("--accent", a);
  root.style.setProperty("--accent-2", b);
  root.style.setProperty("--accent-3", c);
  root.classList.toggle("reduce-motion", !app.settings.animations);
  root.classList.toggle("no-bg", !app.settings.background);
}

/** Duración de una transición (0 si el usuario apagó las animaciones). */
export function motion(ms) {
  return app.settings.animations ? ms : 0;
}

/** Carpetas de FunkVault en el almacenamiento. */
export function dirs() {
  const base = `${app.root}/FunkVault`;
  return {
    base,
    downloads: `${base}/Descargas`,
    exports: `${base}/Exportados`,
    backups: `${base}/Respaldos`,
    profiles: `${base}/perfiles.json`,
    trash: `${base}/Papelera`,
    toEdit: `${base}/Para editar`,
  };
}

let toastTimer;
let toastLeft = 0;
let toastStarted = 0;
let toastFinish = null;

/**
 * Snackbar (aviso flotante abajo). `action` opcional: { label, run }.
 * Si la acción es "Deshacer", dura más y muestra una barrita de tiempo.
 * `onExpire` se llama cuando el aviso se va sin que toquen la acción (para confirmar un borrado).
 */
export function toast(text, type = "ok", action = null, onExpire = null) {
  // Si había uno con "Deshacer" pendiente, se confirma antes de mostrar el nuevo.
  settleToast();
  const ms = action ? (action.undo ? 6000 : 5000) : type === "error" ? 4200 : 2800;
  app.toast = { text, type, id: Date.now() + Math.random(), action, ms };
  toastFinish = onExpire;
  toastLeft = ms;
  toastStarted = Date.now();
  toastTimer = setTimeout(() => closeToast(false), ms);
}

/** Aviso con botón "Deshacer". `undo` regresa el cambio; `commit` (opcional) lo hace definitivo. */
export function undoToast(text, undo, commit = null) {
  toast(text, "ok", { label: "Deshacer", undo: true, run: undo }, commit);
}

function settleToast() {
  clearTimeout(toastTimer);
  const fin = toastFinish;
  toastFinish = null;
  if (fin) {
    try {
      fin();
    } catch {
      /* nada */
    }
  }
}

/** Cierra el aviso. `acted` = el usuario tocó la acción. */
export function closeToast(acted = false) {
  clearTimeout(toastTimer);
  const fin = toastFinish;
  toastFinish = null;
  app.toast = null;
  if (!acted && fin) {
    try {
      fin();
    } catch {
      /* nada */
    }
  }
}

/** Mientras el dedo está encima, el aviso no se va. */
export function holdToast(hold) {
  if (!app.toast) return;
  if (hold) {
    clearTimeout(toastTimer);
    toastLeft = Math.max(800, toastLeft - (Date.now() - toastStarted));
  } else {
    toastStarted = Date.now();
    clearTimeout(toastTimer);
    toastTimer = setTimeout(() => closeToast(false), toastLeft);
  }
}

export async function scan(silent = true) {
  if (!app.root) return;
  app.scanning = true;
  try {
    app.engines = await api.scanEngines(app.root, app.extraPaths);
    autoLink();
    if (!silent) {
      toast(app.engines.length ? `${app.engines.length} motor(es) encontrados` : "No se encontraron motores");
    }
  } catch (e) {
    toast(errorText(e), "error");
  }
  app.scanning = false;
}

export function setExtraPaths(list) {
  app.extraPaths = list;
  save("extraPaths", list);
}

// ---------- Apps instaladas y vínculo con cada motor ----------

export async function loadApps(force = false) {
  if (app.appsLoading || (app.appsLoaded && !force)) return;
  app.appsLoading = true;
  try {
    const res = await api.listApps();
    app.apps = (res?.apps || []).sort((a, b) => a.label.localeCompare(b.label));
    app.appsLoaded = true;
    autoLink();
  } catch (e) {
    log("error", "No se pudo leer la lista de apps: " + errorText(e));
  }
  app.appsLoading = false;
}

const norm = (s) => (s || "").toLowerCase().replace(/[^a-z0-9]/g, "");

const KIND_WORDS = {
  psych: ["psych"],
  pslice: ["pslice", "slice"],
  nova: ["novaflare", "nova"],
  codename: ["codename"],
  js: ["jsengine"],
  other: [],
};

/** Puntúa qué tan probable es que una app sea la dueña de la carpeta del motor. */
function score(engine, a) {
  const folder = norm(engine.id);
  const pkg = norm(a.package);
  const label = norm(a.label);
  let s = 0;
  if (label === folder) s = Math.max(s, 100);
  if (pkg.endsWith(folder)) s = Math.max(s, 90);
  if (pkg.includes(folder)) s = Math.max(s, 80);
  if (label.length >= 4 && (label.includes(folder) || folder.includes(label))) s = Math.max(s, 60);
  for (const w of KIND_WORDS[engine.kind] || []) {
    if (pkg.includes(w) || label.includes(w)) s = Math.max(s, 35);
  }
  if (s > 0 && /funkin|fnf|engine/.test(pkg + label)) s += 5;
  return s;
}

/** Vincula sola cada carpeta con la app más probable (si el usuario no eligió otra). */
export function autoLink() {
  if (!app.appsLoaded) return;
  let changed = false;
  for (const engine of app.engines) {
    const m = app.meta[engine.path] || {};
    if (m.pkg && !m.auto) continue; // elegido a mano
    if (m.none) continue; // el usuario dijo "ninguna"
    let best = null;
    let bestScore = 0;
    for (const a of app.apps) {
      const s = score(engine, a);
      if (s > bestScore) {
        best = a;
        bestScore = s;
      }
    }
    const pkg = bestScore >= 35 ? best.package : null;
    if (pkg !== (m.pkg || null)) {
      app.meta[engine.path] = { ...m, pkg, auto: true };
      changed = true;
    }
  }
  if (changed) save("engineMeta", app.meta);
}

export function suggestedApps(engine) {
  return [...app.apps]
    .map((a) => ({ a, s: score(engine, a) + (/funkin|fnf|engine|psych|slice|codename|nova/i.test(a.package + a.label) ? 10 : 0) }))
    .sort((x, y) => y.s - x.s || x.a.label.localeCompare(y.a.label))
    .map((x) => x.a);
}

export function setEngineApp(engine, pkg) {
  const m = app.meta[engine.path] || {};
  app.meta[engine.path] = pkg ? { ...m, pkg, auto: false, none: false } : { ...m, pkg: null, auto: false, none: true };
  save("engineMeta", app.meta);
}

export function setEngineFnf(engine, fnf) {
  const m = app.meta[engine.path] || {};
  app.meta[engine.path] = { ...m, fnf };
  save("engineMeta", app.meta);
}

/** Información para mostrar de un motor: app vinculada, ícono y versiones. */
export function engineInfo(engine) {
  const m = app.meta[engine.path] || {};
  const linked = m.pkg ? app.apps.find((a) => a.package === m.pkg) : null;
  const style = engineStyle[engine.kind] || engineStyle.other;
  return {
    style,
    app: linked || null,
    icon: linked?.icon || null,
    fullName: linked?.label || engine.name,
    baseVersion: linked?.version || "",
    fnfVersion: m.fnf || style.fnf || "",
    fnfCustom: Boolean(m.fnf),
    auto: Boolean(m.auto),
  };
}
