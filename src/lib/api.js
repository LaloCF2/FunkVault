// Puente entre la interfaz y el código Rust/Kotlin.
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";

export const isTauri = typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;

// ---------- Datos de ejemplo para ver el diseño en un navegador (npm run dev) ----------
const demo = {
  status: { granted: true, root: "/storage/emulated/0" },
  engines: [
    {
      id: ".PsychEngine", name: "Psych Engine", kind: "psych", known: true,
      path: "/storage/emulated/0/.PsychEngine",
      folders: [{ name: "mods", path: "", exists: true, enabled: 4, disabled: 1 }],
    },
    {
      id: ".CodenameEngine", name: "Codename Engine", kind: "codename", known: true,
      path: "/storage/emulated/0/.CodenameEngine",
      folders: [
        { name: "mods", path: "", exists: true, enabled: 2, disabled: 0 },
        { name: "addons", path: "", exists: true, enabled: 1, disabled: 0 },
      ],
    },
  ],
  mods: {
    mods: [
      { id: "VS Hex", title: "VS Hex V3", description: "Port optimizado", enabled: true, in_disabled: false, icon: null, meta: { engine: "psych", version: "1.0.4" } },
      { id: "Mid Fight Masses", title: "Mid-Fight Masses", description: "", enabled: true, in_disabled: false, icon: null, meta: null },
      { id: "Old Mod", title: "Old Mod", description: "Desactivado", enabled: false, in_disabled: false, icon: null, meta: null },
    ],
    hidden: ["fonts", "images", "scripts"],
    uses_list: true,
  },
};

async function demoCall(cmd) {
  await new Promise((r) => setTimeout(r, 250));
  if (cmd === "storage_status") return demo.status;
  if (cmd === "scan_engines") return demo.engines;
  if (cmd === "list_mods") return demo.mods;
  if (cmd === "list_apps") return { apps: [] };
  if (cmd === "take_pending_import") return { kind: "none" };
  if (cmd === "get_logs") return [{ ts: Date.now(), level: "info", msg: "Modo de prueba en navegador" }];
  if (cmd === "list_downloads") return [
    { name: "VS Hex V3.zip", path: "/demo/VS Hex V3.zip", size: 182000000, modified: Date.now() - 3600e3, kind: "zip" },
    { name: "Psych Engine 1.0.4.apk", path: "/demo/psych.apk", size: 96000000, modified: Date.now() - 86400e3, kind: "apk" },
  ];
  if (cmd === "native_call") return { jobs: [] };
  if (cmd === "mods_usage") return demo.mods.mods.map((m, i) => ({ ...m, size: (i + 1) * 48e6, files: 300 * (i + 1) }));
  if (cmd === "fv_read_text") return "";
  if (cmd === "audit_mod") return { size: 182e6, files: 1240, images: 400, images_size: 120e6, audio: 30, audio_size: 50e6, videos: 1, videos_size: 12e6, shaders: 3, scripts: 12, songs: 6, weeks: 2, issues: [{ level: "warn", path: "images/bg/stage.png", text: "5000×3000: más de 4096 px, puede fallar en gama baja", size: 9e6 }] };
  if (cmd === "app_version") return "0.6.0";
  if (cmd === "vslice_access") return { readable: false, hasMods: false, path: "" };
  if (cmd === "list_trash") return [{ id: "1-demo", kind: "mod", title: "VS Demo", original: "/x/mods/VS Demo", deleted_at: Date.now() - 7200e3, size: 52e6, is_dir: true }];
  if (cmd === "trash_mod" || cmd === "trash_file") return { id: "demo", title: "demo" };
  if (cmd === "check_mod") return { files: 120, checked: 80, fixable: 1, fixed: 0, items: [{ level: "fixable", path: "data/hex/hex.json", text: "JSON con comas de más" }, { level: "warn", path: "scripts/glitch.lua", text: "Falta «end» para el «if» de la línea 12" }] };
  return null;
}

// Comandos que no deben llenar el registro si fallan (se reintentan solos).
const QUIET = new Set(["take_pending_import", "log_line", "get_logs"]);

async function call(cmd, args = {}) {
  if (!isTauri) return demoCall(cmd);
  try {
    return await invoke(cmd, args);
  } catch (e) {
    if (!QUIET.has(cmd)) log("error", `${cmd}: ${errorText(e)}`);
    throw e;
  }
}

