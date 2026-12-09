// Estado compartido de la app (Svelte 5).
import { api, load, save, log, errorText, engineStyle, isTauri } from "./api.js";
import * as saf from "./saf.js";
import { rgba, shiftHue, normLook } from "./look.js";

export const SETTINGS_DEFAULTS = {
  // Instalación
  deleteAfterInstall: false,
  openAfterInstall: false,
  confirmDelete: true,
  checkAfterInstall: true,
  // Al terminar una descarga de mod, preguntar en qué base instalarlo
  askInstall: true,
  // Dónde vive la carpeta de FunkVault (ver STORAGE_LOCS)
  storageLoc: "visible",
  blockIncompatible: false,
  // Explorar
  showPorts: true,
  showGameBanana: true,
  showSwaggy: true,
  downloadSlots: 2,
  swaggyNoWarn: false,
  // Avisar antes de bajar con datos móviles
  dataWarn: true,
  // Apariencia
  accent: "morado",
  accentCustom: "#b388ff",
  theme: "oscuro",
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

/** Temas: fondo, paneles, hojas y tarjetas. */
export const THEMES = {
  oscuro: { label: "Oscuro", hint: "El de siempre", top: "#1d1233", spot: 1, bg: "#07060d", panel: "#08070e", surface: "#17131f", surface2: "#110e19", cardSolid: "#13101d", cardBase: "#120f1c" },
  oled: { label: "OLED", hint: "Negro puro, ahorra batería", top: "#000000", spot: 0, bg: "#000000", panel: "#000000", surface: "#0e0c13", surface2: "#060509", cardSolid: "#0b0a10", cardBase: "#09080d" },
  medianoche: { label: "Medianoche", hint: "Azul oscuro", top: "#0d1f3d", spot: 0.7, bg: "#050a14", panel: "#060b16", surface: "#121b2d", surface2: "#0b1322", cardSolid: "#0f1828", cardBase: "#0d1524" },
  vino: { label: "Vino", hint: "Rojo oscuro", top: "#33101c", spot: 0.7, bg: "#0c0508", panel: "#0d0609", surface: "#211218", surface2: "#170b10", cardSolid: "#1b0e13", cardBase: "#190c11" },
  bosque: { label: "Bosque", hint: "Verde oscuro", top: "#0f2e20", spot: 0.6, bg: "#040b08", panel: "#050c09", surface: "#111f19", surface2: "#0a1511", cardSolid: "#0d1a15", cardBase: "#0c1813" },
};

/** Aplica tema, color, animaciones y fondo según los ajustes. */
export function applyLook() {
  if (typeof document === "undefined") return;
  const root = document.documentElement;
  const t = THEMES[app.settings.theme] || THEMES.oscuro;
  root.style.setProperty("--bg", t.bg);
  root.style.setProperty("--bg-top", t.top);
  root.style.setProperty("--spot-o", String(t.spot));
  root.style.setProperty("--panel", t.panel);
  root.style.setProperty("--surface", t.surface);
  root.style.setProperty("--surface-2", t.surface2);
  root.style.setProperty("--card-solid", t.cardSolid);
  root.style.setProperty("--card-base", t.cardBase);
  document.querySelector('meta[name="theme-color"]')?.setAttribute("content", t.bg);
  const custom = app.settings.accent === "propio" && /^#[0-9a-f]{6}$/i.test(app.settings.accentCustom || "");
  const [a, b, c] = custom
    ? [app.settings.accentCustom, shiftHue(app.settings.accentCustom, 40), shiftHue(app.settings.accentCustom, -110)]
    : ACCENTS[app.settings.accent] || ACCENTS.morado;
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
// Dónde vive la carpeta de FunkVault (Ajustes → Carpeta de FunkVault).
export const STORAGE_LOCS = [
  { id: "visible", label: "Normal (se ve)", rel: "FunkVault", hint: "La de siempre: la ves en cualquier gestor de archivos." },
  { id: "hidden", label: "Oculta", rel: ".FunkVault", hint: "Igual, pero con punto: la galería y los gestores no la muestran." },
  { id: "data", label: "Android/data", rel: "Android/data/com.lalocf.funkvault/files/FunkVault", hint: "Privada de la app. OJO: se borra si desinstalas FunkVault.", app: true },
  { id: "obb", label: "Android/obb", rel: "Android/obb/com.lalocf.funkvault/FunkVault", hint: "Junto a los datos de juegos. OJO: se borra si desinstalas FunkVault.", app: true },
  { id: "media", label: "Android/media", rel: "Android/media/com.lalocf.funkvault/FunkVault", hint: "Carpeta de medios de la app. OJO: se borra si desinstalas FunkVault.", app: true },
];

export function storageBase(id = app.settings.storageLoc) {
  const loc = STORAGE_LOCS.find((l) => l.id === id) || STORAGE_LOCS[0];
  return `${app.root}/${loc.rel}`;
}

export function dirs() {
  const base = storageBase();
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
    const list = await api.scanEngines(app.root, app.extraPaths);
    // FNF oficial: si Android ni siquiera deja ver su carpeta pero el juego está instalado
    // (comparte su "Data Folder"), igual se agrega para poder darle acceso.
    if (isTauri && !list.some((e) => e.pkg === "me.funkin.fnf")) {
      const st = await saf.status("me.funkin.fnf").catch(() => null);
      if (st?.provider || st?.granted) {
        const path = `${app.root}/Android/data/me.funkin.fnf/files`;
        list.push({
          id: "me.funkin.fnf",
          name: "Friday Night Funkin' (V-Slice)",
          kind: "vslice",
          path,
          known: true,
          folders: [{ name: "mods", path: `${path}/mods`, exists: true, enabled: 0, disabled: 0 }],
          locked: true,
          pkg: "me.funkin.fnf",
        });
      }
    }
    saf.registerEngines(list, dirs().base);
    for (const e of list) if (e.locked) saf.setOffChoice(e.path, app.meta[e.path]?.offDir || "");
    // Motores con candado (FNF oficial en Android/data): ¿ya dieron acceso? Entonces contamos sus mods.
    await Promise.all(
      list
        .filter((e) => e.locked)
        .map(async (e) => {
          const st = await saf.status(e.pkg).catch(() => null);
          e.granted = Boolean(st?.granted);
          e.sdk = st?.sdk || 0;
          if (e.granted) {
            const c = await saf.counts(e.path).catch(() => null);
            if (c) Object.assign(e.folders[0], { enabled: c.enabled, disabled: c.disabled, exists: c.exists });
          }
        })
    );
    app.engines = list;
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

// ---------- Bases instaladas que todavía no tienen carpeta ----------
// Un juego crea su carpeta (.PsychEngine, Android/data/…) la primera vez que se abre; mientras,
// FunkVault no puede verlo. Estas son las apps de FNF instaladas que no están ligadas a ninguna base.
const FNF_APP = /funkin|\bfnf|psych|p-?slice|codename|novaflare|nova ?flare|jsengine|js engine|friday ?night/i;

export function pendingBases() {
  if (!app.appsLoaded) return [];
  const linked = new Set(app.engines.map((e) => engineInfo(e).app?.package || e.pkg).filter(Boolean));
  const hidden = new Set(app.settings.hiddenPending || []);
  return app.apps.filter((a) => a.package !== "com.lalocf.funkvault" && !linked.has(a.package) && !hidden.has(a.package) && FNF_APP.test(`${a.label} ${a.package}`));
}

export function hidePending(pkg) {
  setSetting("hiddenPending", [...new Set([...(app.settings.hiddenPending || []), pkg])]);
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

/** Color y fondo de la tarjeta del motor (null = como viene). */
export function setEngineLook(engine, look) {
  const m = app.meta[engine.path] || {};
  app.meta[engine.path] = { ...m, look };
  save("engineMeta", app.meta);
}

/** A qué carpeta van los mods apagados del FNF oficial ("" = detectar sola). */
export function setEngineOffDir(engine, name) {
  const m = app.meta[engine.path] || {};
  app.meta[engine.path] = { ...m, offDir: name };
  save("engineMeta", app.meta);
  saf.setOffChoice(engine.path, name);
}

/** Versión de la base escrita a mano (si la app no la dice bien). */
export function setEngineBase(engine, base) {
  const m = app.meta[engine.path] || {};
  app.meta[engine.path] = { ...m, base };
  save("engineMeta", app.meta);
}

export function setEngineFnf(engine, fnf) {
  const m = app.meta[engine.path] || {};
  app.meta[engine.path] = { ...m, fnf };
  save("engineMeta", app.meta);
}

const PSYCH_FAMILY = ["psych", "pslice", "nova", "js"];
const cleanVer = (v) => String(v || "").trim().replace(/^v/i, "");

/** Versión que viene en el nombre de la carpeta (.PsychEnginev1.0.4 → 1.0.4). */
function versionInName(engine) {
  const m = `${engine.id} ${engine.name}`.match(/v?(\d+\.\d+(?:\.\d+)?[a-z]?)/i);
  return m ? m[1] : "";
}

/**
 * Versiones de un motor.
 * Ojo: muchos ports de Psych traen en la app la versión de FNF (0.2.8) y no la de Psych,
 * así que si la app dice 0.2.x, eso es la versión de FNF y la de la base se busca en otro lado.
 */
function engineVersions(engine, linked, m, style) {
  const appVer = cleanVer(linked?.version);
  let base = "";
  let fnf = "";
  if (engine.kind === "vslice") {
    // En el FNF oficial la versión de la app ES la de FNF.
    base = appVer;
    fnf = appVer || style.fnf;
  } else if (PSYCH_FAMILY.includes(engine.kind) || engine.kind === "codename") {
    const looksFnf = /^0\.2(\.|$)/.test(appVer);
    base = looksFnf ? "" : appVer;
    fnf = looksFnf ? appVer : style.fnf;
    if (!base) base = versionInName(engine);
  } else {
    base = appVer;
    fnf = style.fnf;
  }
  return {
    base: cleanVer(m.base) || base,
    fnf: cleanVer(m.fnf) || fnf || "",
    baseUnknown: !cleanVer(m.base) && !base,
  };
}

/** Información para mostrar de un motor: app vinculada, ícono y versiones. */
export function engineInfo(engine) {
  const m = app.meta[engine.path] || {};
  const linked = m.pkg ? app.apps.find((a) => a.package === m.pkg) : null;
  const baseStyle = engineStyle[engine.kind] || engineStyle.other;
  const v = engineVersions(engine, linked, m, baseStyle);
  const look = m.look || null;
  const main = look ? normLook(look).colors[0] : "";
  const style = main ? { ...baseStyle, color: main, glow: rgba(main, 0.38) } : baseStyle;
  return {
    style,
    baseColor: baseStyle.color,
    look,
    app: linked || null,
    icon: linked?.icon || null,
    fullName: linked?.label || engine.name,
    baseVersion: v.base,
    baseUnknown: v.baseUnknown,
    baseCustom: Boolean(m.base),
    fnfVersion: v.fnf,
    fnfCustom: Boolean(m.fnf),
    auto: Boolean(m.auto),
  };
}
