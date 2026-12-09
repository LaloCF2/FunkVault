// Motores dentro de Android/data/<paquete> (FNF oficial / V-Slice móvil).
// Android 11+ no deja leer esas carpetas directo, así que todo pasa por el acceso de
// carpeta del sistema (SAF) que da el usuario una vez, como en los gestores de archivos.
import { invoke } from "@tauri-apps/api/core";

const isTauri = typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;

/** ruta del motor → { pkg, base } (base = "files" normalmente) */
const engines = new Map();
let tempDir = "";

function nat(cmd, args = {}) {
  if (!isTauri) return Promise.reject(new Error("Solo en Android"));
  return invoke("native_call", { cmd, args });
}

/** Se llama después de buscar motores. */
export function registerEngines(list, base) {
  engines.clear();
  tempDir = base ? `${base}/.temp/fnf` : "";
  for (const e of list) {
    if (!e.locked || !e.pkg) continue;
    const marker = `/Android/data/${e.pkg}`;
    const i = e.path.indexOf(marker);
    const base = i >= 0 ? e.path.slice(i + marker.length).replace(/^\/+/, "") : "files";
    engines.set(e.path, { pkg: e.pkg, base });
  }
}

export function isSaf(enginePath) {
  return engines.has(enginePath);
}

/** ¿La ruta (de un mod) está dentro de un motor con candado? → { engine, pkg, rel } */
export function safPath(path) {
  for (const [ep, info] of engines) {
    if (path === ep || path.startsWith(ep + "/")) {
      const sub = path.slice(ep.length).replace(/^\/+/, "");
      return { engine: ep, pkg: info.pkg, rel: [info.base, sub].filter(Boolean).join("/") };
    }
  }
  return null;
}

function info(enginePath) {
  const i = engines.get(enginePath);
  if (!i) throw new Error("Motor sin acceso de carpeta");
  return i;
}

const rel = (i, ...parts) => [i.base, ...parts].filter(Boolean).join("/");

// Carpeta de mods apagados: "disabled-mods" o, si ya existe, una "offmods" hecha a mano.
const offDirs = new Map(); // ruta del motor → nombre
const offChosen = new Map(); // ruta del motor → nombre elegido en los ajustes del motor

/** Carpeta de apagados elegida a mano ("" = detectar sola). */
export function setOffChoice(enginePath, name) {
  if (name) offChosen.set(enginePath, name);
  else offChosen.delete(enginePath);
  offDirs.delete(enginePath);
}
async function offName(enginePath, folder) {
  if (folder !== "mods") return `disabled-${folder}`;
  if (offChosen.has(enginePath)) {
    offDirs.set(enginePath, offChosen.get(enginePath));
    return offChosen.get(enginePath);
  }
  if (offDirs.has(enginePath)) return offDirs.get(enginePath);
  const i = info(enginePath);
  const r = await nat("safList", { pkg: i.pkg, rel: rel(i) }).catch(() => null);
  const names = (r?.items || []).filter((x) => x.dir).map((x) => x.name);
  const name = names.find((n) => n === "disabled-mods") || names.find((n) => /^off[-_ ]?mods$/i.test(n)) || "disabled-mods";
  offDirs.set(enginePath, name);
  return name;
}
/** Nombre de la carpeta de apagados que ya se conoce (para armar rutas sin esperar). */
export function offDir(enginePath, folder) {
  return (folder === "mods" && offDirs.get(enginePath)) || `disabled-${folder}`;
}

async function dirOf(enginePath, folder, inDisabled) {
  return inDisabled ? offName(enginePath, folder) : folder;
}

export async function status(pkg) {
  return nat("safStatus", { pkg });
}

/** Abre el selector del sistema directo en la carpeta del juego. */
export async function request(pkg) {
  return nat("safRequest", { pkg });
}

/** Cuántos mods hay (para la tarjeta del motor). */
export async function counts(enginePath) {
  const i = info(enginePath);
  offDirs.delete(enginePath);
  const off_ = await offName(enginePath, "mods");
  const [on, off] = await Promise.all([
    nat("safList", { pkg: i.pkg, rel: rel(i, "mods") }).catch(() => null),
    nat("safList", { pkg: i.pkg, rel: rel(i, off_) }).catch(() => null),
  ]);
  const n = (r) => (r?.items || []).filter((x) => x.dir).length;
  return { enabled: n(on), disabled: n(off), exists: Boolean(on?.exists) };
}

