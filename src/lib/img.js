// Imágenes más ligeras: las portadas grandes de la página se piden ya achicadas
// a un servicio de imágenes (wsrv.nl, rápido y gratis). Si falla, se carga la original.

const SKIP = /(^data:|^blob:|images\.gamebanana\.com|wsrv\.nl|\.svg(\?|#|$)|\.gif(\?|#|$))/i;

/** Enlace de la imagen achicada a `w` píxeles de ancho (no la agranda si ya es chica). */
export function thumb(url, w = 480) {
  if (!url || typeof url !== "string") return "";
  if (!/^https?:\/\//i.test(url) || SKIP.test(url)) return url;
  return `https://wsrv.nl/?url=${encodeURIComponent(url)}&w=${w}&we&output=webp&q=76`;
}

/** Para onerror: si la achicada falla, se usa la original (una sola vez). */
export function fallback(e) {
  const el = e.currentTarget;
  const orig = el?.dataset?.orig;
  if (orig && el.getAttribute("src") !== orig) el.setAttribute("src", orig);
}
