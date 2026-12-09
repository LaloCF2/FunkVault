// Mudar la carpeta de FunkVault (descargas, papelera, respaldos, resultados…) a otra de las 5 ubicaciones.
import { listen } from "@tauri-apps/api/event";
import { api, log, save } from "./api.js";
import { app, setSetting, storageBase, STORAGE_LOCS } from "./store.svelte.js";
import { dl } from "./downloads.svelte.js";

const isTauri = typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;

/** Descargas que van a medias (sus archivos .part están en la carpeta y se romperían). */
export function busyDownloads() {
  return dl.jobs.filter((j) => ["queued", "running", "paused", "waiting"].includes(j.status));
}

/** Mueve todo a la ubicación `toId`. onProgress(hechos, total) mientras copia. */
export async function relocate(toId, onProgress = null) {
  const loc = STORAGE_LOCS.find((l) => l.id === toId);
  if (!loc) throw new Error("Ubicación no válida");
  const from = storageBase();
  const to = storageBase(toId);
  if (from === to) return { moved: 0 };
  if (busyDownloads().length) throw new Error("Tienes descargas a medias: termínalas o quítalas antes de mudar la carpeta.");
  if (!isTauri) {
    setSetting("storageLoc", toId);
    return { moved: 0 };
  }
  // Android solo deja crear las carpetas propias de la app (data, obb, media) a la app misma.
  if (loc.app) await api.native("appDirs");
  let un = null;
  if (onProgress) un = await listen("fv-move", (e) => onProgress(e.payload[0], e.payload[1]));
  try {
    const moved = await api.fvMoveDir(from, to);
    // Rutas guardadas que apuntaban a la carpeta vieja.
    dl.history = dl.history.map((h) => (h.path?.startsWith(from + "/") ? { ...h, path: to + h.path.slice(from.length) } : h));
    save("dlHistory", dl.history);
    setSetting("storageLoc", toId);
    log("info", `Carpeta de FunkVault movida: ${from} → ${to}`);
    return { moved, from, to };
  } finally {
    un?.();
  }
}

export { STORAGE_LOCS, storageBase, app };
