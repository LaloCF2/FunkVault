// GameBanana: inicio, búsqueda y ficha de mods (FNF = juego 8694).
// Las peticiones pasan por Rust para evitar bloqueos CORS.
import { api, isTauri } from "./api.js";

const GAME = 8694;

async function getJson(url) {
  if (!isTauri) {
    const r = await fetch(url);
    return r.json();
  }
  const res = await api.httpText(url);
  if (res.status >= 400) throw new Error(`GameBanana respondió ${res.status}`);
  try {
    return JSON.parse(res.body);
  } catch {
    throw new Error("GameBanana devolvió una respuesta inválida");
  }
}

function records(data) {
  if (Array.isArray(data?._aRecords)) return data._aRecords;
  if (Array.isArray(data)) return data;
  return [];
}

function imageOf(img) {
  if (!img?._sBaseUrl) return null;
  const f = img._sFile220 || img._sFile530 || img._sFile;
  return f ? `${img._sBaseUrl}/${f}` : null;
}

function bigImageOf(img) {
  if (!img?._sBaseUrl) return null;
  const f = img._sFile530 || img._sFile;
  return f ? `${img._sBaseUrl}/${f}` : null;
}

export function toCard(r) {
  const images = r?._aPreviewMedia?._aImages || [];
  return {
    id: r._idRow,
    name: r._sName || "Mod",
    author: r._aSubmitter?._sName || "",
    image: imageOf(images[0]),
    big: bigImageOf(images[0]),
    likes: r._nLikeCount || 0,
    views: r._nViewCount || 0,
    category: r._aRootCategory?._sName || r._aCategory?._sName || "",
    nsfw: Boolean(r._bHasContentRatings || r._sInitialVisibility === "warn"),
  };
}

function usable(r) {
  return (
    r &&
    r._sModelName === "Mod" &&
    !r._bIsTrashed &&
    !r._bIsWithheld &&
    !r._bIsDeleted
  );
}

/** Categoría "Mod Folders" de FNF (https://gamebanana.com/mods/cats/43771). */
export const MOD_FOLDERS_CAT = 43771;

/**
 * Subcategorías de Mod Folders (Psych, Base Game = V-Slice, Codename, Otros).
 * Se piden a GameBanana una vez (los números de categoría pueden cambiar).
 */
export const BASES = [
  { id: "all", label: "Todas", match: null },
  { id: "psych", label: "Psych y similares", match: /psych/i },
  { id: "vslice", label: "V-Slice", match: /base game|v-?slice/i },
  { id: "codename", label: "Codename", match: /codename/i },
  { id: "other", label: "Otras", match: /other|misc/i },
];

let subcats = null;
export async function modFolderSubcats() {
  if (subcats) return subcats;
  const urls = [
    `https://gamebanana.com/apiv11/Mod/Categories?_idCategoryRow=${MOD_FOLDERS_CAT}&_sSort=a_to_z&_bShowEmpty=true`,
    `https://gamebanana.com/apiv11/ModCategory/${MOD_FOLDERS_CAT}/Subcategories`,
  ];
  for (const url of urls) {
    try {
      const list = records(await getJson(url));
      const found = {};
      for (const c of list) {
        const name = String(c?._sName || "");
        const id = c?._idRow;
        if (!id || !name) continue;
        for (const b of BASES) if (b.match && b.match.test(name) && !found[b.id]) found[b.id] = id;
      }
      if (Object.keys(found).length) {
        subcats = found;
        return subcats;
      }
    } catch {
      /* se intenta la otra forma */
    }
  }
  subcats = {};
  return subcats;
}

/** ¿El mod parece de esa base? (por si GameBanana no dio las subcategorías) */
export function looksLike(base, card) {
  const t = `${card.name} ${card.category}`.toLowerCase();
  const vs = /v-?slice|vslice|base game|polymod/.test(t);
  if (base === "vslice") return vs;
  if (base === "psych") return /psych|p-?slice|nova/.test(t) || (!vs && !/codename/.test(t));
  if (base === "codename") return /codename/.test(t);
  return true;
}

