// Puente entre la interfaz y el código Rust/Kotlin.
import { invoke, convertFileSrc } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import * as saf from "./saf.js";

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
      id: "me.funkin.fnf", name: "Friday Night Funkin' (V-Slice)", kind: "vslice", known: true,
      path: "/storage/emulated/0/Android/data/me.funkin.fnf/files",
      folders: [{ name: "mods", path: "", exists: true, enabled: 1, disabled: 0 }],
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

async function demoCall(cmd, args = {}) {
  await new Promise((r) => setTimeout(r, 250));
  if (cmd === "storage_status") return demo.status;
  if (cmd === "scan_engines") return demo.engines;
  if (cmd === "list_mods") return /Codename/.test(args.enginePath || "") ? { ...demo.mods, mods: demo.mods.mods.map((m) => ({ ...m, title: "CN " + m.title })) } : demo.mods;
  if (cmd === "list_apps")
    return { apps: [{ package: "com.shadowmario.psychengine", label: "Psych Engine", icon: null }, { package: "com.leather128.pslice", label: "P-Slice Engine", icon: null }] };
  if (cmd === "fb_count") return (args.paths || []).length;
  if (cmd === "http_text" && /firebaseio\.com\/downloads/.test(args.url || "")) {
    // Estadísticas de ejemplo (ids de mods de prueba).
    const r = (n) => Math.floor(Math.random() * n);
    const ids = ["mod97_7", "mod12", "apk-3", "mod45", "mod8", "mod31"];
    const big = /downloads\.json/.test(args.url) ? 4000 : /week/.test(args.url) ? 300 : 40;
    return { status: 200, url: args.url, body: JSON.stringify(Object.fromEntries(ids.map((id) => [id, r(big) + 1]))) };
  }
  if (cmd === "take_pending_import") return { kind: "none" };
  if (cmd === "get_logs") return [{ ts: Date.now(), level: "info", msg: "Modo de prueba en navegador" }];
  if (cmd === "list_downloads") return [
    { name: "VS Hex V3.zip", path: "/demo/VS Hex V3.zip", size: 182000000, modified: Date.now() - 3600e3, kind: "zip" },
    { name: "Psych Engine 1.0.4.apk", path: "/demo/psych.apk", size: 96000000, modified: Date.now() - 86400e3, kind: "apk" },
  ];
  if (cmd === "native_call" && args.cmd === "apkInfo")
    return { package: "com.shadowmario.psychengine", label: "Psych Engine", version: "1.0.4", icon: null, installed: "1.0.3" };
  if (cmd === "native_call") return { jobs: [] };
  if (cmd === "mods_usage") return demo.mods.mods.map((m, i) => ({ ...m, size: (i + 1) * 48e6, files: 300 * (i + 1) }));
  if (cmd === "fv_read_text") return "";
  if (cmd === "audit_mod") return { size: 182e6, files: 1240, images: 400, images_size: 120e6, audio: 30, audio_size: 50e6, videos: 1, videos_size: 12e6, shaders: 3, scripts: 12, songs: 6, weeks: 2, issues: [{ level: "warn", path: "images/bg/stage.png", text: "5000×3000: pasa de 4096 × 4096, puede ser un poco pesada (hasta 4096 está bien)", size: 9e6 }] };
  if (cmd === "app_version") return "0.7.0";
  if (cmd === "fs_list") {
    const at = args.path || "/demo";
    const deep = /\/(images|data)(\/|$)/.test(at);
    return [
      ...(deep ? [] : [
        { name: "images", path: `${at}/images`, dir: true, size: 0, modified: Date.now(), ext: "", count: 12 },
        { name: "data", path: `${at}/data`, dir: true, size: 0, modified: Date.now(), ext: "", count: 3 },
      ]),
      { name: "BOYFRIEND.png", path: `${at}/BOYFRIEND.png`, dir: false, size: 2400000, modified: Date.now() - 5e6, ext: "png", count: null },
      { name: "BOYFRIEND.xml", path: `${at}/BOYFRIEND.xml`, dir: false, size: 84000, modified: Date.now(), ext: "xml", count: null },
      { name: "bf.json", path: `${at}/bf.json`, dir: false, size: 3000, modified: Date.now() - 9e6, ext: "json", count: null },
      { name: "script.lua", path: `${at}/script.lua`, dir: false, size: 1200, modified: Date.now(), ext: "lua", count: null },
    ];
  }
  if (cmd === "apk_kind") return { game: true, engine: "psych", files: 900 };
  if (cmd === "analyze_archive")
    return { supported: true, full_game: false, warnings: [], apks: [], candidates: [{ name: "VS Hex V3", prefix: "", kind: "psych", title: "VS Hex V3", signals: ["Trae pack.json (formato de Psych Engine)"], files: 120, size: 182000000, meta: null }] };
  if (cmd === "fs_zip_list") return [{ name: "BOYFRIEND.png", size: 1200000 }, { name: "BOYFRIEND.xml", size: 80000 }, { name: "informe_optimizacion.txt", size: 900 }];
  if (cmd === "fs_place") return args.dest;
  if (cmd === "fs_read_b64") {
    if (/\.xml$/i.test(args.path || "")) return btoa('<?xml version="1.0"?><TextureAtlas imagePath="BOYFRIEND.png"><SubTexture name="idle0000" x="0" y="0" width="2" height="2"/></TextureAtlas>');
    return "iVBORw0KGgoAAAANSUhEUgAAAAIAAAACCAYAAABytg0kAAAAFUlEQVR42mP8z8Dwn4EIwDiqkL4KAcT9GO0U4BxoAAAAAElFTkSuQmCC";
  }
  if (cmd === "fs_read_b64_range") {
    // Pruebas: window.__fvDemoFile = Uint8Array con un archivo real
    const real = typeof window !== "undefined" && (window.__fvDemoFiles?.[args.path.split("/").pop()] || window.__fvDemoFile);
    if (real) {
      const part = real.subarray(args.offset, args.offset + args.len);
      let bin = "";
      for (let i = 0; i < part.length; i += 0x8000) bin += String.fromCharCode.apply(null, part.subarray(i, i + 0x8000));
      return [btoa(bin), real.length];
    }
    const all = atob(await demoCall("fs_read_b64", args));
    return [btoa(all.slice(args.offset, args.offset + args.len)), all.length];
  }
  if (cmd === "fs_write_b64_part") {
    if (args.last) window.__fvSaved = [...(window.__fvSaved || []), args.path];
    return args.path;
  }
  if (cmd === "fs_write_b64") {
    window.__fvSaved = [...(window.__fvSaved || []), args.path];
    return args.path;
  }
  if (cmd === "fs_read_text") return "function onCreate()\n  makeLuaSprite('bg', 'stage/back', -600, -300)\n  addLuaSprite('bg', false)\nend\n";
  if (cmd === "sprite_check") return { checked: 14, items: [{ level: "bad", path: "characters/hex.json", line: 0, text: "La animación «singLEFT» busca «hex left» y no existe en el XML (el personaje se queda trabado o desaparece)" }] };
  if (cmd === "song_check") return { checked: 4, items: [{ level: "warn", path: "data/glitcher", line: 0, text: "El chart pide voces y no hay songs/glitcher/Voices.ogg" }] };
  if (cmd === "dup_files") return { groups: [{ size: 2400000, paths: ["images/hex.png", "images/backup/hex.png"] }], wasted: 2400000 };
  if (cmd === "mod_replace") return { files: [{ path: "scripts/intro.lua", count: 3, line: 4, sample: "makeLuaSprite('bg', 'oldStage', 0, 0)" }], total: 3, applied: Boolean(args.apply) };
  if (cmd === "crash_logs") return [{ path: "/demo/crash/PsychEngine_2026-12-05.txt", name: "PsychEngine_2026-12-05.txt", modified: Date.now() - 3600e3, size: 2100 }];
  if (cmd === "case_check") return { files: 320, refs: 140, fixed: 0, items: [{ level: "fixable", path: "characters/bf.json", line: 2, text: "Lo pide como «images/characters/Boyfriend.png» pero el archivo se llama «images/characters/BOYFRIEND.png»", wanted: "images/characters/Boyfriend.png", actual: "images/characters/BOYFRIEND.png" }] };
  if (cmd === "pc_check") return [{ level: "bad", path: "scripts/intro.lua", line: 12, text: "os.execute: corre comandos de la PC, en el celular no existe" }, { level: "warn", path: "shaders/vcr.frag", line: 1, text: "#version en el shader: los celulares usan GLSL ES y puede no compilar" }];
  if (cmd === "find_orphans") return { items: [{ path: "images/bg/old_sky.png", size: 3200000 }, { path: "sounds/unused.ogg", size: 400000 }], total: 3600000, checked: 220 };
  if (cmd === "list_trash") return [{ id: "1-demo", kind: "mod", title: "VS Demo", original: "/x/mods/VS Demo", deleted_at: Date.now() - 7200e3, size: 52e6, is_dir: true }];
  if (cmd === "trash_mod" || cmd === "trash_file") return { id: "demo", title: "demo" };
  if (cmd === "check_mod") return { files: 120, checked: 80, fixable: 1, fixed: 0, items: [{ level: "fixable", path: "data/hex/hex.json", text: "JSON con comas de más" }, { level: "warn", path: "scripts/glitch.lua", text: "Falta «end» para el «if» de la línea 12" }] };
  return null;
}

