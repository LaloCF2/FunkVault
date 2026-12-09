// Cola de descargas (la hace Android en segundo plano) y biblioteca de archivos descargados.
import { api, log, errorText, isTauri, load, save } from "./api.js";
import { app, dirs, toast } from "./store.svelte.js";
import { classify, extractUrl, driveUrl, mediafireName } from "./links.js";
import { profile } from "./gamebanana.js";
import { openLayer } from "./nav.js";
import { shareId } from "./lalocf.js";
import { rememberJob, jobFinished } from "./origins.js";
import { preferEngine } from "./importer.svelte.js";

export const dl = $state({
  // Descargas de mods terminadas que esperan respuesta: «¿Lo instalo en una base?»
  ask: [],
  jobs: [],
  history: load("dlHistory", []),
  library: [],
  libLoading: false,
  notifAsked: load("notifAsked", false),
  // Pregunta "¿Bajar con datos?" que se muestra en pantalla: { title, size, resolve }
  dataAsk: null,
});

// Si en esta sesión ya dijo "con datos" o "esperar Wi-Fi" con "no volver a preguntar".
let dataChoice = null;

/**
 * Si estás con datos móviles, pregunta qué hacer. Con Wi-Fi no pregunta nada.
 * Devuelve "now" | "wifi" | "cancel".
 */
async function askData(title, size) {
  if (!isTauri || !app.settings.dataWarn) return "now";
  const net = await api.native("netInfo").catch(() => null);
  if (!net || !net.metered || net.wifi) return "now";
  if (dataChoice) return dataChoice;
  return new Promise((resolve) => {
    dl.dataAsk = {
      title,
      size: size || 0,
      resolve: (choice, remember) => {
        dl.dataAsk = null;
        if (remember && choice !== "cancel") dataChoice = choice;
        resolve(choice);
      },
    };
  });
}

let timer = null;
const lastStatus = new Map();

export function activeJobs() {
  return dl.jobs.filter((j) => j.status === "queued" || j.status === "running" || j.status === "waiting");
}

/** Progreso total de lo que se está bajando (0..1) o null si no se sabe. */
export function totalProgress() {
  const run = dl.jobs.filter((j) => j.status === "running" && j.total > 0);
  if (!run.length) return null;
  const done = run.reduce((n, j) => n + j.done, 0);
  const total = run.reduce((n, j) => n + j.total, 0);
  return total ? done / total : null;
}

const MOD_ARCHIVE = /\.(zip|7z|rar)$/i;

/** Respuesta a «¿Lo instalo?»: con base = abre la instalación con esa base elegida; sin base = ahora no. */
export function answerAsk(item, enginePath = null) {
  dl.ask = dl.ask.filter((a) => a.id !== item.id);
  if (!enginePath) {
    toast(`Queda en Descargas: ${item.title}`, "ok", { label: "Instalar", run: () => openFromLibrary(item.path, item.name) });
    return;
  }
  preferEngine(enginePath);
  openFromLibrary(item.path, item.name);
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
        addHistory(j);
        log("info", `Descarga terminada: ${j.name}`);
        if (app.settings.askInstall && MOD_ARCHIVE.test(j.name || j.path || "")) {
          if (!dl.ask.some((a) => a.id === j.id)) dl.ask = [...dl.ask, { id: j.id, title: j.title, name: j.name, path: j.path }];
        } else {
          toast(`Descarga lista: ${j.title}`, "ok", { label: "Instalar", run: () => openFromLibrary(j.path, j.name) });
        }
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

/**
 * Agrega una URL directa a la cola.
 * extra: { size, cookie, userAgent, referer } (lo que se sepa)
 */
export async function enqueue(url, title, fileName = null, origin = null, extra = {}) {
  const choice = await askData(title, extra.size);
  if (choice === "cancel") return null;
  await askNotifications();
  const id = "dl-" + Date.now() + "-" + Math.floor(Math.random() * 1000);
  rememberJob(id, origin);
  try {
    await api.native("enqueueDownload", {
      id,
      url,
      fileName,
      title,
      destDir: dirs().downloads,
      cookie: extra.cookie || null,
      userAgent: extra.userAgent || null,
      referer: extra.referer || null,
      wifiOnly: choice === "wifi",
    });
    lastStatus.set(id, "queued");
    log("info", `En cola: ${title} (${url})${choice === "wifi" ? " · esperando Wi-Fi" : ""}`);
    const n = activeJobs().length;
    if (choice === "wifi") toast(`Se baja cuando tengas Wi-Fi: ${title}`);
    else toast(n ? `Agregado a la cola: ${title}` : `Descargando: ${title}`);
    refreshJobs();
    return id;
  } catch (e) {
    toast(errorText(e), "error");
    return null;
  }
}

/** Convierte un enlace (GameBanana, MediaFire, Drive...) en descarga. */
export async function downloadLink(text, title = "", origin = null, extraSize = 0) {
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
      if (c.folder) throw new Error("Es una carpeta de MediaFire; comparte el archivo directamente.");
      const name = mediafireName(c.url);
      // 1) Navegador invisible: abre la página como tú y toma el enlace del botón (con sus cookies).
      // 2) Si falla, el servicio de descargas lo intenta solo leyendo la página.
      toast("Abriendo MediaFire…");
      const web = isTauri ? await api.native("resolveWeb", { url: c.url }).catch((e) => ({ error: errorText(e) })) : null;
      if (web?.url) {
        log("info", `MediaFire resuelto: ${web.url.slice(0, 80)}…`);
        return !!(await enqueue(web.url, title || name || "MediaFire", name, origin, {
          cookie: web.cookie,
          userAgent: web.userAgent,
          referer: web.referer || c.url,
          size: extraSize,
        }));
      }
      if (web?.error && /borrado|bloque/i.test(web.error)) throw new Error(web.error);
      if (web?.error) log("info", `MediaFire (navegador): ${web.error}. Probando de otra forma…`);
      return !!(await enqueue(c.url, title || name || "MediaFire", name, origin, { size: extraSize }));
    }
    if (c.type === "drive") return !!(await enqueue(driveUrl(c.id), title || "Google Drive", null, origin, { size: extraSize }));
    return !!(await enqueue(c.url, title || safeName(url) || "Descarga", null, origin, { size: extraSize }));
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
  if (file.external) return downloadLink(file.url, modName, origin, file.size || 0);
  return !!(await enqueue(file.url, modName || file.name, file.name, origin, { size: file.size || 0 }));
}

