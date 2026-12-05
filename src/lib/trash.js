// Borrar con "Deshacer": las cosas van a FunkVault/Papelera y se pueden regresar.
import { api, errorText, log } from "./api.js";
import { app, dirs, toast, undoToast } from "./store.svelte.js";
import * as saf from "./saf.js";

/** Regresa algo de la papelera. Devuelve la entrada restaurada o null. */
export async function restore(entry, quiet = false) {
  try {
    const r = await api.restoreTrash(dirs().trash, entry.id);
    if (!quiet) toast(`Regresado: ${r.title}`);
    return r;
  } catch (e) {
    toast(errorText(e), "error");
    return null;
  }
}

/**
 * Borra un mod. Con la papelera prendida, se puede deshacer.
 * `after()` se llama al borrar y `undone()` si lo regresan.
 */
export async function removeMod(engine, folder, mod, { after, undone } = {}) {
  // FNF oficial: se aparta y se borra de verdad cuando se va el aviso (se puede deshacer).
  if (saf.isSaf(engine.path)) {
    const h = await saf.softDelete(engine.path, folder, mod);
    after?.();
    undoToast(
      `«${mod.title}» borrado`,
      async () => {
        await h.undo();
        toast(`Regresado: ${mod.title}`);
        undone?.();
      },
      () => h.commit()
    );
    return true;
  }
  if (!app.settings.useTrash) {
    await api.deleteMod(engine.path, folder, mod.id, mod.in_disabled);
    toast(`Borrado: ${mod.title}`);
    after?.();
    return true;
  }
  const entry = await api.trashMod(engine.path, folder, mod.id, mod.in_disabled, dirs().trash, mod.title);
  after?.();
  undoToast(`«${mod.title}» a la papelera`, async () => {
    const r = await restore(entry, true);
    if (r) {
      toast(`Regresado: ${mod.title}`);
      undone?.(r);
    }
  });
  return true;
}

/** Borra varios mods a la vez (un solo "Deshacer" para todos). */
export async function removeMods(engine, folder, list, { after, undone } = {}) {
  if (saf.isSaf(engine.path)) {
    const held = [];
    for (const mod of list) {
      try {
        held.push(await saf.softDelete(engine.path, folder, mod));
      } catch (e) {
        log("error", `No se pudo borrar ${mod.title}: ${errorText(e)}`);
      }
    }
    after?.(held.length);
    undoToast(
      `${held.length} mod(s) borrados`,
      async () => {
        for (const h of held) await h.undo().catch(() => {});
        toast(`Regresados ${held.length} mod(s)`);
        undone?.();
      },
      () => held.forEach((h) => h.commit())
    );
    return held.length;
  }
  const done = [];
  for (const mod of list) {
    try {
      if (app.settings.useTrash) {
        done.push(await api.trashMod(engine.path, folder, mod.id, mod.in_disabled, dirs().trash, mod.title));
      } else {
        await api.deleteMod(engine.path, folder, mod.id, mod.in_disabled);
        done.push(mod);
      }
    } catch (e) {
      log("error", `No se pudo borrar ${mod.title}: ${errorText(e)}`);
    }
  }
  after?.(done.length);
  if (!done.length) {
    toast("No se pudo borrar", "error");
    return 0;
  }
  if (!app.settings.useTrash) {
    toast(`${done.length} mod(s) borrados`);
    return done.length;
  }
  undoToast(`${done.length} mod(s) a la papelera`, async () => {
    // Se regresan en orden inverso para que modsList.txt quede igual que antes.
    for (const e of [...done].reverse()) await restore(e, true);
    toast(`Regresados ${done.length} mod(s)`);
    undone?.();
  });
  return done.length;
}

/** Borra un archivo de Descargas (con deshacer si la papelera está prendida). */
export async function removeFile(item, { after, undone } = {}) {
  if (!app.settings.useTrash) {
    await api.deleteDownload(item.path);
    toast(`Borrado: ${item.name}`);
    after?.();
    return;
  }
  const entry = await api.trashFile(item.path, dirs().trash);
  after?.();
  undoToast(`«${item.name}» a la papelera`, async () => {
    const r = await restore(entry, true);
    if (r) {
      toast(`Regresado: ${item.name}`);
      undone?.(r);
    }
  });
}