export function errorText(e) {
  if (typeof e === "string") return e;
  return e?.message || JSON.stringify(e);
}

/** Avisa a la interfaz cuando se registra un error (para el contador del registro). */
export const errorBus = typeof EventTarget !== "undefined" ? new EventTarget() : null;

/** Guarda una línea en el registro (también errores de la interfaz). */
export function log(level, message) {
  if (level === "error") errorBus?.dispatchEvent(new Event("error"));
  if (!isTauri) {
    console[level === "error" ? "error" : "log"](message);
    return;
  }
  invoke("log_line", { level, message: String(message) }).catch(() => {});
}

export const api = {
  status: () => call("storage_status"),
  requestAccess: () => call("request_storage_access"),
  listApps: () => call("list_apps"),
  launchApp: (packageName) => call("launch_app", { packageName }),
  takePendingImport: () => call("take_pending_import"),
  /** Comandos de Android (descargas, notificaciones, APK, compartir). */
  native: (cmd, args = {}) => call("native_call", { cmd, args }),

  scanEngines: (root, extraPaths) => call("scan_engines", { root, extraPaths }),
  listMods: (enginePath, folder) => call("list_mods", { enginePath, folder }),
  toggleMod: (enginePath, folder, modId, enable, inDisabled) =>
    call("toggle_mod", { enginePath, folder, modId, enable, inDisabled }),
  deleteMod: (enginePath, folder, modId, inDisabled) =>
    call("delete_mod", { enginePath, folder, modId, inDisabled }),
  renameMod: (enginePath, folder, modId, newName, inDisabled) =>
    call("rename_mod", { enginePath, folder, modId, newName, inDisabled }),
  movePriority: (enginePath, modId, delta) => call("move_mod_priority", { enginePath, modId, delta }),
  setModsOrder: (enginePath, order) => call("set_mods_order", { enginePath, order }),
  transferMod: (args) => call("transfer_mod", args),
  setModMeta: (enginePath, folder, modId, inDisabled, meta) =>
    call("set_mod_meta", { enginePath, folder, modId, inDisabled, meta }),
  detectMod: (enginePath, folder, modId, inDisabled) =>
    call("detect_mod", { enginePath, folder, modId, inDisabled }),

  httpText: (url) => call("http_text", { url }),
  analyze: (path) => call("analyze_archive", { path }),
  install: (args) => call("install_mod", args),
  extractAll: (id, archivePath, destDir) => call("extract_all", { id, archivePath, destDir }),
  extractEntry: (archivePath, entry, destDir) => call("extract_entry", { archivePath, entry, destDir }),
  deleteTemp: (path) => call("delete_temp", { path }).catch(() => {}),

  listDownloads: (dir) => call("list_downloads", { dir }),
  deleteDownload: (path) => call("delete_download", { path }),
  renameDownload: (path, newName) => call("rename_download", { path, newName }),
  exportMod: (modPath, outDir) => call("export_mod", { modPath, outDir }),

  // Herramientas
  readText: (path) => call("fv_read_text", { path }),
  writeText: (path, text) => call("fv_write_text", { path, text }),
  modsUsage: (enginePath, folder) => call("mods_usage", { enginePath, folder }),
  applyProfile: (enginePath, folder, enabled) => call("apply_profile", { enginePath, folder, enabled }),
  backupEngine: (id, enginePath, engineName, outDir) => call("backup_engine", { id, enginePath, engineName, outDir }),
  backupInfo: (path) => call("backup_info", { path }),
  restoreBackup: (id, path, enginePath) => call("restore_backup", { id, path, enginePath }),
  auditMod: (modPath) => call("audit_mod", { modPath }),
  rarSupported: () => call("rar_supported").catch(() => false),
  pcScan: (path) => call("pc_scan", { path }),
  pcConvert: (args) => call("pc_convert", args),
  readEntryB64: (path, entry) => call("read_entry_b64", { path, entry }),
  writePackPng: (modPath, b64) => call("write_pack_png", { modPath, b64 }),
  checkMod: (modPath, fix, backupDir) => call("check_mod", { modPath, fix, backupDir }),
  version: () => call("app_version"),
  vsliceAccess: (root) => call("vslice_access", { root }),

  // Papelera
  trashMod: (enginePath, folder, modId, inDisabled, trashDir, title) =>
    call("trash_mod", { enginePath, folder, modId, inDisabled, trashDir, title }),
  trashFile: (path, trashDir) => call("trash_file", { path, trashDir }),
  restoreTrash: (trashDir, id) => call("restore_trash", { trashDir, id }),
  listTrash: (trashDir, keepDays) => call("list_trash", { trashDir, keepDays }),
  purgeTrash: (trashDir, id = "") => call("purge_trash", { trashDir, id }),

  // Modo creador
  readPack: (modPath) => call("read_pack", { modPath }),
  writePack: (modPath, text) => call("write_pack", { modPath, text }),
  compareMods: (a, b) => call("compare_mods", { a, b }),
  pngAvailable: () => call("png_optimizer_available").catch(() => false),
  optimizePngs: (id, modPath, backupDir) => call("optimize_pngs", { id, modPath, backupDir }),
  copyForEdit: (modPath, rel, outDir) => call("copy_for_edit", { modPath, rel, outDir }),

  /** Abre un enlace en el navegador del móvil. */
  openUrl: (url) => {
    if (!isTauri) {
      window.open(url, "_blank");
      return Promise.resolve();
    }
    return call("native_call", { cmd: "openUrl", args: { url } });
  },

  getLogs: () => call("get_logs"),
  clearLogs: () => call("clear_logs"),
};

