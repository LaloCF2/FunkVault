// Cola de descargas (la hace Android en segundo plano) y biblioteca de archivos descargados.
import { api, log, errorText, isTauri, load, save } from "./api.js";
import { app, dirs, toast } from "./store.svelte.js";
import { classify, extractUrl, driveUrl, resolveMediafire } from "./links.js";
import { profile } from "./gamebanana.js";
import { openLayer } from "./nav.js";
import { shareId } from "./lalocf.js";

export const dl = $state({
  jobs: [],
  library: [],
  libLoading: false,
  notifAsked: load("notifAsked", false),
});

let timer = null;
const lastStatus = new Map();

export function activeJobs() {
  return dl.jobs.filter((j) => j.status === "queued" || j.status === "running");
}

export async function refreshJobs() {
  if (!isTauri) return;
  clearTimeout(timer);
  try {
    const r = await api.native("downloadStatus");
    dl.jobs = r?.jobs || [];
  } catch {
    /* sin servicio todavía */
  }
  let finished = false;
  for (const j of dl.jobs) {
    const prev = lastStatus.get(j.id);
    if (prev && prev !== j.status) {
      if (j.status === "done") {
        finished = true;
        log("info", `Descarga terminada: ${j.name}`);
        toast(`Descarga lista: ${j.title}`, "ok", { label: "Instalar", run: () => openFromLibrary(j.path, j.name) });
      } else if (j.status === "error") {
        log("error", `Descarga falló (${j.title}): ${j.error}`);
        toast(`Falló: ${j.title}`, "error");
      }
    }
    lastStatus.set(j.id, j.status);
  }
  if (finished) refreshLibrary();
  if (activeJobs().length) timer = setTimeout(refreshJobs, 800);
}

export async function refreshLibrary() {
  if (!app.root) return;
  dl.libLoading = true;
  try {
    dl.library = (await api.listDownloads(dirs().downloads)) || [];
  } catch (e) {
    log("error", "Biblioteca: " + errorText(e));
  }
  dl.libLoading = false;
}

async function askNotifications() {
  if (dl.notifAsked) return;
  dl.notifAsked = true;
  save("notifAsked", true);
  await api.native("requestNotifications").catch(() => {});
}

/** Agrega una URL directa a la cola. */
export async function enqueue(url, title, fileName = null) {
  await askNotifications();
  const id = "dl-" + Date.now() + "-" + Math.floor(Math.random() * 1000);
  try {
    await api.native("enqueueDownload", { id, url, fileName, title, destDir: dirs().downloads });
    lastStatus.set(id, "queued");
    log("info", `En cola: ${title} (${url})`);
    const n = activeJobs().length;
    toast(n ? `Agregado a la cola: ${title}` : `Descargando: ${title}`);
    refreshJobs();
    return id;
  } catch (e) {
    toast(errorText(e), "error");
    return null;
  }
}

/** Convierte un enlace (GameBanana, MediaFire, Drive...) en descarga. */
export async function downloadLink(text, title = "") {
  const url = extractUrl(text);
  if (!url) {
    toast("No encontré un enlace válido", "error");
    return false;
  }
  const sid = shareId(url);
  if (sid !== null) {
    if (sid) openLayer({ layer: "ports", id: sid });
    else toast("Ese enlace es de LaloCF Ports: búscalo en Explorar");
    return true;
  }
  const c = classify(url);
  try {
    if (c.type === "github") {
      openLayer({ layer: "github", owner: c.owner, repo: c.repo, tag: c.tag || "" });
      return true;
    }
    if (c.type === "browser") {
      toast(c.reason);
      await api.openUrl(c.url);
      return true;
    }
    if (c.type === "invalid") throw new Error("El enlace no es válido.");
    if (c.type === "unsupported") throw new Error(c.reason);
    if (c.type === "gb-mod") {
      const p = await profile(c.id);
      if (p.files.length === 1) return downloadFile(p.files[0], p.name);
      // Varios archivos: mostramos la ficha para elegir.
      openLayer({ layer: "gbmod", id: c.id });
      return true;
    }
    if (c.type === "mediafire") {
      toast("Buscando el archivo en MediaFire…");
      const direct = await resolveMediafire(c.url);
      return !!(await enqueue(direct, title || "MediaFire"));
    }
    if (c.type === "drive") return !!(await enqueue(driveUrl(c.id), title || "Google Drive"));
    return !!(await enqueue(c.url, title || decodeURIComponent(url.split("/").pop().split("?")[0]) || "Descarga"));
  } catch (e) {
    log("error", `Enlace (${url}): ${errorText(e)}`);
    toast(errorText(e), "error");
    return false;
  }
}

/** Archivo de la ficha de GameBanana (o enlace externo de la ficha). */
export async function downloadFile(file, modName) {
  if (file.external) return downloadLink(file.url, modName);
  return !!(await enqueue(file.url, modName || file.name, file.name));
}

export async function cancelJob(id) {
  await api.native("cancelDownload", { id }).catch(() => {});
  refreshJobs();
}

export async function clearFinished() {
  await api.native("clearFinishedDownloads").catch(() => {});
  refreshJobs();
}

// Se asigna desde la página (abre el flujo de instalación).
let opener = (path, name) => {};
export function setOpener(fn) {
  opener = fn;
}
export function openFromLibrary(path, name) {
  opener(path, name);
}
