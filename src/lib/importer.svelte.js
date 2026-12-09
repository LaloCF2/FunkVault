// Flujo de instalación desde un archivo: analizar → elegir mods y motor → instalar.
// (Las descargas las hace la cola de Android; ver downloads.svelte.js)
import { api, onProgress, log, errorText, formatBytes } from "./api.js";
import { scan, toast, app, dirs, engineInfo } from "./store.svelte.js";
import { refreshLibrary } from "./downloads.svelte.js";
import { originFor } from "./origins.js";
import { clearByOrigin } from "./modupdates.svelte.js";
import * as saf from "./saf.js";

/*
 stage:
  copying   Android está copiando el archivo recibido
  analyze   revisando el comprimido
  choose    elegir mods y motor
  install   extrayendo
  done      terminado
  error     algo falló
*/
// Base elegida antes de abrir la instalación (p. ej. desde «¿Lo instalo?» al terminar una descarga).
let preferred = null;
export function preferEngine(path) {
  preferred = path;
}
/** Se lee una vez: la siguiente instalación vuelve a elegir sola. */
export function takePreferredEngine() {
  const p = preferred;
  preferred = null;
  return p;
}

export const job = $state({
  active: false,
  id: "",
  stage: "",
  title: "",
  source: "",
  done: 0,
  total: 0,
  analysis: null,
  error: "",
  installed: [],
  archivePath: "",
  temp: false,
  engine: null,
  // Revisión después de instalar: [{ name, dest, report, fixing }]
  checks: [],
  checking: false,
  // Mod de PC detectado (resultado de pc_scan) o null
  pc: null,
  // De qué ficha vino (para avisar de actualizaciones)
  origin: null,
});

let unlisten = null;
let currentInstall = 0;

async function ensureListener() {
  if (unlisten) return;
  unlisten = await onProgress((p) => {
    if (p.id !== job.id) return;
    if ((p.stage === "extract" || p.stage === "convert") && job.stage === "install") {
      job.done = p.done;
      job.total = p.total;
    }
  });
}

function reset(title, source) {
  Object.assign(job, {
    active: true,
    id: "job-" + Date.now(),
    stage: "analyze",
    title: title || "Mod",
    source: source || "",
    done: 0,
    total: 0,
    analysis: null,
    error: "",
    installed: [],
    archivePath: "",
    temp: false,
    engine: null,
    checks: [],
    checking: false,
    pc: null,
    origin: null,
  });
}

function fail(e, where) {
  const msg = errorText(e);
  log("error", `[${where}] ${msg}`);
  job.stage = "error";
  job.error = msg;
}

/**
 * Abre un archivo para instalar.
 * @param temp true si es una copia temporal (se borra al terminar).
 */
export async function importLocal(path, name, temp = false, source = "Archivo del móvil") {
  // Un .apk también es un .zip por dentro (con assets/), pero no es un mod: solo se instala.
  if (/\.apk$/i.test(name || path)) {
    job.active = false;
    installApk(path);
    return;
  }
  reset(name, source);
  await ensureListener();
  job.archivePath = path;
  job.temp = temp;
  job.origin = originFor(path);
  await analyze();
}

export function markCopying(name) {
  reset(name, "Archivo del móvil");
  job.stage = "copying";
}

async function analyze() {
  job.stage = "analyze";
  try {
    const a = await api.analyze(job.archivePath);
    job.analysis = a;
    if (!a.supported) {
      job.stage = "error";
      job.error = a.warnings.join(" ") || "Formato no compatible.";
      log("error", job.error);
      return;
    }
    if (!a.candidates.length && !a.apks.length) {
      job.stage = "error";
      job.error = "El comprimido está vacío.";
      return;
    }
    // ¿Es un juego de PC? Entonces se puede convertir a mod folder.
    if (a.full_game) {
      const pc = await api.pcScan(job.archivePath).catch(() => null);
      if (pc?.is_pc && pc.files > 0) {
        job.pc = pc;
        log("info", `Mod de PC detectado: ${pc.title} (${pc.files} archivos de assets)`);
      }
    }
    job.stage = "choose";
  } catch (e) {
    fail(e, "análisis");
  }
}

/**
 * Instala los mods elegidos.
 * @param {{prefix: string, name: string, kind: string, api_version?: string}[]} picks
 */
