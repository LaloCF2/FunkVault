// Ficha de texto de un mod (modo creador) para pegar en Telegram, YouTube o la página.
import { formatBytes } from "./api.js";

export function buildFicha({ title, folder, engineName, baseVersion, fnfVersion, audit, creator, description }) {
  const lines = [];
  lines.push(`Friday Night Funkin' - ${title}`);
  if (engineName) lines.push(`Port para ${engineName}${baseVersion ? " " + baseVersion : ""}`);
  lines.push("");
  if (engineName) lines.push(`▸ Motor compatible: ${engineName}${baseVersion ? " " + baseVersion : ""}`);
  if (fnfVersion) lines.push(`▸ Versión de FNF: ${fnfVersion}`);
  if (audit) {
    lines.push(`▸ Peso: ${formatBytes(audit.size)} (${audit.files} archivos)`);
    const extra = [];
    if (audit.songs) extra.push(`${audit.songs} canciones`);
    if (audit.weeks) extra.push(`${audit.weeks} semanas`);
    if (extra.length) lines.push(`▸ Contenido: ${extra.join(" · ")}`);
    if (audit.videos) lines.push(`▸ Videos: ${audit.videos} (${formatBytes(audit.videos_size)})`);
    if (audit.shaders) lines.push(`▸ Shaders: ${audit.shaders}`);
  }
  lines.push(`▸ Carpeta: ${folder}`);
  if (creator) lines.push(`▸ Port por: ${creator}`);
  lines.push(`▸ Fecha: ${new Date().toLocaleDateString("es-MX")}`);
  if (description) {
    lines.push("");
    lines.push(description.trim());
  }
  lines.push("");
  lines.push("Instálalo con FunkVault: abre el .zip con la app y elige tu motor.");
  return lines.join("\n");
}
