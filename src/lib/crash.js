// Ayuda cuando el juego se cierra: lee el registro de crasheo y busca al mod culpable
// apagando la mitad de los mods en cada ronda (búsqueda binaria).
import { api, load, save } from "./api.js";

/** Pantallas del juego en palabras de todos los días. */
const STATES = {
  freeplaystate: "en Freeplay",
  storymenustate: "en el Modo historia",
  playstate: "al jugar una canción",
  titlestate: "en la pantalla de título",
  mainmenustate: "en el menú principal",
  modsmenustate: "en el menú de mods",
  optionsstate: "en Opciones",
  chartingstate: "en el editor de charts",
  loadingstate: "en la pantalla de carga",
  creditsstate: "en Créditos",
  pausesubstate: "en la pausa",
  gameoversubstate: "en el Game Over",
  achievementsmenustate: "en Logros",
};

/** Traduce el error más común a algo que se entienda. */
function hintFor(err) {
  const e = err.toLowerCase();
  if (e.includes("null object reference") || e.includes("null access")) return "El juego buscó algo que no existe: casi siempre un archivo que falta o un nombre mal escrito (mayúsculas, espacios).";
  if (e.includes("could not find") || e.includes("not found") || e.includes("no such file") || e.includes("filenotfound")) return "Falta un archivo que el mod pide.";
  if (e.includes("invalid json") || e.includes("unexpected") || e.includes("parse")) return "Un JSON o script tiene un error de escritura.";
  if (e.includes("out of memory") || e.includes("memory")) return "Se quedó sin memoria: el mod es muy pesado para este celular (imágenes grandes o muchos sprites).";
  if (e.includes("shader") || e.includes("glsl")) return "Un shader no compila en este celular.";
  if (e.includes("video") || e.includes("vlc") || e.includes("mp4")) return "Falló un video: formato o códec que el celular no lee.";
  return "";
}

// Rutas que empiezan en una carpeta conocida (los nombres de mods pueden traer espacios).
const FILE_RE = /((?:mods\/[^/\n'"\]]+\/|assets\/(?:shared\/|preload\/)?)?(?:images|sounds|music|data|songs|characters|stages|scripts|shaders|videos|weeks|fonts|custom_events|custom_notetypes|portraits)\/[^\n'"\]]*?\.(?:png|xml|json|ogg|lua|hx|hxs|txt|frag|vert|mp4|webm|ttf|otf))/gi;
const MOD_RE = /mods\/([^/\n'"\]]+)\//gi;

/** Lee un registro y saca: error, pantalla, archivos y mods que menciona. */
export function analyzeLog(text) {
  const lines = String(text || "").split(/\r?\n/);
  const pick = (re) => lines.find((l) => re.test(l) && l.trim().length > 4);
  const errLine =
    pick(/uncaught|exception/i) ||
    pick(/error:|null object|null access/i) ||
    pick(/could not|not found|invalid|crash|failed/i) ||
    lines.find((l) => l.trim()) ||
    "";
  const lower = text.toLowerCase();
  let where = "";
  for (const [k, v] of Object.entries(STATES)) {
    if (lower.includes(k)) {
      where = v;
      // PlayState aparece en casi todo; si hay otro más específico, gana ese.
      if (k !== "playstate") break;
    }
  }
  // Las líneas "Called from …" son del código del motor, no archivos del mod.
  const body = lines.filter((l) => !/^\s*called from/i.test(l)).join("\n").replace(/\\/g, "/");
  const files = new Set();
  for (const m of body.matchAll(FILE_RE)) {
    const f = m[1].trim();
    if (f.length > 180) continue;
    files.add(f);
  }
  const mods = new Set();
  for (const m of body.matchAll(MOD_RE)) mods.add(m[1].trim());
  return {
    error: errLine.trim().slice(0, 240),
    hint: hintFor(errLine + " " + text.slice(0, 3000)),
    where,
    files: [...files].slice(0, 20),
    mods: [...mods].slice(0, 10),
  };
}

/** Ruta del archivo dentro de su mod: { mod, rel } (si el registro lo dice). */
export function splitModPath(f) {
  const m = f.match(/(?:^|\/)mods\/([^/]+)\/(.+)$/i);
  if (m) return { mod: m[1], rel: m[2] };
  let rel = f.replace(/^.*?assets\/(?:shared\/|preload\/)?/i, "");
  return { mod: "", rel };
}

// ---------- Búsqueda del culpable ----------

const key = (enginePath) => `crashHunt:${enginePath}`;

export function getHunt(enginePath) {
  return load(key(enginePath), null);
}

export function saveHunt(enginePath, h) {
  save(key(enginePath), h);
}

export function clearHunt(enginePath) {
  save(key(enginePath), null);
}

/** Primera ronda: todos apagados (para saber si es por un mod o no). */
export function startHunt(enginePath, folder, enabledIds, where) {
  const h = {
    folder,
    original: [...enabledIds],
    candidates: [...enabledIds],
    where,
    round: 0,
    phase: "zero", // zero → con todo apagado | half → probando la mitad | done
    testing: [],
    started: Date.now(),
  };
  h.testing = [];
  saveHunt(enginePath, h);
  return h;
}

/** Rondas que faltan (aprox.). */
export function roundsLeft(h) {
  return Math.max(1, Math.ceil(Math.log2(Math.max(2, h.candidates.length))));
}

/** Prepara la siguiente ronda: prende la primera mitad de los sospechosos. */
export function nextHalf(h) {
  const half = Math.ceil(h.candidates.length / 2);
  h.testing = h.candidates.slice(0, half);
  h.phase = "half";
  h.round += 1;
  return h;
}

/**
 * Lo que respondió el usuario: ¿se cerró el juego?
 * Devuelve la sesión actualizada (phase "done" con `culprit`, o "notmod").
 */
export function answer(h, crashed) {
  if (h.phase === "zero") {
    if (crashed) {
      h.phase = "notmod";
      return h;
    }
    if (h.candidates.length === 1) {
      h.phase = "done";
      h.culprit = h.candidates[0];
      return h;
    }
    return nextHalf(h);
  }
  h.candidates = crashed ? h.testing : h.candidates.filter((c) => !h.testing.includes(c));
  if (h.candidates.length <= 1) {
    h.phase = "done";
    h.culprit = h.candidates[0] || "";
    return h;
  }
  return nextHalf(h);
}

/** Aplica qué mods quedan prendidos en esta ronda. */
export async function applyRound(enginePath, h) {
  const on = h.phase === "zero" ? [] : h.testing;
  return api.applyProfile(enginePath, h.folder, on);
}

/** Regresa los mods como estaban antes de empezar. */
export async function restoreHunt(enginePath, h, without = "") {
  const on = h.original.filter((id) => id !== without);
  await api.applyProfile(enginePath, h.folder, on);
  clearHunt(enginePath);
}

// ---------- Probar solo un mod ----------

export function getSolo() {
  return load("soloTest", null);
}

export async function startSolo(enginePath, folder, enabledIds, mod) {
  save("soloTest", { engine: enginePath, folder, original: [...enabledIds], mod: mod.id, title: mod.title, at: Date.now() });
  await api.applyProfile(enginePath, folder, [mod.id]);
}

export async function endSolo() {
  const s = getSolo();
  if (!s) return null;
  await api.applyProfile(s.engine, s.folder, s.original);
  save("soloTest", null);
  return s;
}
