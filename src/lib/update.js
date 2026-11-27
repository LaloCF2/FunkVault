// Busca versiones nuevas de FunkVault en GitHub Releases.
import { api, log, errorText } from "./api.js";
import { UPDATE_REPO } from "./config.js";

/** Compara "1.2.10" con "1.2.9": >0 si a es más nueva. */
export function compareVersions(a, b) {
  const pa = String(a || "").replace(/^v/i, "").split(/[.-]/).map((x) => parseInt(x, 10) || 0);
  const pb = String(b || "").replace(/^v/i, "").split(/[.-]/).map((x) => parseInt(x, 10) || 0);
  for (let i = 0; i < Math.max(pa.length, pb.length); i++) {
    const d = (pa[i] || 0) - (pb[i] || 0);
    if (d) return d;
  }
  return 0;
}

/**
 * Devuelve { version, notes, url, apk, newer } o lanza error.
 * `apk` es el enlace directo del .apk (si la versión lo trae).
 */
export async function checkUpdate(current) {
  const res = await api.httpText(`https://api.github.com/repos/${UPDATE_REPO}/releases/latest`);
  if (res.status === 404) return { newer: false, none: true };
  if (res.status >= 400) throw new Error(`GitHub respondió ${res.status}`);
  let data;
  try {
    data = JSON.parse(res.body);
  } catch (e) {
    throw new Error("Respuesta de GitHub no válida");
  }
  const version = String(data.tag_name || "").replace(/^v/i, "");
  const asset = (data.assets || []).find((a) => /\.apk$/i.test(a.name || ""));
  const info = {
    version,
    notes: String(data.body || ""),
    url: data.html_url || `https://github.com/${UPDATE_REPO}/releases`,
    apk: asset?.browser_download_url || "",
    apkName: asset?.name || `FunkVault-v${version}.apk`,
    newer: compareVersions(version, current) > 0,
  };
  log("info", `Actualizaciones: última ${version || "?"}, instalada ${current}`);
  return info;
}

export function safeCheck(current) {
  return checkUpdate(current).catch((e) => {
    log("info", "No se pudo revisar actualizaciones: " + errorText(e));
    return null;
  });
}
