// Cola de descargas (la hace Android en segundo plano) y biblioteca de archivos descargados.
import { api, log, errorText, isTauri, load, save } from "./api.js";
import { app, dirs, toast } from "./store.svelte.js";
import { classify, extractUrl, driveUrl, mediafireName } from "./links.js";
import { profile } from "./gamebanana.js";
import { openLayer } from "./nav.js";
import { shareId } from "./lalocf.js";
import { rememberJob, jobFinished } from "./origins.js";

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

/** Progreso total de lo que se está bajando (0..1) o null si no se sabe. */
export function totalProgress() {
  const run = dl.jobs.filter((j) => j.status === "running" && j.total > 0);
  if (!run.length) return null;
  const done = run.reduce((n, j) => n + j.done, 0);
  const total = run.reduce((n, j) => n + j.total, 0);
  return total ? done / total : null;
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
        jobFinished(j.id, j.path);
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
  if (activeJobs().length) timer = setTimeout(refreshJobs, 700);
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
export async function enqueue(url, title, fileName = null, origin = null) {
  await askNotifications();
  const id = "dl-" + Date.now() + "-" + Math.floor(Math.random() * 1000);
  rememberJob(id, origin);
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
export async function downloadLink(text, title = "", origin = null) {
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
      if (p.files.length === 1) return downloadFile(p.files[0], p.name, { type: "gb", id: c.id, title: p.name, stamp: p.updated });
      // Varios archivos: mostramos la ficha para elegir.
      openLayer({ layer: "gbmod", id: c.id });
      return true;
    }
    if (c.type === "mediafire") {
      // El servicio de descargas abre la página, saca el enlace real (con cookies) y baja el archivo.
      if (c.folder) throw new Error("Es una carpeta de MediaFire; comparte el archivo directamente.");
      return !!(await enqueue(c.url, title || mediafireName(c.url) || "MediaFire", mediafireName(c.url), origin));
    }
    if (c.type === "drive") return !!(await enqueue(driveUrl(c.id), title || "Google Drive", null, origin));
    return !!(await enqueue(c.url, title || safeName(url) || "Descarga", null, origin));
  } catch (e) {
    log("error", `Enlace (${url}): ${errorText(e)}`);
    toast(errorText(e), "error");
    return false;
  }
}

function safeName(url) {
  try {
    return decodeURIComponent(url.split("/").pop().split("?")[0]);
  } catch {
    return url.split("/").pop().split("?")[0];
  }
}

/** Archivo de la ficha de GameBanana (o enlace externo de la ficha). */
export async function downloadFile(file, modName, origin = null) {
  if (file.external) return downloadLink(file.url, modName, origin);
  return !!(await enqueue(file.url, modName || file.name, file.name, origin));
}

/** La descarga activa (o en cola) que corresponde a un título, para mostrar su progreso. */
export function jobFor(title) {
  if (!title) return null;
  return dl.jobs.find((j) => (j.status === "running" || j.status === "queued" || j.status === "paused") && j.title === title) || null;
}

export async function cancelJob(id) {
  await api.native("cancelDownload", { id }).catch(() => {});
  refreshJobs();
}

export async function pauseJob(id) {
  await api.native("pauseDownload", { id }).catch(() => {});
  refreshJobs();
}

/** Reanudar una pausada o reintentar una que falló (sigue donde se quedó si se puede). */
export async function resumeJob(id) {
  await api.native("resumeDownload", { id }).catch(() => {});
  lastStatus.set(id, "queued");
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
