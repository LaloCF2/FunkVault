// Catálogo de LaloCF Ports (lalocf-ports.xubi.org) dentro de la app.
// Lee los mismos datos que la página: data-mods.js / data-apks.js / data-scripts.js
// y lo que se crea o edita desde su panel (Firebase, solo lectura).
import { api, load, save, log, errorText } from "./api.js";
import { WEB } from "./config.js";
import { parseJsData } from "./jsdata.js";

export const KINDS = {
  mod: { file: "data-mods.js", path: "mods_custom", label: "Mods" },
  apk: { file: "data-apks.js", path: "apks_custom", label: "Bases" },
  script: { file: "data-scripts.js", path: "scripts_custom", label: "Scripts" },
};

export const GAMA = { low: "Gama baja", mid: "Gama media", "mid-high": "Gama media-alta", high: "Gama alta" };
export const LANGS = { es: "Español", en: "Inglés", "es-en": "Español / Inglés", otro: "Otro idioma" };

const CACHE_KEY = "portsCatalog";

async function getText(url) {
  const r = await api.httpText(url);
  if (!r || r.status >= 400) throw new Error(`${r?.status || "sin respuesta"} en ${url}`);
  return String(r.body || "");
}

async function getJson(path) {
  try {
    const t = await getText(`${WEB.firebase}/${path}.json`);
    return JSON.parse(t) || {};
  } catch (e) {
    log("info", `LaloCF Ports: no se pudo leer ${path} (${errorText(e)})`);
    return null;
  }
}

async function getData(file) {
  try {
    return parseJsData(await getText(`${WEB.ports}/js/modules/${file}`));
  } catch (e) {
    log("info", `LaloCF Ports: ${file} desde la web falló, uso GitHub (${errorText(e)})`);
    return parseJsData(await getText(`${WEB.portsMirror}/js/modules/${file}`));
  }
}