export async function install(picks, engine, folder, replace = false, baseVersion = "") {
  const token = ++currentInstall;
  job.stage = "install";
  job.installed = [];
  for (const pick of picks) {
    if (token !== currentInstall) return;
    job.done = 0;
    job.total = 0;
    job.title = pick.name;
    try {
      // FNF oficial (carpeta con candado): se extrae en una carpeta de trabajo y luego se copia adentro.
      const viaSaf = saf.isSaf(engine.path);
      const staging = viaSaf ? `${dirs().base}/.temp/instalar-${Date.now()}` : "";
      if (viaSaf) {
        const { mods } = await saf.listMods(engine.path, folder);
        const clash = mods.find((m) => m.id.toLowerCase() === pick.name.trim().toLowerCase());
        if (clash && !replace) throw new Error(`Ya existe un mod llamado «${clash.id}» en ${folder}/`);
        if (clash) await saf.deleteMod(engine.path, folder, clash.id, clash.in_disabled);
      }
      let dest = await api.install({
        id: job.id,
        archivePath: job.archivePath,
        prefix: pick.prefix,
        enginePath: viaSaf ? staging : engine.path,
        folder,
        name: pick.name,
        replace,
        // La compatibilidad que haya dejado el porter dentro del mod se respeta (Rust la junta).
        meta: {
          kind: pick.kind,
          installedIn: engine.kind,
          version: baseVersion || "",
          api_version: pick.api_version || null,
          source: job.source,
          file: job.analysis?.file_name || "",
          installed: Date.now(),
          ...(job.origin ? { origin: job.origin } : {}),
        },
      });
      if (viaSaf) {
        try {
          await saf.copyIn(engine.path, dest, folder);
        } finally {
          api.deleteTemp(staging);
        }
        dest = `${engine.path}/${folder}/${dest.split("/").pop()}`;
      }
      const item = { name: pick.name, dest, added: [], missing: [] };
      // Mods que venían dentro de un juego de PC: se completa lo que les falte (semana, escenarios).
      if (job.analysis?.full_game && (pick.kind === "psych" || pick.kind === "psych1") && !saf.safPath(dest)) {
        try {
          const c = await api.modComplete(dest, pick.name);
          item.added = c.added || [];
          item.missing = c.missing || [];
        } catch (e) {
          log("warn", `No se pudo completar ${pick.name}: ${errorText(e)}`);
        }
      }
      job.installed.push(item);
    } catch (e) {
      const msg = errorText(e);
      if (/ya existe/i.test(msg)) {
        job.stage = "choose";
        job.error = msg;
        return "exists";
      }
      fail(e, "instalación");
      return "error";
    }
  }
  await finishInstall(engine);
  return "ok";
}

/** Lo que pasa al terminar cualquier instalación (normal o de PC). */
async function finishInstall(engine) {
  job.stage = "done";
  job.error = "";
  job.engine = { path: engine.path, name: engine.name };
  if (job.origin) clearByOrigin(job.origin);
  if (job.temp) api.deleteTemp(job.archivePath);
  else if (app.settings.deleteAfterInstall && job.archivePath.startsWith(dirs().base + "/")) {
    await api.deleteDownload(job.archivePath).catch(() => {});
    refreshLibrary();
  }
  toast(job.installed.length === 1 ? `Instalado: ${job.installed[0].name}` : `${job.installed.length} mods instalados`);
  scan(true);
  // Ajuste "Abrir el juego al terminar": prueba rápida del mod.
  if (app.settings.openAfterInstall) {
    const linked = engineInfo(engine).app;
    if (linked) setTimeout(() => api.launchApp(linked.package).catch(() => {}), 900);
  }
  if (app.settings.checkAfterInstall) checkInstalled();
}

const backupFor = (name) => `${dirs().backups}/Arreglos/${name.replace(/[\\/:*?"<>|]/g, "_")}`;

/** Revisa los mods recién instalados (archivos dañados, JSON y scripts). */
export async function checkInstalled() {
  job.checking = true;
  job.checks = [];
  for (const it of job.installed) {
    try {
      const report = await api.checkMod(it.dest, false, backupFor(it.name));
      job.checks.push({ name: it.name, dest: it.dest, report });
    } catch (e) {
      log("error", `Revisión de ${it.name}: ${errorText(e)}`);
    }
  }
  job.checking = false;
}

/** Arregla lo que se pueda de lo revisado (guarda los originales en Respaldos/Arreglos). */
export async function repairInstalled() {
  for (const c of job.checks) {
    if (!c.report.fixable) continue;
    c.fixing = true;
    try {
      c.report = await api.checkMod(c.dest, true, backupFor(c.name));
      toast(`${c.name}: ${c.report.fixed} archivo(s) arreglado(s)`);
    } catch (e) {
      toast(errorText(e), "error");
    }
    c.fixing = false;
  }
}

