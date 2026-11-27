// Perfiles de mods: conjuntos de mods activos que se cambian de golpe.
// Se guardan en FunkVault/perfiles.json (sobreviven si reinstalas la app).
import { api, load, save, log, errorText } from "./api.js";
import { dirs } from "./store.svelte.js";

async function readAll() {
  try {
    const text = await api.readText(dirs().profiles);
    if (text && text.trim()) return JSON.parse(text);
  } catch (e) {
    log("info", "Perfiles: usando copia local (" + errorText(e) + ")");
  }
  return load("profiles", { version: 1, engines: {} });
}

async function writeAll(data) {
  save("profiles", data);
  try {
    await api.writeText(dirs().profiles, JSON.stringify(data, null, 2));
  } catch (e) {
    log("error", "No se pudo guardar perfiles.json: " + errorText(e));
  }
}

const key = (enginePath, folder) => `${enginePath}::${folder}`;

export async function listProfiles(enginePath, folder) {
  const all = await readAll();
  return all.engines?.[key(enginePath, folder)] || [];
}

export async function saveProfile(enginePath, folder, name, enabled) {
  const all = await readAll();
  all.engines = all.engines || {};
  const k = key(enginePath, folder);
  const list = (all.engines[k] || []).filter((p) => p.name.toLowerCase() !== name.toLowerCase());
  list.push({ name, enabled, created: Date.now() });
  list.sort((a, b) => a.name.localeCompare(b.name));
  all.engines[k] = list;
  await writeAll(all);
  return list;
}

export async function deleteProfile(enginePath, folder, name) {
  const all = await readAll();
  const k = key(enginePath, folder);
  all.engines[k] = (all.engines?.[k] || []).filter((p) => p.name !== name);
  await writeAll(all);
  return all.engines[k];
}
