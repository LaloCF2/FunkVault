// SwaggyMods (swaggymods.com): catálogo de mods de FNF hecho por otra persona.
// No tiene API: se lee su página como lo haría el navegador y cada mod se baja
// desde su fuente (casi siempre GameBanana). Por eso algunos pueden no bajarse.
import { api, isTauri, load, save, log, errorText } from "./api.js";

export const SWAGGY = "https://www.swaggymods.com";

const PLATFORMS =
  /^(pc|v-?slice|psych(?: engine)?|codename(?: engine)?|p-?slice|nova(?: engine)?|js engine|kade(?: engine)?|base game|m[oó]vil|mobile|android|ios)$/i;

/** Pide una página de SwaggyMods (en el navegador de prueba usa datos de ejemplo). */
async function getHtml(url) {
  if (!isTauri) return { body: demoHtml(url), url };
  const r = await api.httpText(url);
  if (!r || r.status >= 400) throw new Error(`SwaggyMods respondió ${r?.status || "sin respuesta"}`);
  return { body: String(r.body || ""), url: r.url || url };
}

function parse(html) {
  return new DOMParser().parseFromString(html, "text/html");
}

function abs(u) {
  if (!u) return "";
  try {
    return new URL(u, SWAGGY).toString();
  } catch {
    return "";
  }
}

