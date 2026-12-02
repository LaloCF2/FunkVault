// De dónde vino cada descarga (ficha de LaloCF Ports o GameBanana).
// Se guarda en el mod al instalarlo, para avisar cuando salga una versión nueva.
import { load, save } from "./api.js";

const byJob = new Map();

export function rememberJob(jobId, origin) {
  if (jobId && origin) byJob.set(jobId, origin);
}

/** Cuando la descarga termina, se liga el archivo con su origen. */
export function jobFinished(jobId, path) {
  const o = byJob.get(jobId);
  if (!o || !path) return;
  byJob.delete(jobId);
  const map = load("origins", {});
  map[path] = { ...o, at: Date.now() };
  // Solo los últimos 200.
  const keys = Object.keys(map).sort((a, b) => (map[b].at || 0) - (map[a].at || 0));
  for (const k of keys.slice(200)) delete map[k];
  save("origins", map);
}

export function originFor(path) {
  if (!path) return null;
  return load("origins", {})[path] || null;
}