/** Mods de una categoría. sort: Generic_Newest | Generic_MostLiked | Generic_LatestUpdated */
export async function category(page = 1, sort = "Generic_Newest", cat = MOD_FOLDERS_CAT) {
  const params = new URLSearchParams({
    _nPage: String(page),
    _nPerpage: "20",
    "_aFilters[Generic_Game]": String(GAME),
    "_aFilters[Generic_Category]": String(cat),
    _sSort: sort,
  });
  const url = `https://gamebanana.com/apiv11/Mod/Index?${params}`;
  return records(await getJson(url)).filter((r) => !r._sModelName || usable(r)).map(toCard);
}

/** Mods del inicio. sort: default (destacados), new, updated */
export async function feed(page = 1, sort = "default") {
  const url = `https://gamebanana.com/apiv12/Game/${GAME}/Subfeed?_sSort=${sort}&_nPage=${page}`;
  return records(await getJson(url)).filter(usable).map(toCard);
}

export async function search(query, page = 1) {
  const params = new URLSearchParams({
    _sModelName: "Mod",
    _sOrder: "best_match",
    _idGameRow: String(GAME),
    _sSearchString: query,
    _nPage: String(page),
    _nPerpage: "20",
  });
  const url = `https://gamebanana.com/apiv13/Util/Search/Results?${params}`;
  return records(await getJson(url)).filter(usable).map(toCard);
}

function htmlToText(html) {
  try {
    const doc = new DOMParser().parseFromString(String(html || ""), "text/html");
    doc.querySelectorAll("br").forEach((br) => br.replaceWith("\n"));
    doc.querySelectorAll("p, li, div, h1, h2, h3").forEach((el) => el.append("\n"));
    return (doc.body.textContent || "").replace(/\n{3,}/g, "\n\n").trim();
  } catch {
    return "";
  }
}

/** Ficha completa: descripción, imágenes y archivos (incluye MediaFire/Drive). */
export async function profile(id) {
  const d = await getJson(`https://gamebanana.com/apiv11/Mod/${id}/ProfilePage`);
  const files = (Array.isArray(d?._aFiles) ? d._aFiles : Object.values(d?._aFiles || {})).map((f) => ({
    id: f._idRow,
    name: f._sFile,
    size: f._nFilesize || 0,
    url: f._sDownloadUrl,
    description: f._sDescription || "",
    downloads: f._nDownloadCount || 0,
    external: false,
  }));

  const rawAlt = d?._aAlternateFileSources;
  const alt = Array.isArray(rawAlt) ? rawAlt : rawAlt?._sUrl || rawAlt?.url ? [rawAlt] : Object.values(rawAlt || {});
  for (const a of alt) {
    const url = a?._sUrl || a?.url;
    if (!url) continue;
    files.push({
      id: url,
      name: a._sDescription || a.description || hostLabel(url),
      size: 0,
      url,
      description: hostLabel(url),
      downloads: 0,
      external: true,
    });
  }

  return {
    id,
    name: d?._sName || "Mod",
    author: d?._aSubmitter?._sName || "",
    text: htmlToText(d?._sText),
    images: (d?._aPreviewMedia?._aImages || []).map(bigImageOf).filter(Boolean),
    category: d?._aCategory?._sName || d?._aRootCategory?._sName || "",
    likes: d?._nLikeCount || 0,
    views: d?._nViewCount || 0,
    url: d?._sProfileUrl || `https://gamebanana.com/mods/${id}`,
    updated: d?._tsDateUpdated || d?._tsDateModified || d?._tsDateAdded || 0,
    files,
  };
}

export function hostLabel(url) {
  try {
    const h = new URL(url).hostname.replace(/^www\./, "");
    if (h.includes("mediafire")) return "MediaFire";
    if (h.includes("drive.google") || h.includes("drive.usercontent")) return "Google Drive";
    if (h.includes("dropbox")) return "Dropbox";
    if (h.includes("gamebanana")) return "GameBanana";
    if (h.includes("github")) return "GitHub";
    return h;
  } catch {
    return "Enlace";
  }
}