/** La descarga activa (o en cola) que corresponde a un título, para mostrar su progreso. */
export function jobFor(title) {
  if (!title) return null;
  return dl.jobs.find((j) => (j.status === "running" || j.status === "queued" || j.status === "paused" || j.status === "waiting") && j.title === title) || null;
}

export async function cancelJob(id) {
  await api.native("cancelDownload", { id }).catch(() => {});
  refreshJobs();
}

export async function pauseJob(id) {
  await api.native("pauseDownload", { id }).catch(() => {});
  refreshJobs();
}

// ---------- Historial (lo que ya se bajó, aunque el archivo ya no esté) ----------

function addHistory(j) {
  const h = dl.history.filter((x) => x.id !== j.id);
  h.unshift({ id: j.id, title: j.title, name: j.name, path: j.path, size: j.total || j.done, url: j.url, at: Date.now() });
  dl.history = h.slice(0, 60);
  save("dlHistory", dl.history);
}

export function removeHistory(id) {
  dl.history = dl.history.filter((x) => x.id !== id);
  save("dlHistory", dl.history);
}

export function clearHistory() {
  dl.history = [];
  save("dlHistory", []);
}

/** Empezar de cero (borra lo que llevaba). */
export async function restartJob(id) {
  await api.native("restartDownload", { id }).catch(() => {});
  lastStatus.set(id, "queued");
  refreshJobs();
}

/** Quitar de la lista y borrar lo que llevaba. */
export async function discardJob(id) {
  await api.native("discardDownload", { id }).catch(() => {});
  refreshJobs();
}

/** Cuántas descargas a la vez (1 a 4). */
export function applySlots(n = app.settings.downloadSlots) {
  if (!isTauri) return;
  api.native("setDownloadSlots", { id: String(n || 2) }).catch(() => {});
}

/** Reanudar una pausada o reintentar una que falló o se canceló (sigue donde se quedó). */
export async function resumeJob(id) {
  await api.native("resumeDownload", { id }).catch(() => {});
  lastStatus.set(id, "queued");
  refreshJobs();
}

/** Quita "esperar Wi-Fi" y baja ya con datos. */
export async function downloadNow(id) {
  await api.native("downloadNow", { id }).catch(() => {});
  refreshJobs();
}

export async function clearFinished() {
  await api.native("clearFinishedDownloads").catch(() => {});
  refreshJobs();
}

// Archivo elegido del celular (copia temporal): se abre el flujo de instalación.
let tempOpener = (path, name) => {};
export function setTempOpener(fn) {
  tempOpener = fn;
}

/** "Instalar desde archivo": abre el selector del sistema (.zip, .7z, .rar o .apk). */
export async function installFromDevice() {
  if (!isTauri) {
    toast("Solo funciona en el celular");
    return;
  }
  const r = await api.native("pickArchive").catch((e) => {
    toast(errorText(e), "error");
    return null;
  });
  if (!r || r.cancelled || !r.path) return;
  log("info", `Archivo elegido: ${r.name}`);
  tempOpener(r.path, r.name);
}

// Se asigna desde la página (abre el flujo de instalación).
let opener = (path, name) => {};
export function setOpener(fn) {
  opener = fn;
}
export function openFromLibrary(path, name) {
  opener(path, name);
}