/**
 * Convierte el juego de PC del comprimido en un mod folder.
 * @param {{ name: string, engine: object, folder: string, replace: boolean, icon: string|null, baseVersion: string }} o
 */
export async function convertPc(o) {
  const token = ++currentInstall;
  job.stage = "install";
  job.installed = [];
  job.done = 0;
  job.total = 0;
  job.title = o.name;
  try {
    const res = await api.pcConvert({
      id: job.id,
      path: job.archivePath,
      root: job.pc.root,
      enginePath: o.engine.path,
      folder: o.folder,
      name: o.name,
      replace: o.replace,
      meta: {
        kind: "psych",
        installedIn: o.engine.kind,
        version: o.baseVersion || "",
        fromPc: true,
        source: job.source,
        file: job.analysis?.file_name || "",
        installed: Date.now(),
      },
    });
    if (token !== currentInstall) return "cancelled";
    if (o.icon) await api.writePackPng(res.dest, o.icon).catch((e) => log("error", "pack.png: " + errorText(e)));
    job.installed.push({ name: o.name, dest: res.dest, added: res.added || [], missing: res.missing || [] });
    for (const a of res.added || []) log("info", `PC → mod: se agregó ${a}`);
    for (const m of res.missing || []) log("warn", `PC → mod: ${m}`);
    // Optimizar un poco (sin perder calidad): PNG más ligeros, si se pidió.
    if (o.optimize && token === currentInstall) {
      job.stage = "optimize";
      try {
        const r = await api.optimizePngs("opt-" + job.id, res.dest, `${dirs().backups}/Optimizados/${o.name}`);
        if (r?.available && r.before > r.after)
          job.installed[job.installed.length - 1].added.push(`${r.improved} PNG optimizados sin perder calidad: ${formatBytes(r.before - r.after)} menos`);
      } catch (e) {
        log("warn", "No se pudieron optimizar los PNG: " + errorText(e));
      }
    }
    await finishInstall(o.engine);
    return "ok";
  } catch (e) {
    const msg = errorText(e);
    if (/ya existe/i.test(msg)) {
      job.stage = "choose";
      job.error = msg;
      return "exists";
    }
    fail(e, "conversión de PC");
    return "error";
  }
}

/** Saca un APK del comprimido y abre el instalador de Android. */
export async function installApkFromArchive(entry) {
  try {
    toast("Sacando el APK…");
    const path = await api.extractEntry(job.archivePath, entry, dirs().downloads);
    refreshLibrary();
    await installApk(path);
  } catch (e) {
    toast(errorText(e), "error");
  }
}

// ---------- APK: siempre se instala (nunca se importa como mod) ----------
// Antes de abrir el instalador se muestra qué es: nombre, versión, ícono, si es juego de FNF
// o una app normal, y si ya lo tienes instalado.
export const apkAsk = $state({ open: false, path: "", info: null, kind: null, loading: false, error: "" });

export async function installApk(path) {
  apkAsk.open = true;
  apkAsk.path = path;
  apkAsk.info = null;
  apkAsk.kind = null;
  apkAsk.error = "";
  apkAsk.loading = true;
  const [info, kind] = await Promise.all([
    api.native("apkInfo", { path }).catch((e) => {
      apkAsk.error = errorText(e);
      return null;
    }),
    api.apkKind(path).catch(() => null),
  ]);
  if (apkAsk.path !== path) return false;
  apkAsk.info = info;
  apkAsk.kind = kind;
  apkAsk.loading = false;
  return true;
}

export async function confirmApk() {
  const path = apkAsk.path;
  apkAsk.open = false;
  return launchInstaller(path);
}

async function launchInstaller(path) {
  try {
    const r = await api.native("installApk", { path });
    if (r?.needsPermission) {
      toast("Activa «Permitir de esta fuente» y vuelve a tocar Instalar", "error");
      await api.native("openInstallSettings");
      return false;
    }
    log("info", `Instalando APK: ${path}`);
    return true;
  } catch (e) {
    toast(errorText(e), "error");
    return false;
  }
}

export function cancel() {
  currentInstall++;
  if (job.temp && job.archivePath && job.stage !== "install") api.deleteTemp(job.archivePath);
  job.active = false;
  job.stage = "";
}

export function close() {
  preferred = null;
  job.active = false;
  job.stage = "";
}