/** Escucha el progreso de descargas y extracciones. Devuelve la función para dejar de escuchar. */
export async function onProgress(cb) {
  if (!isTauri) return () => {};
  return listen("fv-progress", (e) => cb(e.payload));
}

// ---------- Guardado local ----------
export function load(key, fallback) {
  try {
    const v = localStorage.getItem("funkvault." + key);
    return v ? JSON.parse(v) : fallback;
  } catch {
    return fallback;
  }
}

export function save(key, value) {
  try {
    localStorage.setItem("funkvault." + key, JSON.stringify(value));
  } catch {
    /* sin almacenamiento */
  }
}

// ---------- Utilidades ----------
export function formatBytes(n) {
  if (!n) return "0 B";
  const u = ["B", "KB", "MB", "GB"];
  let i = 0;
  let v = n;
  while (v >= 1024 && i < u.length - 1) {
    v /= 1024;
    i++;
  }
  return `${v.toFixed(v < 10 && i > 0 ? 1 : 0)} ${u[i]}`;
}

export function formatCount(n) {
  if (!n) return "0";
  if (n >= 1e6) return (n / 1e6).toFixed(1) + "M";
  if (n >= 1e3) return (n / 1e3).toFixed(1) + "K";
  return String(n);
}

// Colores e iniciales por tipo de motor.
export const engineStyle = {
  psych: { color: "#c084fc", glow: "rgba(192,132,252,.38)", label: "PE", fnf: "0.2.8", name: "Psych Engine" },
  pslice: { color: "#ff5fb0", glow: "rgba(255,95,176,.38)", label: "PS", fnf: "0.5+", name: "P-Slice" },
  nova: { color: "#2ee6ff", glow: "rgba(46,230,255,.38)", label: "NF", fnf: "0.2.8", name: "NovaFlare" },
  codename: { color: "#ff9f43", glow: "rgba(255,159,67,.38)", label: "CN", fnf: "0.2.8", name: "Codename" },
  js: { color: "#facc15", glow: "rgba(250,204,21,.35)", label: "JS", fnf: "0.2.8", name: "JS Engine" },
  vslice: { color: "#12fa05", glow: "rgba(18,250,5,.3)", label: "VS", fnf: "0.6+", name: "V-Slice" },
  other: { color: "#94a3b8", glow: "rgba(148,163,184,.3)", label: "??", fnf: "", name: "Otro" },
};

export const modKindLabel = {
  psych: "Psych Engine 0.6/0.7",
  psych1: "Psych Engine 1.0+",
  codename: "Codename Engine",
  vslice: "V-Slice (Polymod)",
  unknown: "Tipo desconocido",
};

export function timeAgo(ms) {
  const s = Math.max(0, (Date.now() - ms) / 1000);
  if (s < 60) return "hace un momento";
  if (s < 3600) return `hace ${Math.floor(s / 60)} min`;
  if (s < 86400) return `hace ${Math.floor(s / 3600)} h`;
  return `hace ${Math.floor(s / 86400)} d`;
}