// Comandos que no deben llenar el registro si fallan (se reintentan solos).
const QUIET = new Set(["take_pending_import", "log_line", "get_logs"]);

async function call(cmd, args = {}) {
  if (!isTauri) return demoCall(cmd, args);
  try {
    return await invoke(cmd, args);
  } catch (e) {
    if (!QUIET.has(cmd)) log("error", `${cmd}: ${errorText(e)}`);
    throw e;
  }
}

/** Igual que call(), pero para lo que pasa por la carpeta del FNF oficial (SAF). */
async function viaSaf(name, p) {
  try {
    return await p;
  } catch (e) {
    log("error", `${name}: ${errorText(e)}`);
    throw e;
  }
}

/** Herramientas que trabajan con la ruta de un mod: si está en la carpeta del FNF oficial, se usa una copia. */
function onPath(modPath, cmd, fn, opts) {
  if (!saf.safPath(modPath)) return fn(modPath);
  return viaSaf(cmd, saf.withLocalCopy(modPath, fn, opts));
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
  fvMoveDir: (from, to) => call("fv_move_dir", { from, to }),

  scanEngines: (root, extraPaths) => call("scan_engines", { root, extraPaths }),
  listMods: (enginePath, folder) =>
    saf.isSaf(enginePath) ? viaSaf("list_mods", saf.listMods(enginePath, folder)) : call("list_mods", { enginePath, folder }),
  toggleMod: (enginePath, folder, modId, enable, inDisabled) =>
    saf.isSaf(enginePath)
      ? viaSaf("toggle_mod", saf.toggleMod(enginePath, folder, modId, enable))
      : call("toggle_mod", { enginePath, folder, modId, enable, inDisabled }),
  deleteMod: (enginePath, folder, modId, inDisabled) =>
    saf.isSaf(enginePath)
      ? viaSaf("delete_mod", saf.deleteMod(enginePath, folder, modId, inDisabled))
      : call("delete_mod", { enginePath, folder, modId, inDisabled }),
  renameMod: (enginePath, folder, modId, newName, inDisabled) =>
    saf.isSaf(enginePath)
      ? viaSaf("rename_mod", saf.renameMod(enginePath, folder, modId, newName, inDisabled))
      : call("rename_mod", { enginePath, folder, modId, newName, inDisabled }),
  movePriority: (enginePath, modId, delta) => call("move_mod_priority", { enginePath, modId, delta }),
  setModsOrder: (enginePath, order) => call("set_mods_order", { enginePath, order }),
  transferMod: (args) => transferMod(args),
  setModMeta: (enginePath, folder, modId, inDisabled, meta) =>
    saf.isSaf(enginePath)
      ? viaSaf("set_mod_meta", saf.setModMeta(enginePath, folder, modId, inDisabled, meta))
      : call("set_mod_meta", { enginePath, folder, modId, inDisabled, meta }),
  detectMod: (enginePath, folder, modId, inDisabled) =>
    saf.isSaf(enginePath)
      ? viaSaf(
          "detect_mod",
          saf.withLocalCopy(`${enginePath}/${inDisabled ? saf.offDir(enginePath, folder) : folder}/${modId}`, (local) => call("detect_path", { path: local }))
        )
      : call("detect_mod", { enginePath, folder, modId, inDisabled }),

  httpText: (url) => call("http_text", { url }),
  fbCount: (paths) => call("fb_count", { paths }),
  analyze: (path) => call("analyze_archive", { path }),
  apkKind: (path) => call("apk_kind", { path }),
  modComplete: (modPath, name) => call("mod_complete", { modPath, name }),
  install: (args) => call("install_mod", args),
  extractAll: (id, archivePath, destDir) => call("extract_all", { id, archivePath, destDir }),
  extractEntry: (archivePath, entry, destDir) => call("extract_entry", { archivePath, entry, destDir }),
  deleteTemp: (path) => call("delete_temp", { path }).catch(() => {}),

  listDownloads: (dir) => call("list_downloads", { dir }),
  deleteDownload: (path) => call("delete_download", { path }),
  renameDownload: (path, newName) => call("rename_download", { path, newName }),
  exportMod: (modPath, outDir) => onPath(modPath, "export_mod", (p) => call("export_mod", { modPath: p, outDir })),

  // Herramientas
  readText: (path) => (saf.safPath(path) ? viaSaf("fv_read_text", saf.readText(path)) : call("fv_read_text", { path })),
  writeText: (path, text) => (saf.safPath(path) ? viaSaf("fv_write_text", saf.writeText(path, text)) : call("fv_write_text", { path, text })),
  modsUsage: (enginePath, folder) =>
    saf.isSaf(enginePath) ? viaSaf("mods_usage", saf.modsUsage(enginePath, folder)) : call("mods_usage", { enginePath, folder }),
  applyProfile: (enginePath, folder, enabled) =>
    saf.isSaf(enginePath) ? viaSaf("apply_profile", saf.applyProfile(enginePath, folder, enabled)) : call("apply_profile", { enginePath, folder, enabled }),
  backupEngine: (id, enginePath, engineName, outDir) =>
    saf.isSaf(enginePath)
      ? viaSaf("backup_engine", saf.withLocalCopy(enginePath, (p) => call("backup_engine", { id, enginePath: p, engineName, outDir })))
      : call("backup_engine", { id, enginePath, engineName, outDir }),
  backupInfo: (path) => call("backup_info", { path }),
  restoreBackup: (id, path, enginePath) => call("restore_backup", { id, path, enginePath }),
  auditMod: (modPath) => onPath(modPath, "audit_mod", (p) => call("audit_mod", { modPath: p })),
  rarSupported: () => call("rar_supported").catch(() => false),
  pcScan: (path) => call("pc_scan", { path }),
  pcConvert: (args) => call("pc_convert", args),
  readEntryB64: (path, entry) => call("read_entry_b64", { path, entry }),
  writePackPng: (modPath, b64) => call("write_pack_png", { modPath, b64 }),
  checkMod: (modPath, fix, backupDir) =>
    onPath(modPath, "check_mod", (p) => call("check_mod", { modPath: p, fix, backupDir }), { syncBack: fix }),
  version: () => call("app_version"),
  detectPath: (path) => call("detect_path", { path }),

  // Papelera
  trashMod: (enginePath, folder, modId, inDisabled, trashDir, title) =>
    call("trash_mod", { enginePath, folder, modId, inDisabled, trashDir, title }),
  trashFile: (path, trashDir) => call("trash_file", { path, trashDir }),
  restoreTrash: (trashDir, id) => call("restore_trash", { trashDir, id }),
  listTrash: (trashDir, keepDays) => call("list_trash", { trashDir, keepDays }),
  purgeTrash: (trashDir, id = "") => call("purge_trash", { trashDir, id }),

  // Modo creador
  readPack: (modPath) => onPath(modPath, "read_pack", (p) => call("read_pack", { modPath: p })),
  writePack: (modPath, text) => onPath(modPath, "write_pack", (p) => call("write_pack", { modPath: p, text }), { syncBack: true }),
  compareMods: (a, b) => call("compare_mods", { a, b }),
  pngAvailable: () => call("png_optimizer_available").catch(() => false),
  optimizePngs: (id, modPath, backupDir) =>
    onPath(modPath, "optimize_pngs", (p) => call("optimize_pngs", { id, modPath: p, backupDir }), { syncBack: true }),
  copyForEdit: (modPath, rel, outDir) => onPath(modPath, "copy_for_edit", (p) => call("copy_for_edit", { modPath: p, rel, outDir })),

  /** Abre un enlace en el navegador del móvil. */
  openUrl: (url) => {
    if (!isTauri) {
      window.open(url, "_blank");
      return Promise.resolve();
    }
    return call("native_call", { cmd: "openUrl", args: { url } });
  },

  // Explorador (Modo creador)
  fsList: (path) => call("fs_list", { path }),
  fsReadText: (path) => call("fs_read_text", { path }),
  fsWriteText: (path, text, backupDir = null) => call("fs_write_text", { path, text, backupDir }),
  fsReadB64: (path, max = null) => call("fs_read_b64", { path, max }),
  fsWriteB64: (path, b64) => call("fs_write_b64", { path, b64 }),
  /** Dirección para que el navegador lea el archivo directo (sin pasar por JavaScript). Null en la demo. */
  fileUrl: (path) => (isTauri ? convertFileSrc(path) : null),
  /** Un pedazo del archivo en base64: [pedazo, tamaño total]. */
  fsReadB64Range: (path, offset, len) => call("fs_read_b64_range", { path, offset, len }),
  /** Guarda un Blob grande por pedazos de 3 MB (en Android los bytes crudos se vuelven texto enorme). */
  fsWriteBlob: async (path, blob, onProgress = null) => {
    const STEP = 3 * 1048576;
    const n = Math.max(1, Math.ceil(blob.size / STEP));
    for (let i = 0; i < n; i++) {
      const part = blob.slice(i * STEP, (i + 1) * STEP);
      const b64 = await new Promise((ok, bad) => {
        const r = new FileReader();
        r.onload = () => ok(String(r.result).split(",")[1] || "");
        r.onerror = () => bad(r.error);
        r.readAsDataURL(part);
      });
      await call("fs_write_b64_part", { path, b64, first: i === 0, last: i === n - 1 });
      onProgress?.((i + 1) / n);
    }
    return path;
  },
  fsMkdir: (path) => call("fs_mkdir", { path }),
  fsRename: (path, newName) => call("fs_rename", { path, newName }),
  fsTransfer: (paths, dest, copy) => call("fs_transfer", { paths, dest, copy }),
  fsTrash: (paths, trashDir) => call("fs_trash", { paths, trashDir }),
  fsCase: (paths, mode, recursive) => call("fs_case", { paths, mode, recursive }),
  fsSearch: (root, query, limit = 300) => call("fs_search", { root, query, limit }),
  fsSize: (paths) => call("fs_size", { paths }),
  fsApplyZip: (zipPath, dest, backupDir) => call("fs_apply_zip", { zipPath, dest, backupDir }),
  fsZipList: (zipPath) => call("fs_zip_list", { zipPath }),
  fsPlace: (src, entry, dest, backupDir) => call("fs_place", { src, entry: entry || null, dest, backupDir }),

  // Herramientas de porter
  caseCheck: (modPath, fix) => onPath(modPath, "case_check", (p) => call("case_check", { modPath: p, fix }), { syncBack: fix }),
  pcCheck: (modPath) => onPath(modPath, "pc_check", (p) => call("pc_check", { modPath: p })),
  findOrphans: (modPath) => onPath(modPath, "find_orphans", (p) => call("find_orphans", { modPath: p })),
  moveOrphans: (modPath, rels, backupDir) => call("move_orphans", { modPath, rels, backupDir }),
  oggAvailable: () => call("ogg_available").catch(() => false),
  optimizeOggs: (id, modPath, backupDir, quality) =>
    onPath(modPath, "optimize_oggs", (p) => call("optimize_oggs", { id, modPath: p, backupDir, quality }), { syncBack: true }),
  modReplace: (modPath, find, replace, caseSensitive, apply, backupDir = null) =>
    onPath(modPath, "mod_replace", (p) => call("mod_replace", { modPath: p, find, replace, caseSensitive, apply, backupDir }), { syncBack: apply }),
  spriteCheck: (modPath) => onPath(modPath, "sprite_check", (p) => call("sprite_check", { modPath: p })),
  songCheck: (modPath) => onPath(modPath, "song_check", (p) => call("song_check", { modPath: p })),
  dupFiles: (modPath) => onPath(modPath, "dup_files", (p) => call("dup_files", { modPath: p })),
  crashLogs: (enginePath) => call("crash_logs", { enginePath }),
  pathsExist: (base, rels) => call("paths_exist", { base, rels }),

  getLogs: () => call("get_logs"),
  clearLogs: () => call("clear_logs"),
};

