// Ajusta un ícono (PNG o ICO) al tamaño que usan las bases para pack.png (150×150).
export const PACK_SIZE = 150;

/** @returns {Promise<string>} PNG en base64 (sin "data:") */
export async function makePackIcon(b64, entryName = "") {
  const mime = /\.ico$/i.test(entryName) ? "image/x-icon" : "image/png";
  const img = new Image();
  img.src = `data:${mime};base64,${b64}`;
  await img.decode();
  const canvas = document.createElement("canvas");
  canvas.width = PACK_SIZE;
  canvas.height = PACK_SIZE;
  const ctx = canvas.getContext("2d");
  ctx.imageSmoothingEnabled = true;
  ctx.imageSmoothingQuality = "high";
  const scale = Math.min(PACK_SIZE / img.naturalWidth, PACK_SIZE / img.naturalHeight);
  const w = Math.round(img.naturalWidth * scale);
  const h = Math.round(img.naturalHeight * scale);
  ctx.drawImage(img, Math.floor((PACK_SIZE - w) / 2), Math.floor((PACK_SIZE - h) / 2), w, h);
  return canvas.toDataURL("image/png").split(",")[1];
}