const MOD_HREF = /^(?:https?:\/\/(?:www\.)?swaggymods\.com)?\/mods\/([^/?#]+)\/?(?:[?#].*)?$/i;

function slugOf(a) {
  const m = MOD_HREF.exec(a.getAttribute("href") || "");
  return m ? decodeURIComponent(m[1]) : null;
}

/** La imagen real detrás de /_next/image?url=… */
function realImage(img) {
  if (!img) return "";
  let src = img.getAttribute("src") || "";
  if (!src || src.startsWith("data:")) {
    const set = img.getAttribute("srcset") || img.getAttribute("data-srcset") || "";
    src = set.split(",").map((s) => s.trim().split(/\s+/)[0]).filter(Boolean).pop() || img.getAttribute("data-src") || "";
  }
  if (!src) return "";
  try {
    const u = new URL(src, SWAGGY);
    if (u.pathname.startsWith("/_next/image")) {
      const inner = u.searchParams.get("url");
      if (inner) return abs(inner);
    }
    return u.toString();
  } catch {
    return "";
  }
}

/** Miniatura chica de GameBanana (la misma que usa la pestaña de GameBanana). */
export function small(url) {
  const m = /^(https:\/\/images\.gamebanana\.com\/img\/ss\/mods\/)(?!\d+-\d+_)([^/?#]+)$/i.exec(url || "");
  return m ? `${m[1]}220-90_${m[2]}` : url;
}

const leafTexts = (root) =>
  [...root.querySelectorAll("*")]
    .filter((el) => !el.children.length)
    .map((el) => el.textContent.replace(/\s+/g, " ").trim())
    .filter(Boolean);

/** Lee las tarjetas de una página de la lista (sin depender de sus clases). */
export function parseList(html) {
  const doc = parse(html);
  const anchors = [...doc.querySelectorAll("a[href]")].filter((a) => slugOf(a));
  const order = [];
  const first = new Map();
  for (const a of anchors) {
    const s = slugOf(a);
    if (!first.has(s)) {
      first.set(s, a);
      order.push(s);
    }
  }
  const slugsIn = (el) => new Set([...el.querySelectorAll("a[href]")].map(slugOf).filter(Boolean));
  const items = [];
  for (const slug of order) {
    // Subimos desde el enlace hasta la tarjeta: el contenedor más grande que solo habla de este mod.
    let root = first.get(slug);
    while (root.parentElement && root.parentElement !== doc.body) {
      const set = slugsIn(root.parentElement);
      if (set.size > 1) break;
      root = root.parentElement;
    }
    const img = root.querySelector("img");
    if (!img) continue; // enlaces sueltos (menús, "ver más")
    const text = root.textContent.replace(/\s+/g, " ");
    const leaves = leafTexts(root);
    const heading = root.querySelector("h1,h2,h3,h4,h5");
    let title = heading?.textContent.trim() || "";
    if (!title) title = (img.getAttribute("alt") || "").replace(/^portada de\s*/i, "").trim();
    if (!title) title = first.get(slug).textContent.trim() || slug.replace(/-/g, " ");
    const author = leaves.find((t) => /^por\s+\S/i.test(t))?.replace(/^por\s+/i, "") || (/\bpor\s+([^★·|]+?)(?=\s+★|\s{2}|$)/i.exec(text)?.[1] || "").trim();
    const rate = /★\s*([\d.,]+)\s*\((\d+)\)/.exec(text);
    const num = /MOD\s*#\s*(\d+)/i.exec(text);
    const tags = [...new Set(leaves.filter((t) => PLATFORMS.test(t)))];
    const image = realImage(img);
    items.push({
      id: slug,
      slug,
      title,
      author,
      image: small(image),
      imageFull: image,
      rating: rate ? Number(rate[1].replace(",", ".")) : 0,
      votes: rate ? Number(rate[2]) : 0,
      num: num ? Number(num[1]) : 0,
      tags,
    });
  }
  const pages = Math.max(
    1,
    ...[...doc.querySelectorAll("a[href*='pagina=']")].map((a) => Number(/pagina=(\d+)/.exec(a.getAttribute("href"))?.[1] || 1))
  );
  return { items, pages };
}

/**
 * Una página de la lista.
 * opts: { page, q, mobile, order: "" | "descargas" }
 */
export async function listMods({ page = 1, q = "", mobile = false, order = "" } = {}) {
  const p = new URLSearchParams();
  if (q) p.set("q", q);
  if (mobile) p.set("movil", "1");
  if (order) p.set("orden", order);
  if (page > 1) p.set("pagina", String(page));
  const qs = p.toString();
  const { body } = await getHtml(`${SWAGGY}/mods${qs ? "?" + qs : ""}`);
  return parseList(body);
}

// ---------- Ficha de un mod ----------

const DETAIL_KEY = "swaggyLinks";
const known = load(DETAIL_KEY, {});

const DL_HOST = /(mediafire\.com|drive\.google\.com|drive\.usercontent\.google\.com|mega\.nz|dropbox\.com|github\.com|gamebanana\.com\/dl\/)/i;

function gbIdOf(url) {
  return /gamebanana\.com\/mods\/(\d+)/i.exec(url || "")?.[1] || null;
}

/**
 * Dónde se baja un mod: { gbId } si está en GameBanana, { link } si es MediaFire/Drive/…,
 * o { page } si solo se puede abrir su página.
 */
export async function whereToGet(slug) {
  if (known[slug]) return known[slug];
  const page = `${SWAGGY}/mods/${encodeURIComponent(slug)}`;
  const { body } = await getHtml(page);
  const doc = parse(body);
  const hrefs = [...doc.querySelectorAll("a[href]")].map((a) => abs(a.getAttribute("href")));
  let out = null;
  const gb = hrefs.map(gbIdOf).find(Boolean) || gbIdOf(body);
  if (gb) out = { gbId: gb };
  if (!out) {
    const link = hrefs.find((h) => DL_HOST.test(h));
    if (link) out = { link };
  }
  if (!out) {
    // Botón de descarga que pasa por su redirección (/go/…): vemos a dónde lleva.
    const go = hrefs.find((h) => /swaggymods\.com\/go\//i.test(h));
    if (go && isTauri) {
      try {
        const r = await api.httpText(go);
        const final = r?.url || "";
        const id = gbIdOf(final);
        if (id) out = { gbId: id };
        else if (DL_HOST.test(final)) out = { link: final };
      } catch (e) {
        log("info", `SwaggyMods: no se pudo seguir ${go} (${errorText(e)})`);
      }
    }
  }
  if (!out) return { page };
  known[slug] = out;
  save(DETAIL_KEY, known);
  return out;
}

// ---------- Datos de ejemplo (solo para probar en el navegador) ----------

function demoHtml(url) {
  if (/\/mods\/[^?]/.test(url.replace(SWAGGY, ""))) {
    return `<main><h1>Demo</h1><a href="${SWAGGY}/go/abc?src=ficha">Ver / descargar en GameBanana</a><a href="https://gamebanana.com/mods/724276">Ver en GameBanana</a></main>`;
  }
  const page = Number(/pagina=(\d+)/.exec(url)?.[1] || 1);
  const names = ["VS Hex Reboot", "Funk do ienai", "Vs Editor", "Mid-Fight Masses", "Indie Cross Demo", "Week 7 Remix", "Sonic Legacy", "Tricky Expurgation"];
  const tags = ["V-Slice", "PC", "Psych Engine", "Codename"];
  const cards = names
    .map((n, i) => {
      const slug = n.toLowerCase().replace(/[^a-z0-9]+/g, "-") + "-" + page;
      return `<article><a href="/mods/${slug}"><div><img alt="Portada de ${n}" src="/_next/image?url=${encodeURIComponent(
        "https://images.gamebanana.com/img/ss/mods/demo" + i + ".jpg"
      )}&w=640&q=75"><span>MOD#${4548 - i - (page - 1) * 8}</span><span>GameBanana</span></div></a><h3><a href="/mods/${slug}">${n}</a></h3><p>por Creador${i + 1}</p><div><span>★ ${(3 + (i % 3) * 0.6).toFixed(1)} (${6 + i})</span></div><ul><li>${tags[i % 4]}</li></ul></article>`;
    })
    .join("");
  return `<html><body><nav><a href="/mods">Mods</a></nav><section>${cards}</section><nav><a href="/mods?pagina=${page + 1}">Siguiente</a><a href="/mods?pagina=146">146</a></nav></body></html>`;
}