/** Mover o copiar un mod entre motores (también hacia/desde la carpeta del FNF oficial). */
async function transferMod(args) {
  const fromSaf = saf.isSaf(args.fromEngine);
  const toSaf = saf.isSaf(args.toEngine);
  if (!fromSaf && !toSaf) return call("transfer_mod", args);
  const fromPath = `${args.fromEngine}/${args.inDisabled ? (fromSaf ? saf.offDir(args.fromEngine, args.fromFolder) : "disabled-" + args.fromFolder) : args.fromFolder}/${args.modId}`;
  return viaSaf(
    "transfer_mod",
    (async () => {
      if (fromSaf && toSaf) throw new Error("No se puede pasar de una carpeta de app a otra");
      if (fromSaf) {
        const dest = await saf.copyOut(fromPath, `${args.toEngine}/${args.toFolder}`);
        if (!args.copy) await saf.deleteMod(args.fromEngine, args.fromFolder, args.modId, args.inDisabled);
        return dest;
      }
      await saf.copyIn(args.toEngine, fromPath, args.toFolder);
      if (!args.copy) await call("delete_mod", { enginePath: args.fromEngine, folder: args.fromFolder, modId: args.modId, inDisabled: args.inDisabled });
      return `${args.toEngine}/${args.toFolder}/${args.modId}`;
    })()
  );
}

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
