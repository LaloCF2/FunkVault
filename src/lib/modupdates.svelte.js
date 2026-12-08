// Avisos: mods instalados con versión nueva (LaloCF Ports / GameBanana) y mods nuevos en la página.
import { api, load, save, log, errorText } from "./api.js";
import { app, toast } from "./store.svelte.js";
import { loadCatalog, cachedCatalog, findItem } from "./lalocf.js";
import { profile } from "./gamebanana.js";
import { openLayer } from "./nav.js";

export const modUpdates = $state({
  /** { "<motor>|<carpeta>|<mod>": { title, origin, engine } } */
  list: load("modUpdates", {}),
  checking: false,
  newMods: [],
});

const keyOf = (enginePath, folder, modId) => `${enginePath}|${folder}|${modId}`;

export function updateFor(enginePath, folder, modId) {
  return modUpdates.list[keyOf(enginePath, folder, modId)] || null;
}

export function updatesCount() {
  return Object.keys(modUpdates.list).length;
}

/** Abre la ficha de donde vino el mod para bajar la versión nueva. */
export function openUpdate(u) {
  if (!u?.origin) return;
  if (u.origin.type === "ports") openLayer({ layer: "ports", id: u.origin.id });
  else if (u.origin.type === "gb") openLayer({ layer: "gbmod", id: u.origin.id });
}

/** Cuando se reinstala, se quita el aviso. */
export function clearUpdate(enginePath, folder, modId) {
  const k = keyOf(enginePath, folder, modId);
  if (modUpdates.list[k]) {
    delete modUpdates.list[k];
    modUpdates.list = { ...modUpdates.list };
    save("modUpdates", modUpdates.list);
  }
}

/** Se instaló otra vez algo de esa ficha: ya no hay aviso pendiente. */
export function clearByOrigin(origin) {
  if (!origin?.id) return;
  let changed = false;
  for (const [k, u] of Object.entries(modUpdates.list)) {
    if (u.origin?.type === origin.type && String(u.origin.id) === String(origin.id)) {
      delete modUpdates.list[k];
      changed = true;
    }
  }
  if (changed) {
    modUpdates.list = { ...modUpdates.list };
    save("modUpdates", modUpdates.list);
  }
}

function portsStamp(it) {
  return [it.version, it.updated || 0, it.downloads.map((d) => d.link).join(",")].join("|");
}

/** Revisa los mods instalados que recuerdan su ficha. Máximo cada 6 horas (o `force`). */
export async function checkModUpdates(force = false) {
  if (!app.settings.modUpdates || modUpdates.checking || !app.engines.length) return;
  const last = load("modUpdatesAt", 0);
  if (!force && Date.now() - last < 3 * 3600e3) return;
  modUpdates.checking = true;
  const found = {};
  let catalogReady = false;
  let gbChecks = 0;
  try {
    for (const engine of app.engines) {
      for (const f of engine.folders) {
        if (!f.exists) continue;
        let res;
        try {
          res = await api.listMods(engine.path, f.name);
        } catch {
          continue;
        }
        for (const m of res?.mods || []) {
          const o = m.meta?.origin;
          if (!o?.type || !o.id) continue;
          let newer = false;
          if (o.type === "ports") {
            if (!catalogReady) {
              await loadCatalog().catch(() => cachedCatalog());
              catalogReady = true;
            }
            const it = findItem(o.id);
            newer = Boolean(it && o.stamp && portsStamp(it) !== o.stamp);
          } else if (o.type === "gb" && gbChecks < 60) {
            gbChecks++;
            const p = await profile(o.id).catch(() => null);
            newer = Boolean(p?.updated && o.stamp && p.updated > o.stamp);
          }
          if (newer) found[keyOf(engine.path, f.name, m.id)] = { title: m.title, origin: o, engine: engine.path };
        }
      }
    }
    modUpdates.list = found;
    save("modUpdates", found);
    save("modUpdatesAt", Date.now());
    const n = Object.keys(found).length;
    if (n) log("info", `Actualizaciones de mods: ${n}`);
  } catch (e) {
    log("info", "No se pudieron revisar actualizaciones de mods: " + errorText(e));
  }
  modUpdates.checking = false;
}

/** Mods nuevos (o editados) en LaloCF Ports desde la última vez que abriste la app. */
export async function checkNewMods() {
  if (!app.settings.newModsAlert || !app.settings.showPorts) return;
  try {
    const cat = await loadCatalog();
    const seen = load("portsSeen", 0);
    const now = Date.now();
    if (!seen) {
      // Primera vez: no avisamos de todo el catálogo.
      save("portsSeen", now);
      return;
    }
    const fresh = cat.items.filter((i) => (i.updated && i.updated > seen) || i.isNew).filter((i) => !load("portsAlerted", []).includes(i.id));
    save("portsSeen", now);
    if (!fresh.length) return;
    modUpdates.newMods = fresh.slice(0, 20);
    save("portsAlerted", [...load("portsAlerted", []), ...fresh.map((i) => i.id)].slice(-400));
    const first = fresh[0];
    toast(fresh.length === 1 ? `Nuevo en LaloCF Ports: ${first.title}` : `LaloCF subió ${fresh.length} cosas nuevas`, "ok", {
      label: "Ver",
      run: () => (fresh.length === 1 ? openLayer({ layer: "ports", id: first.id }) : window.dispatchEvent(new CustomEvent("fv-explore", { detail: "ports" }))),
    });
  } catch (e) {
    log("info", "Aviso de mods nuevos: " + errorText(e));
  }
}