function field(text, key) {
  if (!text) return "";
  try {
    const j = JSON.parse(text.replace(/,\s*([}\]])/g, "$1"));
    return typeof j[key] === "string" ? j[key] : "";
  } catch {
    const m = text.match(new RegExp(`"${key}"\\s*:\\s*"((?:[^"\\\\]|\\\\.)*)"`));
    return m ? m[1] : "";
  }
}

const MOD_HINTS = ["_polymod_meta.json", "pack.json", "data/", "songs/", "images/", "scripts/", "music/", "characters/", "stages/", "weeks/", "shared/"];

export async function listMods(enginePath, folder) {
  const i = info(enginePath);
  offDirs.delete(enginePath);
  const off = await offName(enginePath, folder);
  const offRel = rel(i, off);
  const r = await nat("safListMods", { pkg: i.pkg, dirs: [rel(i, folder), offRel] });
  const mods = [];
  const hidden = [];
  for (const m of r?.mods || []) {
    const inDisabled = m.dir === offRel;
    const kids = (m.children || []).map((c) => String(c).toLowerCase());
    const isMod = kids.some((k) => MOD_HINTS.includes(k));
    if (!isMod) {
      if (!inDisabled) hidden.push(m.id);
      continue;
    }
    let meta = null;
    try {
      meta = m.fv ? JSON.parse(m.fv) : null;
    } catch {
      meta = null;
    }
    mods.push({
      id: m.id,
      title: (field(m.polymod, "title") || field(m.pack, "name") || m.id).trim(),
      description: (field(m.polymod, "description") || field(m.pack, "description")).trim(),
      enabled: !inDisabled,
      in_disabled: inDisabled,
      icon: m.icon || null,
      meta,
    });
  }
  mods.sort((a, b) => a.title.toLowerCase().localeCompare(b.title.toLowerCase()));
  return { mods, hidden: hidden.sort(), uses_list: false };
}

export async function toggleMod(enginePath, folder, modId, enable) {
  const i = info(enginePath);
  const from = rel(i, await dirOf(enginePath, folder, enable), modId);
  await nat("safMove", { pkg: i.pkg, rel: from, to: rel(i, await dirOf(enginePath, folder, !enable)) });
}

export async function deleteMod(enginePath, folder, modId, inDisabled) {
  const i = info(enginePath);
  await nat("safDelete", { pkg: i.pkg, rel: rel(i, await dirOf(enginePath, folder, inDisabled), modId) });
}

