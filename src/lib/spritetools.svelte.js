// Herramientas del Spritesheet Generator y la "cesta" de archivos elegidos
// (se puede llenar desde varias carpetas del explorador).

export const TOOLS = [
  { id: "optimizador", label: "Optimizador PNG + XML", hint: "Quita frames repetidos, reacomoda y achica. El JSON es opcional", needs: ["png", "xml"], optional: ["json"], map: { modImage: "png", modXML: "xml", jsonUpdateUpload: "json" } },
  { id: "escaner", label: "Escáner de frames", hint: "Detecta los frames de un PNG desde cero (sin XML)", needs: ["png"], optional: ["json"], map: { imageInputScan: "png", jsonUpdateUpload: "json" } },
  { id: "compresor", label: "Compresor de imágenes", hint: "Baja el peso del PNG", needs: ["png"], map: { imgCompresorUpload: "png" } },
  { id: "gif_xml", label: "GIF desde PNG + XML", hint: "Para enseñar la animación", needs: ["png", "xml"], map: { gifPngUpload: "png", gifXmlUpload: "xml" } },
  { id: "atlas", label: "Animate Atlas → Sparrow", hint: "Animation.json + spritemaps (o .zip)", needs: ["json"], optional: ["png", "zip"], map: { atlasAllUpload: "*" } },
  { id: "png_to_astc", label: "PNG → ASTC", hint: "Convierte para gama baja", needs: ["png"], optional: ["xml", "json"], map: { pngFileInput: "png", xmlFileInput: "xml", jsonFileInput: "json" } },
  { id: "astc_xml", label: "Optimizador ASTC + XML", hint: "Texturas ASTC para móviles", needs: ["astc", "xml"], map: { modAstc: "astc", modXML: "xml" } },
  { id: "audio", label: "Compresor de audio OGG", hint: "Canciones más ligeras (con BPM)", needs: ["ogg"], map: { audioUpload: "ogg*" } },
  { id: "index", label: "Inicio de la página", hint: "Todas las herramientas", needs: [], map: {} },
];

export const SPRITE_EXTS = ["png", "xml", "json", "ogg", "astc", "zip"];

/** Qué tanto sirve una herramienta con estos archivos (10+ = tiene todo lo que pide). */
export function toolScore(t, exts) {
  if (!t.needs.length) return 0;
  const hit = t.needs.filter((n) => exts.includes(n)).length;
  const extra = (t.optional || []).filter((n) => exts.includes(n)).length;
  return hit === t.needs.length ? 10 + hit + extra : hit;
}

export function toolsFor(files) {
  const exts = files.map((f) => f.ext);
  return [...TOOLS].sort((a, b) => toolScore(b, exts) - toolScore(a, exts));
}

export const basket = $state({ files: [] });

const parent = (p) => p.split("/").slice(0, -1).join("/");

export function inBasket(path) {
  return basket.files.some((f) => f.path === path);
}

export function addToBasket(entries) {
  const add = entries
    .filter((e) => !e.dir && !inBasket(e.path))
    .map((e) => ({ path: e.path, name: e.name, size: e.size || 0, ext: (e.ext || e.name.split(".").pop() || "").toLowerCase(), folder: parent(e.path) }));
  basket.files = [...basket.files, ...add];
  return add.length;
}

export function toggleBasket(e) {
  if (inBasket(e.path)) basket.files = basket.files.filter((f) => f.path !== e.path);
  else addToBasket([e]);
}

export function removeFromBasket(path) {
  basket.files = basket.files.filter((f) => f.path !== path);
}

export function clearBasket() {
  basket.files = [];
}

// ---------- Importar resultados ----------

const stem = (n) => n.replace(/\.[^.]+$/, "").toLowerCase();
/** Quita lo que la página le agrega al nombre (_optimizado, -opt, (1)…). */
const core = (n) =>
  stem(n)
    .replace(/\s*\(\d+\)$/, "")
    .replace(/[-_ ]?(optimizado|optimized|opt|compressed|comprimido|nuevo|new|final|escaneado|scan)$/i, "");

/** Busca a qué archivo original corresponde un resultado (por nombre y tipo). */
export function matchSource(name, sources) {
  const ext = (name.split(".").pop() || "").toLowerCase();
  const same = sources.filter((s) => s.ext === ext);
  if (!same.length) return null;
  const base = core(name.split("/").pop());
  return same.find((s) => stem(s.name) === base) || same.find((s) => core(s.name) === base) || (same.length === 1 ? same[0] : null);
}

/** Nombre libre "x-nuevo.png" para no pisar el original. */
export function altName(name) {
  const dot = name.lastIndexOf(".");
  return dot > 0 ? `${name.slice(0, dot)}-nuevo${name.slice(dot)}` : `${name}-nuevo`;
}
