// Repositorios de GitHub: versiones (releases), archivos para descargar y código fuente.
import { api } from "./api.js";

const RESERVED = new Set(["settings", "orgs", "topics", "marketplace", "sponsors", "login", "notifications", "explore", "features", "about", "pricing", "search", "collections", "trending", "apps", "codespaces"]);

/** github.com/dueño/repo[/releases[/tag/v1]] → { owner, repo, tag } */
export function parseGithub(url) {
  let u;
  try {
    u = new URL(url);
  } catch {
    return null;
  }
  if (u.hostname.replace(/^www\./, "").toLowerCase() !== "github.com") return null;
  const parts = u.pathname.split("/").filter(Boolean);
  if (parts.length < 2 || RESERVED.has(parts[0].toLowerCase())) return null;
  if (parts[2] === "releases" && parts[3] === "download") return null; // es un archivo directo
  const repo = parts[1].replace(/\.git$/i, "");
  const tag = parts[2] === "releases" && parts[3] === "tag" && parts[4] ? decodeURIComponent(parts.slice(4).join("/")) : "";
  return { owner: parts[0], repo, tag };
}

async function gh(path) {
  const r = await api.httpText(`https://api.github.com${path}`);
  if (r.status === 404) throw new Error("El repositorio no existe o es privado.");
  if (r.status === 403 || r.status === 429) throw new Error("GitHub limitó las consultas por ahora. Intenta en unos minutos.");
  if (r.status >= 400) throw new Error(`GitHub respondió ${r.status}`);
  return JSON.parse(r.body);
}

export async function loadRepo(owner, repo, tag = "") {
  const info = await gh(`/repos/${owner}/${repo}`);
  let releases = [];
  try {
    releases = tag ? [await gh(`/repos/${owner}/${repo}/releases/tags/${encodeURIComponent(tag)}`)] : await gh(`/repos/${owner}/${repo}/releases?per_page=8`);
  } catch {
    releases = [];
  }
  return { info, releases: (releases || []).filter((r) => !r.draft) };
}

const FNF_WORDS = /\b(fnf|funkin|friday ?night|psych ?engine|codename|v-?slice|p-?slice|nova ?flare|polymod|js ?engine|week ?\d|chart|mod ?folder)\b/i;

/** ¿Parece algo de Friday Night Funkin'? */
export function looksFnf(info, releases = []) {
  const text = [info?.name, info?.full_name, info?.description, ...(info?.topics || []), ...releases.slice(0, 3).map((r) => `${r.name} ${(r.assets || []).map((a) => a.name).join(" ")}`)].join(" ");
  return FNF_WORDS.test(text) || /funkin|fnf/i.test(text);
}

/** Para qué sistema es un archivo, según su nombre. */
export function platformOf(name) {
  const n = String(name || "").toLowerCase();
  if (n.endsWith(".apk")) return { label: "Android", icon: "android", rank: 0, ok: true };
  if (/android|mobile/.test(n) && /\.(zip|7z|rar)$/.test(n)) return { label: "Android", icon: "android", rank: 1, ok: true };
  if (n.endsWith(".ipa")) return { label: "iOS", icon: "phone", rank: 5, ok: false };
  if (/\.(exe|msi)$/.test(n) || /windows|win64|win32/.test(n)) return { label: "Windows", icon: "cpu", rank: 4, ok: false };
  if (/\.dmg$/.test(n) || /mac|osx/.test(n)) return { label: "Mac", icon: "cpu", rank: 6, ok: false };
  if (/linux|\.appimage$|\.deb$/.test(n)) return { label: "Linux", icon: "cpu", rank: 6, ok: false };
  if (/\.(zip|7z|rar)$/.test(n)) return { label: "Comprimido", icon: "archive", rank: 2, ok: true };
  return { label: "Archivo", icon: "file", rank: 3, ok: true };
}

export function sourceZip(info) {
  const branch = info?.default_branch || "main";
  return {
    url: `https://codeload.github.com/${info.full_name}/zip/refs/heads/${encodeURIComponent(branch)}`,
    name: `${info.name}-${branch}.zip`,
  };
}