export async function renameMod(enginePath, folder, modId, newName, inDisabled) {
  const i = info(enginePath);
  const name = String(newName).trim();
  if (!name || /[\\/:*?"<>|]/.test(name)) throw new Error("Nombre no válido");
  await nat("safRename", { pkg: i.pkg, rel: rel(i, await dirOf(enginePath, folder, inDisabled), modId), name });
  return name;
}

export async function setModMeta(enginePath, folder, modId, inDisabled, meta) {
  const i = info(enginePath);
  await nat("safWrite", { pkg: i.pkg, rel: rel(i, await dirOf(enginePath, folder, inDisabled), modId, ".funkvault.json"), text: JSON.stringify(meta, null, 2) });
}

/** Papelera corta: se aparta dentro de la misma carpeta y se borra al confirmar. */
export async function softDelete(enginePath, folder, mod) {
  const i = info(enginePath);
  const hold = rel(i, ".funkvault-borrando");
  await nat("safDelete", { pkg: i.pkg, rel: `${hold}/${mod.id}` }).catch(() => {});
  const from = rel(i, await dirOf(enginePath, folder, mod.in_disabled));
  await nat("safMove", { pkg: i.pkg, rel: `${from}/${mod.id}`, to: hold });
  return {
    undo: () => nat("safMove", { pkg: i.pkg, rel: `${hold}/${mod.id}`, to: from }),
    commit: () => nat("safDelete", { pkg: i.pkg, rel: `${hold}/${mod.id}` }).catch(() => {}),
  };
}

export async function applyProfile(enginePath, folder, enabled) {
  const { mods } = await listMods(enginePath, folder);
  let changed = 0;
  const errors = [];
  for (const m of mods) {
    const want = enabled.includes(m.id);
    if (m.enabled === want) continue;
    try {
      await toggleMod(enginePath, folder, m.id, want);
      changed++;
    } catch (e) {
      errors.push(String(e?.message || e));
    }
  }
  const missing = enabled.filter((id) => !mods.some((m) => m.id === id));
  return { changed, missing, errors };
}

export async function modsUsage(enginePath, folder) {
  const i = info(enginePath);
  const { mods } = await listMods(enginePath, folder);
  const out = [];
  for (const m of mods) {
    const u = await nat("safUsage", { pkg: i.pkg, rel: rel(i, await dirOf(enginePath, folder, m.in_disabled), m.id) }).catch(() => ({ size: 0, files: 0 }));
    out.push({ ...m, size: u.size, files: u.files });
  }
  return out;
}

/** Copia un mod (o carpeta) de adentro a una carpeta normal. Devuelve la ruta nueva. */
export async function copyOut(path, localDir) {
  const p = safPath(path);
  if (!p) throw new Error("Ruta no válida");
  const r = await nat("safCopyOut", { pkg: p.pkg, rel: p.rel, local: localDir });
  return r.path;
}

/** Copia una carpeta normal adentro del motor (en folder/). */
export async function copyIn(enginePath, localPath, folder) {
  const i = info(enginePath);
  return nat("safCopyIn", { pkg: i.pkg, local: localPath, to: rel(i, folder) });
}

/** Copia de trabajo de un mod para usar las herramientas normales (revisar, exportar...). */
export async function withLocalCopy(path, fn, { syncBack = false } = {}) {
  const p = safPath(path);
  if (!p) return fn(path);
  if (!tempDir) throw new Error("Sin carpeta temporal");
  // Dentro de una carpeta "mods" para que las herramientas lo acepten como mod.
  const work = `${tempDir}/${Date.now()}`;
  const dir = `${work}/mods`;
  const local = await copyOut(path, dir);
  try {
    const result = await fn(local);
    if (syncBack) {
      const parent = p.rel.split("/").slice(0, -1).join("/");
      await nat("safCopyIn", { pkg: p.pkg, local, to: parent });
    }
    return result;
  } finally {
    invoke("delete_temp", { path: work }).catch(() => {});
  }
}

/** Copia de trabajo para ver y editar un mod con el explorador normal.
 *  Al terminar, syncWorkCopy regresa al juego solo lo que cambió. */
export async function openWorkCopy(path) {
  const p = safPath(path);
  if (!p) return null;
  if (!tempDir) throw new Error("Sin carpeta temporal");
  const work = `${tempDir}/edit-${Date.now()}`;
  const local = await copyOut(path, `${work}/mods`);
  const before = await invoke("fs_snapshot", { path: local });
  return { pkg: p.pkg, rel: p.rel, local, work, before };
}

/** Regresa al juego lo que cambió en la copia de trabajo y la borra. Devuelve { copied, deleted }. */
export async function syncWorkCopy(wc, onProgress = null) {
  const after = await invoke("fs_snapshot", { path: wc.local });
  const old = new Map(wc.before.map(([r, size, t]) => [r, `${size}:${t}`]));
  const now = new Set(after.map(([r]) => r));
  const changed = after.filter(([r, size, t]) => old.get(r) !== `${size}:${t}`).map(([r]) => r);
  const removed = wc.before.map(([r]) => r).filter((r) => !now.has(r));
  let done = 0;
  const total = changed.length + removed.length;
  try {
    for (const r of changed) {
      const parent = [wc.rel, ...r.split("/").slice(0, -1)].join("/");
      await nat("safCopyIn", { pkg: wc.pkg, local: `${wc.local}/${r}`, to: parent });
      onProgress?.(++done, total);
    }
    for (const r of removed) {
      await nat("safDelete", { pkg: wc.pkg, rel: `${wc.rel}/${r}` }).catch(() => {});
      onProgress?.(++done, total);
    }
  } finally {
    invoke("delete_temp", { path: wc.work }).catch(() => {});
  }
  return { copied: changed.length, deleted: removed.length };
}

export async function readText(path, max = 2_000_000) {
  const p = safPath(path);
  const r = await nat("safRead", { pkg: p.pkg, rel: p.rel, max });
  if (!r.exists) throw new Error("No se encontró el archivo");
  return r.text;
}

export async function writeText(path, text) {
  const p = safPath(path);
  await nat("safWrite", { pkg: p.pkg, rel: p.rel, text });
}

/** Lista una carpeta cualquiera (para el explorador y los registros). */
export async function list(path) {
  const p = safPath(path);
  const r = await nat("safList", { pkg: p.pkg, rel: p.rel });
  return r;
}

export { nat as safNative };
