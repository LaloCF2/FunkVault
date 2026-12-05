// Apariencia de las tarjetas de motores: color y tipo de fondo (cada motor el suyo).

/** Colores rápidos (además del color propio y los del ícono). */
export const SWATCHES = [
  "#c084fc", "#b388ff", "#7c5cff", "#2ee6ff", "#12fa05", "#4ade80",
  "#facc15", "#ff9f43", "#ff6b7a", "#f9393f", "#ff5fb0", "#e2e8f0",
];

/** Tipos de fondo. `two` = usa un segundo color, `angle` = se puede girar. */
export const BACKGROUNDS = [
  { id: "aurora", label: "Aurora", hint: "El de siempre: brillo y el ícono difuminado" },
  { id: "gradient", label: "Degradado", hint: "Dos colores", two: true, angle: true },
  { id: "solid", label: "Sólido", hint: "Un solo color" },
  { id: "glass", label: "Cristal", hint: "Transparente con brillo" },
  { id: "mesh", label: "Malla", hint: "Manchas de color suaves", two: true },
  { id: "neon", label: "Neón", hint: "Oscuro con borde que brilla" },
  { id: "stripes", label: "Rayas", hint: "Patrón diagonal", two: true, angle: true },
  { id: "icon", label: "Ícono", hint: "El ícono del juego de fondo" },
];

export const DEFAULT_LOOK = { bg: "aurora", color: "", color2: "", intensity: 60, angle: 135 };

export function normLook(l) {
  return { ...DEFAULT_LOOK, ...(l || {}) };
}

export function hexToRgb(hex) {
  const m = /^#?([0-9a-f]{3}|[0-9a-f]{6})$/i.exec(String(hex || "").trim());
  if (!m) return [179, 136, 255];
  let h = m[1];
  if (h.length === 3) h = h.split("").map((c) => c + c).join("");
  const n = parseInt(h, 16);
  return [(n >> 16) & 255, (n >> 8) & 255, n & 255];
}

export function rgba(hex, a) {
  const [r, g, b] = hexToRgb(hex);
  return `rgba(${r},${g},${b},${a})`;
}

const toHex = (r, g, b) => "#" + [r, g, b].map((v) => Math.round(v).toString(16).padStart(2, "0")).join("");

/** ¿El texto encima debe ser oscuro? (fondo sólido muy claro) */
export function isLight(hex) {
  const [r, g, b] = hexToRgb(hex);
  return 0.2126 * r + 0.7152 * g + 0.0722 * b > 170;
}

/** Segundo color automático: el mismo girado en el círculo de color. */
export function shiftHue(hex, deg = 45) {
  let [r, g, b] = hexToRgb(hex).map((v) => v / 255);
  const max = Math.max(r, g, b);
  const min = Math.min(r, g, b);
  let h = 0;
  const l = (max + min) / 2;
  const d = max - min;
  const s = d === 0 ? 0 : d / (1 - Math.abs(2 * l - 1));
  if (d) {
    if (max === r) h = ((g - b) / d) % 6;
    else if (max === g) h = (b - r) / d + 2;
    else h = (r - g) / d + 4;
  }
  h = (h * 60 + deg + 360) % 360;
  const c = (1 - Math.abs(2 * l - 1)) * s;
  const x = c * (1 - Math.abs(((h / 60) % 2) - 1));
  const m = l - c / 2;
  const [rr, gg, bb] = h < 60 ? [c, x, 0] : h < 120 ? [x, c, 0] : h < 180 ? [0, c, x] : h < 240 ? [0, x, c] : h < 300 ? [x, 0, c] : [c, 0, x];
  return toHex((rr + m) * 255, (gg + m) * 255, (bb + m) * 255);
}

const iconCache = new Map();

/**
 * Colores principales de una imagen (el ícono del juego). Devuelve hasta 5, del más vivo al menos.
 * Se ignoran grises, negros y blancos para que salgan colores con "personalidad".
 */
export function colorsFromImage(src) {
  if (!src || typeof document === "undefined") return Promise.resolve([]);
  if (iconCache.has(src)) return Promise.resolve(iconCache.get(src));
  return new Promise((resolve) => {
    const img = new Image();
    img.onload = () => {
      try {
        const size = 48;
        const c = document.createElement("canvas");
        c.width = c.height = size;
        const ctx = c.getContext("2d", { willReadFrequently: true });
        ctx.drawImage(img, 0, 0, size, size);
        const data = ctx.getImageData(0, 0, size, size).data;
        const buckets = new Map();
        for (let i = 0; i < data.length; i += 4) {
          const [r, g, b, a] = [data[i], data[i + 1], data[i + 2], data[i + 3]];
          if (a < 160) continue;
          const max = Math.max(r, g, b);
          const min = Math.min(r, g, b);
          const sat = max ? (max - min) / max : 0;
          if (max < 40 || (sat < 0.18 && max > 60)) continue;
          const key = `${r >> 5},${g >> 5},${b >> 5}`;
          const e = buckets.get(key) || { n: 0, r: 0, g: 0, b: 0, sat: 0 };
          e.n++;
          e.r += r;
          e.g += g;
          e.b += b;
          e.sat += sat;
          buckets.set(key, e);
        }
        const list = [...buckets.values()]
          .map((e) => ({ hex: toHex(e.r / e.n, e.g / e.n, e.b / e.n), score: e.n * (0.4 + e.sat / e.n) }))
          .sort((a, b) => b.score - a.score);
        const out = [];
        for (const it of list) {
          const [r, g, b] = hexToRgb(it.hex);
          // Que no salgan dos casi iguales.
          if (out.some((h) => {
            const [r2, g2, b2] = hexToRgb(h);
            return Math.abs(r - r2) + Math.abs(g - g2) + Math.abs(b - b2) < 70;
          })) continue;
          out.push(it.hex);
          if (out.length >= 5) break;
        }
        iconCache.set(src, out);
        resolve(out);
      } catch {
        resolve([]);
      }
    };
    img.onerror = () => resolve([]);
    img.src = src;
  });
}

/**
 * Variables CSS para pintar el fondo de una tarjeta.
 * @param look  apariencia guardada
 * @param base  color del motor (si el usuario no eligió uno)
 */
export function lookVars(look, base) {
  const l = normLook(look);
  const c = l.color || base;
  const c2 = l.color2 || shiftHue(c, 50);
  const k = Math.max(0, Math.min(100, Number(l.intensity) || 0)) / 100;
  return {
    c,
    c2,
    vars: [
      `--c:${c}`,
      `--c2:${c2}`,
      `--g:${rgba(c, 0.38)}`,
      `--k:${k.toFixed(2)}`,
      `--ang:${Number(l.angle) || 135}deg`,
      `--ca:${rgba(c, 0.15 + k * 0.55)}`,
      `--c2a:${rgba(c2, 0.12 + k * 0.5)}`,
      `--solid:${rgba(c, 0.18 + k * 0.82)}`,
    ].join(";"),
    ink: l.bg === "solid" && k > 0.75 && isLight(c) ? "dark" : "light",
  };
}
