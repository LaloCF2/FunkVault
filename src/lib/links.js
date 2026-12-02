// Reconoce enlaces de GameBanana, MediaFire, Google Drive, Dropbox y directos,
// y los convierte en una URL de descarga real.
import { api } from "./api.js";
import { parseGithub } from "./github.js";

/** Saca la primera URL de un texto compartido ("Mira este mod: https://..."). */
export function extractUrl(text) {
  const m = String(text || "").match(/https?:\/\/[^\s"'<>]+/i);
  return m ? m[0].replace(/[).,;]+$/, "") : null;
}

export function classify(url) {
  let u;
  try {
    u = new URL(url);
  } catch {
    return { type: "invalid" };
  }
  const host = u.hostname.replace(/^www\./, "").toLowerCase();

  if (host === "gamebanana.com") {
    const mod = u.pathname.match(/\/mods\/(?:download\/)?(\d+)/i);
    if (mod) return { type: "gb-mod", id: Number(mod[1]) };
    const dl = u.pathname.match(/\/dl\/(\d+)/i);
    if (dl) return { type: "direct", url };
    return { type: "unsupported", reason: "Ese enlace de GameBanana no es de un mod." };
  }
  if (host.endsWith("gamebanana.com")) return { type: "direct", url };

  if (host.includes("mediafire.com")) {
    // Los servidores downloadNNNN.mediafire.com ya son el archivo.
    if (/^download\d*\./.test(host)) return { type: "direct", url };
    return { type: "mediafire", url: url.replace("://m.mediafire.com", "://www.mediafire.com"), folder: /\/folder\//i.test(u.pathname) };
  }

  if (host.includes("drive.google.com") || host.includes("drive.usercontent.google.com") || host.includes("docs.google.com")) {
    const id = driveId(url);
    if (!id) return { type: "unsupported", reason: "No encontré el ID del archivo de Drive (¿es una carpeta?)." };
    if (u.pathname.includes("/folders/")) return { type: "unsupported", reason: "Es una carpeta de Drive; comparte el archivo .zip directamente." };
    return { type: "drive", id };
  }

  if (host === "mega.nz" || host.endsWith("mega.co.nz") || host === "mega.io") {
    return { type: "browser", url, reason: "MEGA no deja descargar desde otras apps; se abre en el navegador." };
  }

  if (host === "github.com" && !/\/releases\/download\//i.test(u.pathname) && !/\.(zip|7z|rar|apk)$/i.test(u.pathname)) {
    const gh = parseGithub(url);
    if (gh) return { type: "github", ...gh };
    return { type: "browser", url, reason: "Es una página de GitHub; se abre en el navegador." };
  }

  if (host.includes("dropbox.com")) {
    u.searchParams.set("dl", "1");
    return { type: "direct", url: u.toString() };
  }

  return { type: "direct", url };
}

function driveId(url) {
  const m =
    url.match(/\/file\/d\/([a-zA-Z0-9_-]+)/i) ||
    url.match(/[?&]id=([a-zA-Z0-9_-]+)/i) ||
    url.match(/\/d\/([a-zA-Z0-9_-]+)/i);
  return m ? m[1] : null;
}

export function driveUrl(id) {
  return `https://drive.usercontent.google.com/download?id=${encodeURIComponent(id)}&export=download&confirm=t`;
}

/** Cuando Drive devuelve la página "no se pudo analizar en busca de virus", armamos el enlace del botón. */
export function driveFormUrl(id, html) {
  const action = html.match(/<form[^>]+action=["']([^"']+)["']/i);
  let actionUrl = action ? action[1].replaceAll("&amp;", "&") : "https://drive.usercontent.google.com/download";
  if (!actionUrl.startsWith("http")) {
    actionUrl = `https://drive.usercontent.google.com${actionUrl.startsWith("/") ? "" : "/"}${actionUrl}`;
  }
  const params = new URLSearchParams({ id, export: "download", confirm: "t" });
  const re = /<input[^>]+(?:name=["']([^"']+)["'][^>]+value=["']([^"']*)["']|value=["']([^"']*)["'][^>]+name=["']([^"']+)["'])/gi;
  let m;
  while ((m = re.exec(html)) !== null) {
    const name = m[1] || m[4];
    const value = m[2] || m[3] || "";
    if (name) params.set(name, value);
  }
  return `${actionUrl}${actionUrl.includes("?") ? "&" : "?"}${params}`;
}

export function driveError(html) {
  const l = html.toLowerCase();
  if (l.includes("quota") || l.includes("too many users")) return "Drive dice que este archivo superó su límite de descargas. Intenta más tarde.";
  if (l.includes("accounts.google.com") || l.includes("sign in")) return "El archivo de Drive es privado (pide iniciar sesión).";
  if (l.includes("not found") || l.includes("404")) return "El archivo de Drive ya no existe.";
  return null;
}

/** Nombre del archivo que viene en el enlace de MediaFire (…/file/<clave>/<nombre.zip>/file). */
export function mediafireName(url) {
  const m = String(url).match(/\/file(?:_premium)?\/[^/]+\/([^/?#]+\.[a-z0-9]{2,4})/i);
  if (!m) return null;
  let n = m[1];
  for (let i = 0; i < 2; i++) {
    try {
      n = decodeURIComponent(n);
    } catch {
      break;
    }
  }
  return n.replace(/\+/g, " ");
}

/** Busca el enlace real de descarga dentro de la página de MediaFire. */
export async function resolveMediafire(url) {
  const res = await api.httpText(url);
  if (res.status >= 400) throw new Error(`MediaFire respondió ${res.status}`);
  const html = String(res.body).replaceAll("&amp;", "&").replaceAll("\\/", "/");
  const lower = html.toLowerCase();
  if (lower.includes("invalid quickkey") || lower.includes("has been deleted") || lower.includes("file removed")) {
    throw new Error("El archivo de MediaFire fue borrado o el enlace no es válido.");
  }
  const patterns = [
    /id=["']downloadButton["'][^>]*href=["']([^"']+)["']/i,
    /href=["']([^"']+)["'][^>]*id=["']downloadButton["']/i,
    /aria-label=["']Download file["'][^>]*href=["']([^"']+)["']/i,
    /href=["'](https?:\/\/download\d*\.mediafire\.com\/[^"']+)["']/i,
    /(https?:\/\/(?:download\d*|d\d*)\.mediafire\.com\/[a-zA-Z0-9_-]+\/[a-zA-Z0-9_-]+\/[^"'\s<>\\]+)/i,
  ];
  for (const p of patterns) {
    const m = html.match(p);
    if (m && /^https?:\/\//i.test(m[1])) return m[1];
  }
  // Algunas páginas guardan el enlace en base64 (data-scrambled-url).
  const scrambled = html.match(/data-scrambled-url=["']([^"']+)["']/i);
  if (scrambled) {
    try {
      const decoded = atob(scrambled[1]);
      if (/^https?:\/\//i.test(decoded)) return decoded;
    } catch {
      /* nada */
    }
  }
  throw new Error("No encontré el botón de descarga en la página de MediaFire.");
}