/** Convierte rutas de la página ("assets/...") en enlaces completos. */
export function absUrl(u) {
  if (!u || typeof u !== "string") return "";
  const s = u.trim();
  if (/^https?:\/\//i.test(s)) return s;
  if (s.startsWith("//")) return "https:" + s;
  return `${WEB.ports}/${s.replace(/^\.?\//, "")}`;
}

/** Mezcla los datos fijos con lo editado en el panel (igual que applyCustom de la página). */
export function merge(base, custom) {
  const out = [];
  custom = custom || {};
  Object.entries(custom)
    .filter(([id, c]) => !base[id] && c && c.title && !c.removed)
    .sort((a, b) => (b[1].createdAt || 0) - (a[1].createdAt || 0))
    .forEach(([id, c]) => out.push([id, { ...c, custom: true }]));
  Object.entries(base).forEach(([id, d]) => {
    const c = custom[id];
    if (c && c.removed) return;
    out.push([id, c ? { ...d, ...c } : d]);
  });
  return out;
}

/** Tipo de motor (para colores y compatibilidad) a partir del texto "P-Slice Engine", "CodeName"… */
export function engineKind(text) {
  const t = String(text || "").toLowerCase();
  if (/p-?slice/.test(t)) return "pslice";
  if (/codename/.test(t)) return "codename";
  if (/nova/.test(t)) return "nova";
  if (/js ?engine/.test(t)) return "js";
  if (/v-?slice|base game|funkin 0\.[5-9]/.test(t)) return "vslice";
  if (/psych/.test(t)) return "psych";
  return "other";
}

function normalize(kind, id, d, live, index) {
  const img = absUrl(d.img);
  const images = (Array.isArray(d.images) && d.images.length ? d.images : [d.img]).map(absUrl).filter(Boolean);
  return {
    id,
    kind,
    index,
    title: String(d.title || id),
    img,
    images: [...new Set(images)],
    desc: String(d.desc || "").replace(/\/n(?=\/n|[A-ZÁÉÍÓÚÑ¡¿])/g, "\n"),
    version: String(d.version || ""),
    engine: d.engine || "",
    engineKind: engineKind(d.engine || d.version || d.title),
    gama: d.gama || "",
    ram: d.ram || "",
    size: d.size || "",
    lang: d.lang || "",
    creator: d.creator || "",
    creatorLink: d.creatorLink || "",
    changelog: d.changelog || "",
    downloads: (Array.isArray(d.downloads) ? d.downloads : [])
      .filter((x) => x && x.link)
      .map((x) => ({ name: String(x.name || "Descarga"), link: absUrl(x.link) })),
    pinned: Boolean(live.pinned?.[id]),
    isNew: live.newMods?.[`card-${id}`] === true,
    broken: Boolean(live.broken?.[id]),
    downloadsCount: Number(live.downloads?.[id] || 0),
    updated: d.updatedAt || d.createdAt || 0,
  };
}

let memory = null;

/** Lo último guardado (para mostrar algo al instante). */
export function cachedCatalog() {
  if (memory) return memory;
  memory = load(CACHE_KEY, null);
  return memory;
}

/** Descarga el catálogo completo. `partial` = true si Firebase no respondió (solo datos fijos). */
export async function loadCatalog() {
  const kinds = Object.entries(KINDS);
  const [bases, customs, pinned, newMods, broken, downloads] = await Promise.all([
    Promise.all(kinds.map(([, k]) => getData(k.file).catch((e) => (log("error", `LaloCF Ports ${k.file}: ${errorText(e)}`), null)))),
    Promise.all(kinds.map(([, k]) => getJson(k.path))),
    getJson("pinned_mods"),
    getJson("new_mods_status"),
    getJson("broken_links"),
    getJson("downloads"),
  ]);
  if (bases.every((b) => !b) && customs.every((c) => !c)) {
    throw new Error("No se pudo conectar con LaloCF Ports. Revisa tu internet.");
  }
  const live = { pinned: pinned || {}, newMods: newMods || {}, broken: broken || {}, downloads: downloads || {} };
  const items = [];
  kinds.forEach(([kind], i) => {
    merge(bases[i] || {}, customs[i] || {}).forEach(([id, d], index) => {
      if (d.draft || d.hidden) return; // borradores y secretos no se muestran
      items.push(normalize(kind, id, d, live, index));
    });
  });
  memory = { items, at: Date.now(), partial: customs.every((c) => c === null) };
  save(CACHE_KEY, memory);
  return memory;
}

export function findItem(id) {
  return cachedCatalog()?.items.find((i) => i.id === id) || null;
}

/** Saca el id de un enlace compartido de la página (…/?share=mod97_7). */
export function shareId(url) {
  try {
    const u = new URL(url);
    const host = u.hostname.toLowerCase();
    if (host !== "lalocf-ports.xubi.org" && !(host === "lalocf2.github.io" && u.pathname.startsWith("/fnf_ports"))) return null;
    return u.searchParams.get("share") || "";
  } catch {
    return null;
  }
}

/** Qué hacer con un enlace de descarga: bajarlo dentro de la app, abrir otra ficha o abrir el navegador. */
export function linkAction(link) {
  if (shareId(link)) return "item";
  let u;
  try {
    u = new URL(link);
  } catch {
    return "none";
  }
  const host = u.hostname.replace(/^www\./, "").toLowerCase();
  const path = u.pathname.toLowerCase();
  if (/\.(zip|7z|rar|apk)$/.test(path)) return "download";
  if (host === "github.com" && !path.includes("/releases/download/") && path.split("/").filter(Boolean).length >= 2) return "github";
  if (host.includes("mediafire.com") && !path.includes("/folder/")) return "download";
  if ((host.includes("drive.google.com") && path.includes("/file/")) || host.includes("drive.usercontent.google.com")) return "download";
  if (host.includes("drive.google.com") && u.searchParams.get("id")) return "download";
  if (host === "gamebanana.com" && /\/mods\/\d+/.test(path)) return "download";
  if (host.includes("dropbox.com")) return "download";
  return "browser";
}

/** Nombre corto del servidor para el botón (MediaFire, Drive, GitHub…). */
export function hostLabel(link) {
  try {
    const h = new URL(link).hostname.replace(/^www\./, "").toLowerCase();
    if (h.includes("mediafire")) return "MediaFire";
    if (h.includes("google")) return "Drive";
    if (h.includes("mega.")) return "MEGA";
    if (h.includes("github")) return "GitHub";
    if (h.includes("gamebanana")) return "GameBanana";
    if (h.includes("dropbox")) return "Dropbox";
    if (h.includes("lalocf")) return "LaloCF Ports";
    return h;
  } catch {
    return "";
  }
}
