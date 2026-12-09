<script>
  import { untrack } from "svelte";
  import { fly, fade, slide } from "svelte/transition";
  import { flip } from "svelte/animate";
  import { api, errorText, engineStyle, modKindLabel, formatBytes } from "../lib/api.js";
  import { app, engineInfo, toast, scan, loadApps, suggestedApps, setEngineApp, setEngineFnf, setEngineBase, setEngineOffDir, dirs, motion, setSetting } from "../lib/store.svelte.js";
  import { checkCompat, metaCompat, metaEngines, suggestedEngines, engineNames } from "../lib/compat.js";
  import { log } from "../lib/api.js";
  import { onBack } from "../lib/back.js";
  import { panelIn, panelOut } from "../lib/anim.js";
  import { listProfiles, saveProfile, deleteProfile } from "../lib/profiles.js";
  import { buildFicha } from "../lib/ficha.js";
  import { WEB } from "../lib/config.js";
  import Sheet from "./Sheet.svelte";
  import EnginePicker from "./EnginePicker.svelte";
  import EngineLook from "./EngineLook.svelte";
  import Icon from "./Icon.svelte";
  import SwipeRow from "./SwipeRow.svelte";
  import Loader from "./Loader.svelte";
  import Empty from "./Empty.svelte";
  import { longPress, pullRefresh } from "../lib/gestures.js";
  import { haptic } from "../lib/haptics.js";
  import { removeMod, removeMods } from "../lib/trash.js";
  import { creatorOn } from "../lib/creator.svelte.js";
  import { updateFor, openUpdate, modUpdates } from "../lib/modupdates.svelte.js";
  import { onProgress } from "../lib/api.js";
  import * as safApi from "../lib/saf.js";
  import CrashHunt from "./CrashHunt.svelte";
  import PorterTools from "./PorterTools.svelte";
  import FileExplorer from "./FileExplorer.svelte";
  import SpriteTool from "./SpriteTool.svelte";
  import GbLink from "./GbLink.svelte";
  import { openLayer } from "../lib/nav.js";
  import { getSolo, startSolo, endSolo, getHunt } from "../lib/crash.js";

  let { engine, onClose } = $props();

  // Botón atrás: cierra este panel (las hojas abiertas encima se cierran primero).
  let closing = false;
  function close() {
    if (closing) return;
    closing = true;
    // Si por algo no se cerró, se puede volver a intentar.
    setTimeout(() => (closing = false), 700);
    onClose?.();
  }
  $effect(() => onBack(close));

  // ---------- Selección múltiple (mantener presionado) ----------
  let selecting = $state(false);
  let picked = $state([]); // uids
  let batchBusy = $state(false);

  $effect(() => {
    if (selecting) return onBack(() => exitSelect());
  });

  function startSelect(mod) {
    selecting = true;
    picked = [mod.uid];
  }

  function exitSelect() {
    selecting = false;
    picked = [];
  }

  function pickToggle(mod) {
    haptic();
    picked = picked.includes(mod.uid) ? picked.filter((u) => u !== mod.uid) : [...picked, mod.uid];
    if (!picked.length) exitSelect();
  }

  function pickAll() {
    haptic();
    picked = picked.length === filtered.length ? [] : filtered.map((m) => m.uid);
    if (!picked.length) exitSelect();
  }

  let pickedMods = $derived(mods.filter((m) => picked.includes(m.uid)));

  async function batchToggle(enable) {
    batchBusy = true;
    let n = 0;
    for (const mod of pickedMods) {
      if (mod.enabled === enable) continue;
      if (enable) {
        const c = modCompat(mod);
        if (c?.level === "bad") {
          warnIncompatible(mod, "activar", info.fullName, c);
          if (app.settings.blockIncompatible) continue;
        }
      }
      try {
        await api.toggleMod(engine.path, folder, mod.id, enable, mod.in_disabled);
        mod.enabled = enable;
        if (enable) mod.in_disabled = false;
        n++;
      } catch (e) {
        toast(errorText(e), "error");
      }
    }
    batchBusy = false;
    haptic("confirm");
    toast(`${n} mod(s) ${enable ? "activados" : "desactivados"}`);
    exitSelect();
    scan(true);
  }

  async function batchDelete() {
    const list = [...pickedMods];
    if (!list.length) return;
    if (!app.settings.useTrash && app.settings.confirmDelete && !confirmBatch) {
      confirmBatch = true;
      return;
    }
    confirmBatch = false;
    batchBusy = true;
    await removeMods(engine, folder, list, {
      after: () => {
        mods = mods.filter((m) => !list.includes(m));
        scan(true);
      },
      undone: () => {
        load();
        scan(true);
      },
    });
    batchBusy = false;
    exitSelect();
  }

  let confirmBatch = $state(false);

  const levelIco = { ok: "check", warn: "alert", bad: "close", unknown: "info" };

  // Perfiles
  let profilesOpen = $state(false);
  let profiles = $state([]);
  let profileName = $state("");
  let profileBusy = $state(false);

  // Revisar y reparar (todos)
  let repairMod = $state(null);
  let repair = $state(null);
  let repairBusy = $state(false);
  let repairError = $state("");

  const backupFor = (mod) => `${dirs().backups}/Arreglos/${mod.id.replace(/[\\/:*?"<>|]/g, "_")}`;

  async function openRepair(mod) {
    actionMod = null;
    repairMod = mod;
    repair = null;
    repairError = "";
    repairBusy = true;
    try {
      repair = await api.checkMod(modPath(mod), false, backupFor(mod));
    } catch (e) {
      repairError = errorText(e);
    }
    repairBusy = false;
  }

  async function doRepair() {
    const mod = repairMod;
    repairBusy = true;
    try {
      repair = await api.checkMod(modPath(mod), true, backupFor(mod));
      toast(`${repair.fixed} archivo(s) arreglado(s)`);
    } catch (e) {
      toast(errorText(e), "error");
    }
    repairBusy = false;
  }

  const repairIco = { bad: "close", warn: "alert", fixable: "wand", fixed: "check" };
  const repairLabel = { bad: "Dañado", warn: "Aviso", fixable: "Se puede arreglar", fixed: "Arreglado" };

  // Revisión de optimización (modo creador)
  let auditMod = $state(null);
  let audit = $state(null);
  let auditError = $state("");

  let info = $derived(engineInfo(engine));
  let folder = $state(untrack(() => engine.folders[0]?.name) || "mods");
  let mods = $state([]);
  let hidden = $state([]);
  let usesList = $state(false);
  let showHidden = $state(false);
  let loading = $state(true);
  let busyId = $state("");
  let query = $state("");
  let filter = $state("all"); // all | on | off | updates | bad
  let listEl = $state(null);

  // Hojas inferiores
  let actionMod = $state(null);
  let renameMod = $state(null);
  let renameValue = $state("");
  let confirmMod = $state(null);
  let transfer = $state(null); // { mod, copy }
  let transferTo = $state("");
  let transferFolder = $state("mods");
  let transferBusy = $state(false);
  let compatMod = $state(null);
  let compatEngine = $state("psych");
  let compatList = $state([]);
  let compatVersion = $state("");
  let detecting = $state(false);
  let detection = $state(null);
  let settingsOpen = $state(false);
  /** Mods a vincular con GameBanana (uno = buscar, varios = automático). */
  let gbLinkMods = $state(null);
  let unlinked = $derived(mods.filter((m) => !m.meta?.origin).length);

  async function unlinkGb(mod) {
    const meta = { ...(mod.meta || {}) };
    delete meta.origin;
    try {
      await api.setModMeta(engine.path, folder, mod.id, mod.in_disabled, meta);
      mod.meta = meta;
      toast("Ya no se revisan versiones nuevas de este mod");
    } catch (e) {
      toast(errorText(e), "error");
    }
  }
  let pickerOpen = $state(false);
  let fnfValue = $state("");

  let filtered = $derived(
    mods.filter((m) => {
      const q = query.trim().toLowerCase();
      if (filter === "on" && !m.enabled) return false;
      if (filter === "off" && m.enabled) return false;
      if (filter === "updates" && !updateFor(engine.path, folder, m.id)) return false;
      if (filter === "bad" && modCompat(m)?.level !== "bad") return false;
      return !q || m.title.toLowerCase().includes(q) || m.id.toLowerCase().includes(q) || (m.description || "").toLowerCase().includes(q);
    })
  );
  let updCount = $derived(modUpdates.list && mods.filter((m) => updateFor(engine.path, folder, m.id)).length);
  let badCount = $derived(mods.filter((m) => modCompat(m)?.level === "bad").length);
  let chips = $derived(
    [
      { id: "all", label: "Todos", n: mods.length },
      { id: "on", label: "Activos", n: mods.filter((m) => m.enabled).length, c: "var(--ok)" },
      { id: "off", label: "Apagados", n: mods.filter((m) => !m.enabled).length, c: "var(--muted)" },
      updCount && { id: "updates", label: "Con actualización", n: updCount, c: "var(--accent-3)" },
      badCount && { id: "bad", label: "No compatibles", n: badCount, c: "var(--danger)" },
    ].filter(Boolean)
  );
  let activeCount = $derived(mods.filter((m) => m.enabled).length);
  let candidates = $derived(app.appsLoaded ? suggestedApps(engine) : []);
  let isVslice = $derived(engine.kind === "vslice");
  let canOrder = $derived((usesList || isVslice) && folder === "mods");

  // ---------- Orden de carga del FNF oficial (números al inicio de la carpeta) ----------
  const ORDER_PREFIX = /^\d{1,3}[-_.\s]+/;
  let vsAsk = $state(null);
  let vsBusy = $state(false);

  function vsTargets(list) {
    const on = list.filter((m) => !m.in_disabled);
    const width = on.length >= 100 ? 3 : 2;
    return on.map((m, i) => ({ mod: m, name: `${String(i + 1).padStart(width, "0")}-${m.id.replace(ORDER_PREFIX, "")}` }));
  }

  async function vsliceOrder(list, moved, to) {
    if (!app.settings.vsliceOrderOk) {
      vsAsk = { list, moved, to };
      return;
    }
    vsBusy = true;
    const targets = vsTargets(list).filter((t) => t.name !== t.mod.id);
    try {
      // Primero a nombres temporales (por si dos se intercambian), luego al nombre final.
      const temps = [];
      for (const [i, t] of targets.entries()) {
        const tmp = `fvtmp${Date.now() % 100000}-${i}`;
        await api.renameMod(engine.path, folder, t.mod.id, tmp, false);
        temps.push({ ...t, tmp });
      }
      for (const t of temps) {
        const newId = await api.renameMod(engine.path, folder, t.tmp, t.name, false);
        t.mod.id = newId;
      }
      toast(moved ? `«${moved.title}» ahora carga en el lugar ${to + 1}` : "Orden guardado");
    } catch (e) {
      toast(`No se pudo ordenar: ${errorText(e)}`, "error");
    }
    vsBusy = false;
    load();
  }

  function acceptVsOrder() {
    setSetting("vsliceOrderOk", true);
    const a = vsAsk;
    vsAsk = null;
    vsliceOrder(a.list, a.moved, a.to);
  }

  // ---------- El juego se cierra / probar un mod solo ----------
  let crashOpen = $state(false);
  let hunting = $state(Boolean(getHunt(untrack(() => engine.path))));
  let solo = $state(getSolo());
  let soloHere = $derived(solo && solo.engine === engine.path ? solo : null);

  async function testSolo(mod) {
    actionMod = null;
    const enabled = mods.filter((m) => m.enabled).map((m) => m.id);
    try {
      await startSolo(engine.path, folder, enabled, mod);
      solo = getSolo();
      await load();
      scan(true);
      haptic("confirm");
      toast(`Solo «${mod.title}» está prendido. Cuando termines, toca «Regresar como estaba».`);
      if (info.app) setTimeout(() => api.launchApp(info.app.package).catch(() => {}), 500);
    } catch (e) {
      toast(errorText(e), "error");
    }
  }

  async function stopSolo() {
    try {
      const s = await endSolo();
      solo = null;
      await load();
      scan(true);
      if (s) toast(`Tus ${s.original.length} mods quedaron como estaban`);
    } catch (e) {
      toast(errorText(e), "error");
    }
  }

  // ---------- Modo creador: herramientas y archivos ----------
  let toolsMod = $state(null);
  let explorerAt = $state(null);
  let spriteOpen = $state(null); // { tool }

  function openTools(mod) {
    actionMod = null;
    toolsMod = mod;
  }

  // En el FNF oficial (carpeta con candado) se trabaja sobre una copia y al salir se regresa lo que cambió.
  let workCopy = $state(null);
  let workBusy = $state("");

  async function exploreMod(mod) {
    actionMod = null;
    toolsMod = null;
    if (!engine.locked) {
      explorerAt = { path: modPath(mod), root: { path: modPath(mod), label: mod.title } };
      return;
    }
    workBusy = `Preparando los archivos de ${mod.title}…`;
    try {
      const wc = await safApi.openWorkCopy(modPath(mod));
      workCopy = { ...wc, title: mod.title };
      explorerAt = { path: wc.local, root: { path: wc.local, label: `${mod.title} · se guarda en el juego al salir` } };
    } catch (e) {
      toast(errorText(e), "error");
    }
    workBusy = "";
  }

  async function closeExplorer() {
    explorerAt = null;
    const wc = workCopy;
    workCopy = null;
    if (wc) {
      workBusy = "Guardando tus cambios en el juego…";
      try {
        const r = await safApi.syncWorkCopy(wc, (n, t) => (workBusy = `Guardando tus cambios en el juego… ${n}/${t}`));
        if (r.copied || r.deleted) {
          haptic("confirm");
          toast(`Cambios guardados en ${wc.title}: ${r.copied} archivo(s)${r.deleted ? `, ${r.deleted} borrado(s)` : ""}`);
        }
      } catch (e) {
        toast("No se pudieron guardar los cambios: " + errorText(e), "error");
      }
      workBusy = "";
    }
    load();
  }

  // ---------- FNF oficial (carpeta Android/data con candado) ----------
  let needsAccess = $derived(Boolean(engine.locked && !engine.granted));
  let granting = $state(false);
  let accessHint = $state("");

  async function grantAccess() {
    granting = true;
    accessHint = "";
    haptic();
    try {
      const r = await safApi.request(engine.pkg);
      if (r?.granted) {
        haptic("confirm");
        toast("¡Listo! Ya puedo ver los mods del juego");
        await scan(true);
        load();
      } else if (r?.reason === "wrong") {
        accessHint = "Esa carpeta no tiene los mods del juego. Toca el menú ≡ del selector, elige «FNF · Data Folder» y ahí toca «Usar esta carpeta» → «Permitir».";
      } else if (r?.reason === "cancel") {
        accessHint = engine.sdk >= 34
          ? "Si en Android/data no te deja, abre el menú ≡ del selector y elige «FNF · Data Folder»: esa sí se puede usar."
          : "No se dio el acceso. Vuelve a intentarlo y toca «Usar esta carpeta» y luego «Permitir».";
      }
    } catch (e) {
      toast(errorText(e), "error");
    }
    granting = false;
  }

  async function load() {
    if (engine.locked && !engine.granted) {
      loading = false;
      mods = [];
      hidden = [];
      return;
    }
    loading = true;
    try {
      const res = await api.listMods(engine.path, folder);
      let list = res.mods;
      // FNF oficial: el juego carga en orden alfabético de la carpeta; así se ve ese orden.
      if (isVslice && folder === "mods") list = [...list].sort((a, b) => (a.in_disabled - b.in_disabled) || (a.id < b.id ? -1 : a.id > b.id ? 1 : 0));
      mods = list.map((m, i) => ({ ...m, uid: `${folder}-${i}-${m.id}` }));
      hidden = res.hidden;
      usesList = res.uses_list;
    } catch (e) {
      toast(errorText(e), "error");
      mods = [];
      hidden = [];
    }
    loading = false;
  }

  $effect(() => {
    if (folder) untrack(() => load());
  });

  function modPath(mod) {
    return `${engine.path}/${mod.in_disabled ? safApi.offDir(engine.path, folder) : folder}/${mod.id}`;
  }

  function modCompat(mod, kind = engine.kind) {
    const byCreator = metaCompat(mod.meta, kind);
    if (byCreator) return byCreator;
    if (mod.meta?.kind) return checkCompat(mod.meta.kind, kind, info.baseVersion);
    return null;
  }

  function compatLabel(mod) {
    const m = mod.meta;
    if (!m) return "";
    const list = metaEngines(m);
    if (list.length) {
      const main = engineNames[m.engine || list[0]] || m.engine;
      const extra = list.length > 1 ? ` +${list.length - 1}` : "";
      return [main, m.version].filter(Boolean).join(" ") + extra;
    }
    return modKindLabel[m.kind] || "";
  }

  /** Registra y avisa cuando alguien usa un mod en un motor que no le toca. */
  function warnIncompatible(mod, action, targetName, c) {
    log("error", `«${mod.title}» no es compatible con ${targetName} (${action}). ${c.text}`);
    toast(`${mod.title}: ${c.text}`, "error");
  }

  async function toggle(mod) {
    if (!mod.enabled) {
      const c = modCompat(mod);
      if (c?.level === "bad") {
        warnIncompatible(mod, "activar", info.fullName, c);
        if (app.settings.blockIncompatible) return;
      }
    }
    busyId = mod.id;
    try {
      await api.toggleMod(engine.path, folder, mod.id, !mod.enabled, mod.in_disabled);
      mod.enabled = !mod.enabled;
      if (mod.enabled) mod.in_disabled = false;
      toast(mod.enabled ? `Activado: ${mod.title}` : `Desactivado: ${mod.title}`);
      scan(true);
    } catch (e) {
      toast(errorText(e), "error");
    }
    busyId = "";
  }

  async function priority(mod, delta) {
    actionMod = null;
    try {
      await api.movePriority(engine.path, mod.id, delta);
      await load();
    } catch (e) {
      toast(errorText(e), "error");
    }
  }

  function openRename(mod) {
    actionMod = null;
    renameMod = mod;
    renameValue = mod.id;
  }

  async function doRename() {
    const mod = renameMod;
    const name = renameValue.trim();
    if (!mod || !name || name === mod.id) {
      renameMod = null;
      return;
    }
    try {
      const newId = await api.renameMod(engine.path, folder, mod.id, name, mod.in_disabled);
      if (mod.title === mod.id) mod.title = newId;
      mod.id = newId;
      toast(`Renombrado a «${newId}»`);
      renameMod = null;
    } catch (e) {
      toast(errorText(e), "error");
    }
  }

  function askDelete(mod) {
    actionMod = null;
    // Con papelera no hace falta preguntar: se puede deshacer.
    if (app.settings.confirmDelete && !app.settings.useTrash) confirmMod = mod;
    else {
      confirmMod = mod;
      doDelete();
    }
  }

  async function doDelete() {
    const mod = confirmMod;
    confirmMod = null;
    if (!mod) return;
    busyId = mod.id;
    try {
      await removeMod(engine, folder, mod, {
        after: () => {
          mods = mods.filter((m) => m !== mod);
          scan(true);
        },
        undone: () => {
          load();
          scan(true);
        },
      });
    } catch (e) {
      toast(errorText(e), "error");
    }
    busyId = "";
  }

  // ---------- Modo creador ----------
  let packMod = $state(null);
  let pack = $state({ name: "", description: "", color: "#b388ff", restart: false, runsGlobally: false, extra: {} });
  let packBusy = $state(false);
  let packRaw = $state("");

  function rgbToHex(c) {
    if (!Array.isArray(c) || c.length < 3) return "#b388ff";
    return "#" + c.slice(0, 3).map((v) => Math.max(0, Math.min(255, Number(v) || 0)).toString(16).padStart(2, "0")).join("");
  }
  function hexToRgb(h) {
    const m = /^#?([0-9a-f]{6})$/i.exec(h || "");
    if (!m) return [179, 136, 255];
    const n = parseInt(m[1], 16);
    return [(n >> 16) & 255, (n >> 8) & 255, n & 255];
  }

  // ---------- _polymod_meta.json (FNF oficial / V-Slice) ----------
  const POLY = "_polymod_meta.json";
  let poly = $state(null); // { title, description, contributors, mod_version, api_version, extra }

  async function readModFile(path) {
    return safApi.safPath(path) ? safApi.readText(path) : api.fsReadText(path);
  }
  async function writeModFile(path, text) {
    return safApi.safPath(path) ? safApi.writeText(path, text) : api.fsWriteText(path, text);
  }

  /** api_version de otro mod del juego que sí tenga el archivo (así coincide con la versión del juego). */
  async function guessApiVersion(except) {
    for (const m of mods) {
      if (m.id === except.id) continue;
      try {
        const v = JSON.parse(await readModFile(`${modPath(m)}/${POLY}`))?.api_version;
        if (v) return { v: String(v), from: m.title || m.id };
      } catch {
        /* sigue */
      }
    }
    return { v: "0.6.3", from: "" };
  }

  async function openPoly(mod) {
    packMod = mod;
    packBusy = true;
    poly = null;
    let raw = "";
    try {
      raw = await readModFile(`${modPath(mod)}/${POLY}`);
    } catch {
      raw = "";
    }
    packRaw = raw;
    let j = {};
    try {
      j = raw ? JSON.parse(raw.replace(/^\uFEFF/, "").replace(/,\s*([}\]])/g, "$1")) : {};
    } catch {
      toast(`El ${POLY} tenía errores; se va a guardar uno nuevo`, "error");
    }
    const { title = "", description = "", contributors = [], mod_version = "1.0.0", api_version = "", ...extra } = j;
    const guess = api_version ? null : await guessApiVersion(mod);
    poly = {
      title: String(title || mod.title || mod.id),
      description: String(description || ""),
      contributors: (Array.isArray(contributors) ? contributors : []).map((c) => (c?.role ? `${c.name} - ${c.role}` : c?.name || "")).filter(Boolean).join("\n"),
      mod_version: String(mod_version || "1.0.0"),
      api_version: String(api_version || guess.v),
      apiFrom: guess ? guess.from || "ninguno" : "",
      extra,
      isNew: !raw,
    };
    packBusy = false;
  }

  async function savePoly() {
    const mod = packMod;
    packBusy = true;
    const contributors = poly.contributors
      .split("\n")
      .map((l) => l.trim())
      .filter(Boolean)
      .map((l) => {
        const [name, ...role] = l.split(" - ");
        return role.length ? { name: name.trim(), role: role.join(" - ").trim() } : { name: name.trim() };
      });
    const out = { ...poly.extra, title: poly.title.trim() || mod.id, description: poly.description.trim(), contributors, api_version: poly.api_version.trim(), mod_version: poly.mod_version.trim() || "1.0.0" };
    try {
      if (packRaw) await writeModFile(`${modPath(mod)}/${POLY}.bak`, packRaw).catch(() => {});
      await writeModFile(`${modPath(mod)}/${POLY}`, JSON.stringify(out, null, 2));
      mod.title = out.title;
      mod.description = out.description;
      haptic("confirm");
      toast(`${POLY} guardado`);
      packMod = null;
      poly = null;
    } catch (e) {
      toast(errorText(e), "error");
    }
    packBusy = false;
  }

  async function openPack(mod) {
    actionMod = null;
    if (isVslice) return openPoly(mod);
    poly = null;
    packMod = mod;
    packBusy = true;
    try {
      packRaw = await api.readPack(modPath(mod));
      let j = {};
      try {
        j = packRaw ? JSON.parse(packRaw.replace(/,\s*([}\]])/g, "$1")) : {};
      } catch {
        j = {};
        toast("El pack.json tenía errores; se va a guardar uno nuevo", "error");
      }
      const { name = "", description = "", color, restart = false, runsGlobally = false, ...extra } = j;
      pack = { name: String(name || mod.title || ""), description: String(description || ""), color: rgbToHex(color), restart: Boolean(restart), runsGlobally: Boolean(runsGlobally), extra };
    } catch (e) {
      toast(errorText(e), "error");
      packMod = null;
    }
    packBusy = false;
  }

  async function savePack() {
    const mod = packMod;
    packBusy = true;
    const out = { ...pack.extra, name: pack.name.trim() || mod.id, description: pack.description.trim(), color: hexToRgb(pack.color), restart: pack.restart, runsGlobally: pack.runsGlobally };
    try {
      await api.writePack(modPath(mod), JSON.stringify(out));
      mod.title = out.name;
      mod.description = out.description;
      haptic("confirm");
      toast("pack.json guardado");
      packMod = null;
    } catch (e) {
      toast(errorText(e), "error");
    }
    packBusy = false;
  }

  // Comparar dos versiones
  let cmpMod = $state(null);
  let cmpOther = $state("");
  let cmpResult = $state(null);
  let cmpBusy = $state(false);
  let cmpList = $state([]); // [{ path, label }]

  async function openCompare(mod) {
    actionMod = null;
    cmpMod = mod;
    cmpOther = "";
    cmpResult = null;
    cmpList = [];
    // Todos los mods de todos los motores (menos este)
    const out = [];
    for (const e of app.engines) {
      for (const f of e.folders) {
        if (!f.exists) continue;
        const r = await api.listMods(e.path, f.name).catch(() => null);
        for (const m of r?.mods || []) {
          const p = `${e.path}/${m.in_disabled ? "disabled-" + f.name : f.name}/${m.id}`;
          if (p === modPath(mod)) continue;
          out.push({ path: p, label: `${m.title} · ${engineInfo(e).fullName}`, same: m.title.toLowerCase() === mod.title.toLowerCase() || m.id.toLowerCase().startsWith(mod.id.toLowerCase().slice(0, 5)) });
        }
      }
    }
    cmpList = out.sort((a, b) => Number(b.same) - Number(a.same) || a.label.localeCompare(b.label));
    if (cmpList[0]?.same) cmpOther = cmpList[0].path;
  }

  async function runCompare() {
    if (!cmpOther) return;
    cmpBusy = true;
    try {
      // "Antes" = el otro, "ahora" = este mod
      cmpResult = await api.compareMods(cmpOther, modPath(cmpMod));
    } catch (e) {
      toast(errorText(e), "error");
    }
    cmpBusy = false;
  }

  // Comprimir PNG
  let pngMod = $state(null);
  let pngBusy = $state(false);
  let pngProg = $state({ done: 0, total: 0 });
  let pngResult = $state(null);
  let pngOk = $state(true);
  let pngId = "";

  async function openPng(mod) {
    actionMod = null;
    pngMod = mod;
    pngResult = null;
    pngProg = { done: 0, total: 0 };
    pngOk = await api.pngAvailable();
  }

  async function runPng() {
    pngBusy = true;
    pngId = "png-" + Date.now();
    const stop = await onProgress((p) => {
      if (p.id === pngId) pngProg = { done: p.done, total: p.total };
    });
    try {
      const safe = pngMod.id.replace(/[\\/:*?"<>|]/g, "_");
      pngResult = await api.optimizePngs(pngId, modPath(pngMod), `${dirs().backups}/PNG originales/${safe}`);
      haptic("confirm");
    } catch (e) {
      toast(errorText(e), "error");
    }
    stop?.();
    pngBusy = false;
  }

  async function prepareSprite(mod, rel) {
    try {
      const dest = await api.copyForEdit(modPath(mod), rel, dirs().toEdit);
      toast(`Copiado a ${dest.split("/").slice(-2).join("/")}: elígelo en Spritesheet Generator`, "ok", { label: "Abrir", run: () => api.openUrl(WEB.spritesheet) });
    } catch (e) {
      toast(errorText(e), "error");
    }
  }

  function openTransfer(mod, copy) {
    actionMod = null;
    transfer = { mod, copy };
    transferTo = app.engines.find((e) => e.path !== engine.path)?.path || "";
    transferFolder = "mods";
  }

  async function doTransfer() {
    if (!transfer || !transferTo) return;
    const { copy } = transfer;
    const list = transfer.list || [transfer.mod];
    const target = app.engines.find((e) => e.path === transferTo);
    const targetName = target ? engineInfo(target).fullName : "otro motor";
    transferBusy = true;
    let ok = 0;
    for (const mod of list) {
      const c = target ? modCompat(mod, target.kind) : null;
      if (c?.level === "bad") {
        warnIncompatible(mod, copy ? "copiar" : "mover", targetName, c);
        if (app.settings.blockIncompatible) continue;
      }
      try {
        await api.transferMod({
          fromEngine: engine.path,
          fromFolder: folder,
          modId: mod.id,
          inDisabled: mod.in_disabled,
          toEngine: transferTo,
          toFolder: transferFolder,
          copy,
        });
        ok++;
        if (!copy) mods = mods.filter((m) => m !== mod);
      } catch (e) {
        toast(`${mod.title}: ${errorText(e)}`, "error");
      }
    }
    transferBusy = false;
    if (ok) {
      haptic("confirm");
      toast(`${copy ? "Copiado" : "Movido"}${ok > 1 ? `s ${ok} mods` : ""} a ${targetName}`);
      transfer = null;
      if (selecting) exitSelect();
      scan(true);
    }
  }

  function openTransferBatch(copy) {
    const list = [...pickedMods];
    if (!list.length) return;
    transfer = { mod: list[0], list, copy };
    transferTo = app.engines.find((e) => e.path !== engine.path)?.path || "";
    transferFolder = "mods";
  }

  async function batchExport() {
    const list = [...pickedMods];
    batchBusy = true;
    let ok = 0;
    for (const mod of list) {
      try {
        await api.exportMod(modPath(mod), dirs().exports);
        if (creatorOn() && app.settings.exportSheet) await writeFicha(mod).catch(() => {});
        ok++;
      } catch (e) {
        toast(`${mod.title}: ${errorText(e)}`, "error");
      }
    }
    batchBusy = false;
    haptic("confirm");
    toast(`${ok} mod(s) exportados a FunkVault/Exportados`);
    exitSelect();
  }

  async function batchCheck() {
    const list = [...pickedMods];
    batchBusy = true;
    let bad = 0;
    let fixable = 0;
    for (const mod of list) {
      const r = await api.checkMod(modPath(mod), false, backupFor(mod)).catch(() => null);
      if (!r) continue;
      bad += r.items.filter((i) => i.level === "bad").length;
      fixable += r.fixable;
    }
    batchBusy = false;
    toast(bad || fixable ? `Revisados ${list.length}: ${fixable} con arreglo, ${bad} con problemas. Ábrelos uno por uno para ver detalles.` : `Revisados ${list.length}: todo en orden`, bad ? "error" : "ok");
  }

  // Guardar la selección como perfil
  let selProfileOpen = $state(false);
  let selProfileName = $state("");
  async function saveSelectionProfile() {
    const name = selProfileName.trim();
    if (!name) return;
    const ids = pickedMods.map((m) => m.id);
    try {
      await saveProfile(engine.path, folder, name, ids);
      haptic("confirm");
      toast(`Perfil «${name}» con ${ids.length} mod(s)`);
      selProfileOpen = false;
      selProfileName = "";
      exitSelect();
    } catch (e) {
      toast(errorText(e), "error");
    }
  }

  // ---------- Arrastrar para cambiar el orden (rayitas) ----------
  let drag = $state(null); // { uid, from, to, dy }
  let dragStartY = 0;
  let dragStartScroll = 0;
  let dragRowH = 70;
  let dragRaf = 0;
  let dragPointerY = 0;

  function startDrag(e, mod, i) {
    if (!canOrder || filter !== "all" || query || selecting) return;
    e.stopPropagation();
    e.preventDefault();
    e.currentTarget.setPointerCapture?.(e.pointerId);
    const row = e.currentTarget.closest(".dragwrap");
    dragRowH = (row?.offsetHeight || 64) + 9;
    dragStartY = dragPointerY = e.clientY;
    dragStartScroll = listEl?.scrollTop || 0;
    drag = { uid: mod.uid, from: i, to: i, dy: 0 };
    document.body.classList.add("fv-dragging");
    haptic("heavy");
    cancelAnimationFrame(dragRaf);
    dragRaf = requestAnimationFrame(autoScroll);
  }

  function updateDrag() {
    if (!drag) return;
    const dy = dragPointerY - dragStartY + ((listEl?.scrollTop || 0) - dragStartScroll);
    const n = filtered.length;
    const to = Math.max(0, Math.min(n - 1, drag.from + Math.round(dy / dragRowH)));
    if (to !== drag.to) haptic();
    drag = { ...drag, dy, to };
  }

  function moveDrag(e) {
    if (!drag) return;
    dragPointerY = e.clientY;
    updateDrag();
  }

  // Si arrastras cerca de la orilla, la lista se mueve sola.
  function autoScroll() {
    if (!drag || !listEl) return;
    const r = listEl.getBoundingClientRect();
    const edge = 70;
    let v = 0;
    if (dragPointerY < r.top + edge) v = -Math.ceil((r.top + edge - dragPointerY) / 6);
    else if (dragPointerY > r.bottom - edge) v = Math.ceil((dragPointerY - (r.bottom - edge)) / 6);
    if (v) {
      listEl.scrollTop += v;
      updateDrag();
    }
    dragRaf = requestAnimationFrame(autoScroll);
  }

  async function endDrag() {
    if (!drag) return;
    cancelAnimationFrame(dragRaf);
    document.body.classList.remove("fv-dragging");
    const { from, to } = drag;
    drag = null;
    if (from === to) return;
    const list = [...mods];
    const [moved] = list.splice(from, 1);
    list.splice(to, 0, moved);
    mods = list;
    haptic("confirm");
    if (isVslice) return vsliceOrder(list, moved, to);
    try {
      await api.setModsOrder(engine.path, list.filter((m) => !m.in_disabled).map((m) => m.id));
      toast(`«${moved.title}» ahora va en el lugar ${to + 1}`);
    } catch (e) {
      toast(errorText(e), "error");
      load();
    }
  }

  function dragShift(i) {
    if (!drag) return 0;
    if (i === drag.from) return drag.dy;
    if (drag.from < drag.to && i > drag.from && i <= drag.to) return -dragRowH;
    if (drag.from > drag.to && i >= drag.to && i < drag.from) return dragRowH;
    return 0;
  }

  function openCompat(mod) {
    actionMod = null;
    compatMod = mod;
    const list = metaEngines(mod.meta);
    compatList = list.length ? [...list] : engine.kind !== "other" ? [engine.kind] : [];
    compatEngine = mod.meta?.engine || compatList[0] || "psych";
    compatVersion = mod.meta?.version || info.baseVersion || "";
    detection = null;
  }

  /** Toca un motor: lo agrega o lo quita de los compatibles. */
  function toggleCompat(k) {
    if (compatList.includes(k)) {
      compatList = compatList.filter((x) => x !== k);
      if (compatEngine === k) compatEngine = compatList[0] || "";
    } else {
      compatList = [...compatList, k];
      if (!compatEngine) compatEngine = k;
    }
  }

  async function detect() {
    detecting = true;
    try {
      detection = await api.detectMod(engine.path, folder, compatMod.id, compatMod.in_disabled);
      const suggest = suggestedEngines(detection.kind);
      if (suggest.length) {
        compatList = suggest;
        compatEngine = suggest[0];
      }
      if (detection.kind === "psych1" && !compatVersion) compatVersion = "1.0";
    } catch (e) {
      toast(errorText(e), "error");
    }
    detecting = false;
  }

  async function saveCompat() {
    const mod = compatMod;
    if (!compatList.length) {
      toast("Elige al menos un motor", "error");
      return;
    }
    const main = compatList.includes(compatEngine) ? compatEngine : compatList[0];
    const meta = {
      ...(mod.meta || {}),
      engine: main,
      engines: [main, ...compatList.filter((k) => k !== main)],
      version: compatVersion.trim(),
      ...(detection ? { kind: detection.kind } : {}),
      edited: Date.now(),
    };
    try {
      await api.setModMeta(engine.path, folder, mod.id, mod.in_disabled, meta);
      mod.meta = meta;
      compatMod = null;
      toast("Compatibilidad guardada");
    } catch (e) {
      toast(errorText(e), "error");
    }
  }

  async function writeFicha(mod) {
    const a = await api.auditMod(modPath(mod)).catch(() => null);
    const metaEngine = mod.meta?.engine ? engineStyle[mod.meta.engine]?.name : null;
    const text = buildFicha({
      title: mod.title,
      folder: mod.id,
      engineName: metaEngine || info.fullName,
      baseVersion: mod.meta?.version || info.baseVersion,
      fnfVersion: info.fnfVersion,
      audit: a,
      creator: app.settings.creatorName,
      description: mod.description,
    });
    const safe = mod.id.replace(/[\\/:*?"<>|]/g, "_");
    await api.writeText(`${dirs().exports}/${safe} - ficha.txt`, text);
    try {
      await navigator.clipboard.writeText(text);
    } catch {
      /* sin portapapeles */
    }
  }

  async function exportMod(mod) {
    actionMod = null;
    toast(`Comprimiendo ${mod.title}…`);
    try {
      const out = await api.exportMod(modPath(mod), dirs().exports);
      const ficha = creatorOn() && app.settings.exportSheet;
      if (ficha) await writeFicha(mod).catch((e) => toast("Ficha: " + errorText(e), "error"));
      toast(ficha ? "Exportado con ficha (copiada al portapapeles)" : "Guardado en FunkVault/Exportados", "ok", {
        label: "Compartir",
        run: () => api.native("shareFile", { path: out }).catch((e) => toast(errorText(e), "error")),
      });
    } catch (e) {
      toast(errorText(e), "error");
    }
  }

  let baseValue = $state("");
  // FNF oficial: carpeta de mods apagados
  let offChoice = $state(untrack(() => app.meta[engine.path]?.offDir || ""));
  let offCustom = $state("");
  function pickOff(name) {
    const n = String(name || "").trim().replace(/[\\/:*?"<>|]/g, "");
    haptic();
    offChoice = n;
    setEngineOffDir(engine, n);
    toast(n ? `Los mods apagados se van a «${n}»` : "La carpeta de apagados se detecta sola");
    load();
    scan(true);
  }
  let lookOpen = $state(false);

  function openSettings() {
    fnfValue = info.fnfVersion;
    baseValue = info.baseVersion;
    settingsOpen = true;
    loadApps();
  }

  function saveFnf() {
    setEngineFnf(engine, fnfValue.trim());
    setEngineBase(engine, baseValue.trim());
    toast("Versiones guardadas");
  }

  function pick(pkg) {
    setEngineApp(engine, pkg);
    pickerOpen = false;
    toast(pkg ? "App vinculada" : "Sin app vinculada");
  }

  async function play() {
    if (!info.app) return;
    try {
      await api.launchApp(info.app.package);
    } catch (e) {
      toast(errorText(e), "error");
    }
  }

  const compatEngines = ["psych", "pslice", "nova", "codename", "js", "vslice"];

  async function openProfiles() {
    profilesOpen = true;
    profileName = "";
    try {
      profiles = await listProfiles(engine.path, folder);
    } catch (e) {
      toast(errorText(e), "error");
    }
  }

  async function createProfile() {
    const name = profileName.trim();
    if (!name) return;
    const enabled = mods.filter((m) => m.enabled).map((m) => m.id);
    profiles = await saveProfile(engine.path, folder, name, enabled);
    profileName = "";
    toast(`Perfil «${name}» guardado (${enabled.length} activos)`);
  }

  async function applyProfile(p) {
    profileBusy = true;
    try {
      const r = await api.applyProfile(engine.path, folder, p.enabled);
      await load();
      scan(true);
      let msg = `Perfil «${p.name}»: ${r.changed} cambio(s)`;
      if (r.missing?.length) msg += ` · ${r.missing.length} mod(s) ya no están`;
      toast(msg, r.errors?.length ? "error" : "ok");
      profilesOpen = false;
    } catch (e) {
      toast(errorText(e), "error");
    }
    profileBusy = false;
  }

  async function removeProfile(p) {
    profiles = await deleteProfile(engine.path, folder, p.name);
  }

  async function openAudit(mod) {
    actionMod = null;
    auditMod = mod;
    audit = null;
    auditError = "";
    try {
      audit = await api.auditMod(modPath(mod));
    } catch (e) {
      auditError = errorText(e);
    }
  }

  const issueIco = { bad: "close", warn: "alert", info: "info" };
</script>

<div class="panel" style="--c:{info.style.color}; --g:{info.style.glow}" in:panelIn out:panelOut>
  {#if info.icon}<img class="backdrop" src={info.icon} alt="" />{/if}
  <div class="glow"></div>

  <header>
    <button class="round" onclick={close} aria-label="Volver">
      <Icon name="back" size={24} stroke={2.2} />
    </button>
    <span class="grow"></span>
    <button class="round" class:hunting onclick={() => (crashOpen = true)} aria-label="El juego se cierra">
      <Icon name="alert" size={21} />
    </button>
    <button class="round" onclick={openProfiles} aria-label="Perfiles de mods">
      <Icon name="layers" size={21} />
    </button>
    <button class="round" onclick={openSettings} aria-label="Ajustes del motor">
      <Icon name="settings" size={21} />
    </button>
  </header>

  <section class="hero">
    {#if info.icon}
      <img class="hero-icon" src={info.icon} alt="" />
    {:else}
      <div class="hero-icon letter">{info.style.label}</div>
    {/if}
    <div class="hero-text">
      <h2>{info.fullName}</h2>
      <div class="vers">
        {#if info.baseVersion}
          <button class="pill strong" onclick={openSettings}>{info.style.name === "Otro" ? "Base" : info.style.name} {info.baseVersion}</button>
        {:else}
          <button class="pill ask" onclick={openSettings}><Icon name="edit" size={11} stroke={2.6} /> Poner versión</button>
        {/if}
        {#if info.fnfVersion}<button class="pill" onclick={openSettings}>FNF {info.fnfVersion}</button>{/if}
        {#if usesList && folder === "mods"}<span class="pill">modsList.txt</span>{:else if isVslice && folder === "mods"}<span class="pill">orden por nombre</span>{/if}{#if vsBusy}<span class="pill"><Loader size={4} /> ordenando…</span>{/if}
      </div>
    </div>
  </section>

  <div class="stats">
    <div><b>{activeCount}</b><span>activos</span></div>
    <div><b>{mods.length - activeCount}</b><span>apagados</span></div>
    <div><b>{mods.length}</b><span>en total</span></div>
    {#if info.app}
      <button class="play btn-main" onclick={play}>
        <Icon name="play" size={18} />
        Jugar
      </button>
    {/if}
  </div>

  {#if soloHere}
    <div class="solo" in:fly={{ y: -8, duration: motion(250) }}>
      <Icon name="play" size={17} />
      <span>Probando <b>{soloHere.title}</b> solo</span>
      <button onclick={stopSolo}>Regresar como estaba</button>
    </div>
  {:else if hunting}
    <button class="solo hunt" onclick={() => (crashOpen = true)}>
      <Icon name="search" size={17} />
      <span>Buscando al mod que cierra el juego…</span>
      <b>Seguir</b>
    </button>
  {/if}

  {#if engine.folders.length > 1}
    <div class="tabs">
      {#each engine.folders as f}
        <button class:on={folder === f.name} onclick={() => (folder = f.name)}>{f.name}/</button>
      {/each}
    </div>
  {/if}

  {#if selecting}
    <div class="selbar" in:fly={{ y: -10, duration: motion(250) }}>
      <button class="sb-x" onclick={exitSelect} aria-label="Salir de la selección"><Icon name="close" size={20} /></button>
      <b>{picked.length} seleccionado(s)</b>
      <button class="sb-all" onclick={pickAll}><Icon name="checkAll" size={18} /> {picked.length === filtered.length ? "Ninguno" : "Todos"}</button>
    </div>
  {:else}
    <div class="toolbar">
      <div class="search">
        <Icon name="search" size={18} />
        <input placeholder="Buscar mod…" bind:value={query} />
        {#if query}<button class="x" onclick={() => (query = "")} aria-label="Quitar búsqueda"><Icon name="close" size={15} /></button>{/if}
      </div>
    </div>
    <div class="chips-row">
      {#each chips as c (c.id)}
        <button class="chip" class:on={filter === c.id} style={c.c ? `--chip:${c.c}` : ""} onclick={() => { filter = c.id; haptic(); }}>{c.label} <i>{c.n}</i></button>
      {/each}
    </div>
  {/if}

  <div class="list" use:pullRefresh={{ onRefresh: async () => { await load(); scan(true); }, scroller: listEl }} bind:this={listEl}>
    {#if needsAccess}
      <div class="access" in:fade={{ duration: motion(250) }}>
        <span class="acc-ico"><Icon name="folder" size={30} /></span>
        <h3>Dale acceso a la carpeta del juego</h3>
        <p>Los mods del FNF oficial viven en su carpeta de datos y Android no deja que otras apps entren solas. Se da una sola vez:</p>
        <ol>
          <li>Toca <b>Dar acceso</b>: se abre <b>FNF · Data Folder</b> (la carpeta que comparte el juego).</li>
          <li>Si se abre otra carpeta, toca el menú <b>≡</b> de arriba y elige <b>FNF · Data Folder</b>.</li>
          <li>Abajo toca <b>Usar esta carpeta</b> y luego <b>Permitir</b>.</li>
        </ol>
        <button class="btn btn-main full" onclick={grantAccess} disabled={granting}>
          {#if granting}<Loader size={6} color="#fff" />{:else}<Icon name="shield" size={18} /> Dar acceso{/if}
        </button>
        {#if accessHint}<p class="acc-hint" transition:slide={{ duration: motion(200) }}><Icon name="info" size={15} /> {accessHint}</p>{/if}
        {#if info.app}<button class="btn ghost full" onclick={play}><Icon name="play" size={16} /> Abrir el juego (crea la carpeta si no existe)</button>{/if}
      </div>
    {:else if loading}
      {#each [0, 1, 2, 3] as i}
        <div class="skel row-skel" style="animation-delay:{i * 90}ms"></div>
      {/each}
    {:else}
      {#if filtered.length === 0}
        <div in:fade={{ duration: motion(250) }}>
          {#if query || filter !== "all"}
            <Empty compact icon="search" title="Nada por aquí" text={query ? "No hay mods con ese nombre." : "No hay mods en este filtro."} action={{ label: "Ver todos", run: () => { query = ""; filter = "all"; } }} />
          {:else}
            <Empty icon="puzzle" title={`No hay mods en ${folder}/`} text="Bájalos desde Explorar o pega un enlace con el botón +." />
          {/if}
        </div>
      {/if}
      {#each filtered as mod, i (mod.uid)}
        {@const upd = updateFor(engine.path, folder, mod.id)}
        {@const isPicked = picked.includes(mod.uid)}
        <div class="mrow" class:still={drag} animate:flip={{ duration: drag ? 0 : motion(320) }} in:fly={{ y: 16, duration: motion(350), delay: motion(Math.min(i, 8) * 30) }} out:slide={{ duration: motion(250) }}>
          <div class="dragwrap" class:lifted={drag?.uid === mod.uid} class:moving={drag && drag.uid !== mod.uid} style="--sy:{dragShift(i)}px">
          <SwipeRow
            disabled={selecting || Boolean(drag)}
            right={{ icon: "power", label: mod.enabled ? "Apagar" : "Activar", color: mod.enabled ? "#a49dbf" : "var(--ok)", run: () => toggle(mod) }}
            left={{ icon: "trash", label: app.settings.useTrash ? "A la papelera" : "Borrar", color: "var(--danger)", run: () => askDelete(mod), remove: app.settings.useTrash }}
          >
            <div class="mod" class:off={!mod.enabled} class:picked={isPicked} class:selecting use:longPress={() => (selecting ? pickToggle(mod) : startSelect(mod))}>
              {#if selecting}
                <span class="check" class:on={isPicked}>{#if isPicked}<Icon name="check" size={15} stroke={3} />{/if}</span>
              {:else if canOrder && filter === "all" && !query}
                <span
                  class="grip-h"
                  role="button"
                  tabindex="-1"
                  aria-label="Arrastra para cambiar el orden"
                  onpointerdown={(e) => startDrag(e, mod, i)}
                  onpointermove={moveDrag}
                  onpointerup={endDrag}
                  onpointercancel={endDrag}
                >
                  <i></i><i></i><i></i>
                  <b>{i + 1}</b>
                </span>
              {/if}
              <button class="mod-main" onclick={() => (selecting ? pickToggle(mod) : (actionMod = mod))}>
                {#if mod.icon}
                  <img class="mod-icon" src={mod.icon} alt="" decoding="async" />
                {:else}
                  <div class="mod-icon letter">{mod.title.slice(0, 1).toUpperCase()}</div>
                {/if}
                <div class="mod-info">
                  <div class="mod-name">{mod.title}</div>
                  <div class="mod-sub">
                    {#if upd}<span class="tag upd"><Icon name="sparkle" size={11} stroke={2.6} />Nueva versión</span>{/if}
                    {#if compatLabel(mod)}
                      <span class="tag {modCompat(mod)?.level || ''}">{#if modCompat(mod) && modCompat(mod).level !== "ok"}<Icon name={levelIco[modCompat(mod).level]} size={11} stroke={3} />{/if}{compatLabel(mod)}</span>
                    {/if}
                    {#if mod.description}<span class="desc">{mod.description}</span>{:else if mod.title !== mod.id}<span class="desc">{mod.id}</span>{/if}
                  </div>
                </div>
              </button>
              {#if !selecting}
                <button class="switch" class:on={mod.enabled} onclick={() => toggle(mod)} disabled={busyId === mod.id} aria-label={mod.enabled ? "Desactivar" : "Activar"}>
                  <span></span>
                </button>
              {/if}
            </div>
          </SwipeRow>
          </div>
        </div>
      {/each}

      {#if mods.length > 1 && !selecting && filtered.length > 0}
        <p class="tip"><Icon name="hand" size={14} /> Desliza para prender o borrar · Mantén presionado para elegir varios{canOrder && filter === "all" && !query ? (isVslice ? " · Arrastra las rayitas para el orden de carga (gana el de más abajo)" : " · Arrastra las rayitas para cambiar el orden") : ""}</p>
      {/if}

      {#if hidden.length}
        <button class="hidden-note" onclick={() => (showHidden = !showHidden)}>
          {hidden.length} carpeta(s) de personalización ocultas (no son mods)
          <span class:open={showHidden}><Icon name="chevron" size={16} /></span>
        </button>
        {#if showHidden}
          <div class="hidden-list" transition:slide={{ duration: motion(250) }}>
            {#each hidden as h}<span>{h}/</span>{/each}
          </div>
        {/if}
      {/if}
    {/if}
  </div>

  {#if selecting}
    <div class="batch" in:fly={{ y: 80, duration: motion(320) }} out:fly={{ y: 80, duration: motion(200) }}>
      <div class="batch-scroll">
        <button onclick={() => batchToggle(true)} disabled={batchBusy || !picked.length}><Icon name="power" size={19} /><span>Activar</span></button>
        <button onclick={() => batchToggle(false)} disabled={batchBusy || !picked.length}><Icon name="pause" size={19} /><span>Apagar</span></button>
        {#if app.engines.length > 1}
          <button onclick={() => openTransferBatch(false)} disabled={batchBusy || !picked.length}><Icon name="move" size={19} /><span>Mover</span></button>
          <button onclick={() => openTransferBatch(true)} disabled={batchBusy || !picked.length}><Icon name="copy" size={19} /><span>Copiar</span></button>
        {/if}
        <button onclick={batchExport} disabled={batchBusy || !picked.length}><Icon name="box" size={19} /><span>Exportar</span></button>
        <button onclick={() => { selProfileOpen = true; selProfileName = ""; }} disabled={batchBusy || !picked.length}><Icon name="layers" size={19} /><span>Perfil</span></button>
        <button onclick={batchCheck} disabled={batchBusy || !picked.length}><Icon name="shield" size={19} /><span>Revisar</span></button>
        <button class="del" onclick={batchDelete} disabled={batchBusy || !picked.length}><Icon name="trash" size={19} /><span>Borrar</span></button>
      </div>
      {#if batchBusy}<span class="bb-load"><Loader size={6} /></span>{/if}
    </div>
  {/if}
</div>

<!-- Acciones de un mod -->
<Sheet open={Boolean(actionMod)} onClose={() => (actionMod = null)} title={actionMod?.title}>
  {#if actionMod}
    <p class="sheet-sub">Carpeta: {actionMod.id} · {actionMod.enabled ? "activo" : "apagado"}</p>
    <div class="menu">
      <button onclick={() => { const m = actionMod; actionMod = null; toggle(m); }}>
        <i><Icon name="power" size={18} /></i>{actionMod.enabled ? "Desactivar" : "Activar"}
      </button>
      <button onclick={() => openRename(actionMod)}><i><Icon name="edit" size={18} /></i>Renombrar carpeta</button>
      <button onclick={() => openCompat(actionMod)}><i><Icon name="puzzle" size={18} /></i>Compatibilidad (motor y versión)</button>
      <div class="row2">
        <button onclick={() => openTransfer(actionMod, false)}><i><Icon name="move" size={18} /></i>Mover a otro motor</button>
        <button onclick={() => openTransfer(actionMod, true)}><i><Icon name="copy" size={18} /></i>Copiar a otro motor</button>
      </div>
      <button onclick={() => exportMod(actionMod)}><i><Icon name="box" size={18} /></i>Exportar como .zip{creatorOn() && app.settings.exportSheet ? " + ficha" : ""}</button>
      {#if updateFor(engine.path, folder, actionMod.id)}
        {@const u = updateFor(engine.path, folder, actionMod.id)}
        <button class="accent-text" onclick={() => { actionMod = null; openUpdate(u); }}><i><Icon name="sparkle" size={18} /></i>Bajar la versión nueva</button>
      {/if}
      {#if actionMod.meta?.origin?.type === "gb"}
        <div class="row2">
          <button onclick={() => { const id = actionMod.meta.origin.id; actionMod = null; openLayer({ layer: "gbmod", id: Number(id) }); }}><i><Icon name="external" size={18} /></i>Ver en GameBanana</button>
          <button onclick={() => { const m = actionMod; actionMod = null; unlinkGb(m); }}><i><Icon name="close" size={18} /></i>No revisar versiones</button>
        </div>
      {:else if !actionMod.meta?.origin}
        <button onclick={() => { const m = actionMod; actionMod = null; gbLinkMods = [m]; }}><i><Icon name="bell" size={18} /></i>Avisarme de versiones nuevas (GameBanana)</button>
      {/if}
      <button onclick={() => openRepair(actionMod)}><i><Icon name="shield" size={18} /></i>Revisar y reparar archivos</button>
      {#if mods.filter((m) => m.enabled).length > 1 || !actionMod.enabled}
        <button onclick={() => testSolo(actionMod)}><i><Icon name="play" size={18} /></i>Probar solo este mod (apaga los demás un rato)</button>
      {/if}
      {#if creatorOn()}
        <p class="menu-label"><Icon name="wand" size={13} /> Modo creador</p>
        <button class="accent-text" onclick={() => openTools(actionMod)}><i><Icon name="sliders" size={18} /></i>Herramientas de porter</button>
        <button onclick={() => exploreMod(actionMod)}><i><Icon name="folderOpen" size={18} /></i>Ver y editar sus archivos</button>
        <button onclick={() => openAudit(actionMod)}><i><Icon name="wand" size={18} /></i>Revisar optimización</button>
        <button onclick={() => openPack(actionMod)}><i><Icon name="edit" size={18} /></i>Editar {isVslice ? "_polymod_meta.json" : "pack.json"}</button>
        <div class="row2">
          <button onclick={() => openCompare(actionMod)}><i><Icon name="compare" size={18} /></i>Comparar versiones</button>
          <button onclick={() => openPng(actionMod)}><i><Icon name="compress" size={18} /></i>Comprimir PNG</button>
        </div>
      {/if}
      <button class="danger-text" onclick={() => askDelete(actionMod)}><i><Icon name="trash" size={18} /></i>{app.settings.useTrash ? "Mandar a la papelera" : "Borrar"}</button>
    </div>
  {/if}
</Sheet>

<!-- Renombrar -->
<Sheet open={Boolean(renameMod)} onClose={() => (renameMod = null)} title="Renombrar mod">
  <input class="field" bind:value={renameValue} onkeydown={(e) => e.key === "Enter" && doRename()} />
  <p class="sheet-sub">Cambia el nombre de la carpeta{usesList ? " y su línea en modsList.txt" : ""}. Si el mod usa su nombre en scripts y deja de funcionar, regrésale su nombre.</p>
  <div class="row">
    <button class="btn ghost" onclick={() => (renameMod = null)}>Cancelar</button>
    <button class="btn btn-main" onclick={doRename}>Guardar</button>
  </div>
</Sheet>

<!-- Guardar selección como perfil -->
<Sheet open={selProfileOpen} onClose={() => (selProfileOpen = false)} title="Guardar como perfil">
  <p class="sheet-sub">Al aplicar este perfil quedan prendidos solo los {picked.length} mod(s) que elegiste.</p>
  <div class="row">
    <input class="field" bind:value={selProfileName} placeholder="Nombre del perfil" onkeydown={(e) => e.key === "Enter" && saveSelectionProfile()} />
    <button class="btn btn-main small" onclick={saveSelectionProfile} disabled={!selProfileName.trim()}>Guardar</button>
  </div>
</Sheet>

<!-- Borrar varios -->
<Sheet open={confirmBatch} onClose={() => (confirmBatch = false)} title={`¿Borrar ${picked.length} mod(s)?`}>
  <p class="sheet-sub">La papelera está apagada: se borran para siempre.</p>
  <div class="row">
    <button class="btn ghost" onclick={() => (confirmBatch = false)}>Cancelar</button>
    <button class="btn danger" onclick={batchDelete}>Borrar</button>
  </div>
</Sheet>

<!-- Editar pack.json (Modo creador) -->
<Sheet open={Boolean(packMod) && isVslice} onClose={() => { packMod = null; poly = null; }} title="Editar _polymod_meta.json">
  {#if packMod && isVslice}
    {#if !poly}
      <div class="loading-apps"><Loader /></div>
    {:else}
      {#if poly.isNew}<p class="sheet-sub">Este mod no lo tenía: sin este archivo el FNF oficial no lo carga. Se crea al guardar.</p>{/if}
      <p class="label">Título (se ve en el menú de mods)</p>
      <input class="field" bind:value={poly.title} placeholder={packMod.id} />
      <p class="label">Descripción</p>
      <textarea class="field area" bind:value={poly.description} rows="3" placeholder="Port por…"></textarea>
      <p class="label">Créditos (uno por línea: Nombre - rol)</p>
      <textarea class="field area" bind:value={poly.contributors} rows="3" placeholder={"LaloCF - Port\nAutor - Mod original"}></textarea>
      <div class="row">
        <div style="flex:1">
          <p class="label">Versión del mod</p>
          <input class="field" bind:value={poly.mod_version} placeholder="1.0.0" />
        </div>
        <div style="flex:1">
          <p class="label">api_version</p>
          <input class="field" bind:value={poly.api_version} placeholder="0.6.3" />
        </div>
      </div>
      <p class="sheet-sub">api_version tiene que coincidir con lo que pide tu versión del juego; si no, no lo carga.{poly.apiFrom === "ninguno" ? " No encontré otro mod con este archivo: puse uno común, revísalo." : poly.apiFrom ? ` Lo copié de «${poly.apiFrom}», que sí lo tiene.` : ""}</p>
      <button class="btn btn-main full" onclick={savePoly} disabled={packBusy}>{packBusy ? "Guardando…" : "Guardar _polymod_meta.json"}</button>
      <p class="sheet-sub">{packRaw ? "Se guarda una copia del anterior como _polymod_meta.json.bak. " : ""}Otros campos que tenga se respetan.</p>
    {/if}
  {/if}
</Sheet>

<Sheet open={Boolean(packMod) && !isVslice} onClose={() => (packMod = null)} title="Editar pack.json">
  {#if packMod && !isVslice}
    <div class="pack-prev" style="--pc:{pack.color}">
      {#if packMod.icon}<img src={packMod.icon} alt="" />{:else}<div class="letter">{(pack.name || packMod.id).slice(0, 1).toUpperCase()}</div>{/if}
      <div>
        <b>{pack.name || packMod.id}</b>
        <small>{pack.description || "Sin descripción"}</small>
      </div>
    </div>
    {#if packBusy && !pack.name}
      <div class="loading-apps"><Loader /></div>
    {:else}
      <p class="label">Nombre (se ve en el menú de mods)</p>
      <input class="field" bind:value={pack.name} placeholder={packMod.id} />
      <p class="label">Descripción</p>
      <textarea class="field area" bind:value={pack.description} rows="3" placeholder="Port por…"></textarea>
      <p class="label">Color del menú</p>
      <div class="color-row">
        <input type="color" bind:value={pack.color} />
        <span>{pack.color.toUpperCase()}</span>
      </div>
      <label class="check-row"><input type="checkbox" bind:checked={pack.restart} /> Reiniciar el juego al activarlo (restart)</label>
      <label class="check-row"><input type="checkbox" bind:checked={pack.runsGlobally} /> Scripts globales (runsGlobally)</label>
      <button class="btn btn-main full" onclick={savePack} disabled={packBusy}>{packBusy ? "Guardando…" : "Guardar pack.json"}</button>
      <p class="sheet-sub">Se guarda una copia del anterior como pack.json.bak. Otros campos que tenga se respetan.</p>
    {/if}
  {/if}
</Sheet>

<!-- Comparar versiones (Modo creador) -->
<Sheet open={Boolean(cmpMod)} onClose={() => (cmpMod = null)} title="Comparar versiones">
  {#if cmpMod}
    <p class="sheet-sub">Qué cambió entre otra copia del mod (antes) y «{cmpMod.title}» (ahora).</p>
    {#if !cmpList.length}
      <div class="loading-apps"><Loader label="Buscando mods…" /></div>
    {:else}
      <p class="label">Comparar con</p>
      <select class="field" bind:value={cmpOther}>
        <option value="">Elige el mod de antes…</option>
        {#each cmpList as o}<option value={o.path}>{o.label}</option>{/each}
      </select>
      <button class="btn btn-main full" onclick={runCompare} disabled={!cmpOther || cmpBusy}>
        {#if cmpBusy}<Loader size={6} color="#fff" />{:else}<Icon name="compare" size={17} /> Comparar{/if}
      </button>
    {/if}
    {#if cmpResult}
      <div class="audit-grid" transition:slide={{ duration: motion(220) }}>
        <div><b class="g">{cmpResult.added.length}</b><small>nuevos</small></div>
        <div><b class="y">{cmpResult.changed.length}</b><small>cambiados</small></div>
        <div><b class="r">{cmpResult.removed.length}</b><small>quitados</small></div>
        <div><b>{formatBytes(cmpResult.size_b)}</b><small>antes {formatBytes(cmpResult.size_a)}</small></div>
      </div>
      <div class="issues">
        {#each cmpResult.added.slice(0, 60) as f}<div class="issue ok-i"><Icon name="plus" size={15} stroke={2.6} /><span><b>{f.path}</b><small>Nuevo · {formatBytes(f.size_b)}</small></span></div>{/each}
        {#each cmpResult.changed.slice(0, 60) as f}<div class="issue warn"><Icon name="edit" size={15} stroke={2.4} /><span><b>{f.path}</b><small>{formatBytes(f.size_a)} → {formatBytes(f.size_b)}</small></span></div>{/each}
        {#each cmpResult.removed.slice(0, 60) as f}<div class="issue bad"><Icon name="close" size={15} stroke={2.6} /><span><b>{f.path}</b><small>Ya no está · {formatBytes(f.size_a)}</small></span></div>{/each}
        {#if !cmpResult.added.length && !cmpResult.changed.length && !cmpResult.removed.length}
          <p class="sheet-sub good"><Icon name="check" size={16} /> Son iguales ({cmpResult.same} archivos).</p>
        {/if}
      </div>
    {/if}
  {/if}
</Sheet>

<!-- Comprimir PNG (Modo creador) -->
<Sheet open={Boolean(pngMod)} onClose={() => !pngBusy && (pngMod = null)} title="Comprimir PNG">
  {#if pngMod}
    <p class="sheet-sub">Recomprime las imágenes de «{pngMod.title}» sin perder calidad (mismo tamaño y colores). Los originales se guardan en FunkVault/Respaldos/PNG originales.</p>
    {#if !pngOk}
      <p class="sheet-sub bad"><Icon name="alert" size={15} /> Esta compilación no trae el compresor de PNG.</p>
    {:else if pngResult}
      <div class="audit-grid">
        <div><b>{pngResult.improved}</b><small>de {pngResult.files} PNG</small></div>
        <div><b>{formatBytes(pngResult.before)}</b><small>antes</small></div>
        <div><b class="g">{formatBytes(pngResult.after)}</b><small>ahora</small></div>
        <div><b class="g">{pngResult.before ? Math.round((1 - pngResult.after / pngResult.before) * 100) : 0}%</b><small>menos</small></div>
      </div>
      <p class="sheet-sub good"><Icon name="check" size={16} /> Listo. Pruébalo en el juego; si algo se ve raro, regresa los originales desde Respaldos.</p>
    {:else}
      {#if pngBusy}
        <div class="prog"><i style="width:{pngProg.total ? (pngProg.done / pngProg.total) * 100 : 3}%"></i></div>
        <p class="sheet-sub center">{pngProg.done} de {pngProg.total || "…"} imágenes · puede tardar unos minutos</p>
      {/if}
      <button class="btn btn-main full" onclick={runPng} disabled={pngBusy}>
        {#if pngBusy}<Loader size={6} color="#fff" />{:else}<Icon name="compress" size={17} /> Comprimir ahora{/if}
      </button>
    {/if}
  {/if}
</Sheet>

<!-- Borrar -->
<Sheet open={Boolean(confirmMod)} onClose={() => (confirmMod = null)} title={`¿Borrar «${confirmMod?.title ?? ""}»?`}>
  <p class="sheet-sub">Se elimina la carpeta del mod para siempre. No se puede deshacer.</p>
  <div class="row">
    <button class="btn ghost" onclick={() => (confirmMod = null)}>Cancelar</button>
    <button class="btn danger" onclick={doDelete}>Borrar</button>
  </div>
</Sheet>

<!-- Mover / copiar -->
<Sheet open={Boolean(transfer)} onClose={() => (transfer = null)} title={transfer?.copy ? "Copiar a otro motor" : "Mover a otro motor"}>
  {#if transfer}
    <p class="sheet-sub">{transfer.list?.length > 1 ? `${transfer.list.length} mods` : `«${transfer.mod.title}»`} {transfer.copy ? "se copiará(n) (se queda también aquí)" : "se moverá(n) (deja de estar aquí)"}.</p>
    <EnginePicker bind:selected={transferTo} bind:folder={transferFolder} exclude={engine.path} modKind={transfer.mod.meta?.kind || null} />
    {#if transferTo}
      {@const target = app.engines.find((e) => e.path === transferTo)}
      {@const tc = target ? modCompat(transfer.mod, target.kind) : null}
      {#if tc?.level === "bad"}
        <p class="sheet-sub bad"><Icon name="alert" size={15} /> {tc.text}{app.settings.blockIncompatible ? " (bloqueado en Ajustes)" : ""}</p>
      {/if}
    {/if}
    <button class="btn btn-main full" disabled={!transferTo || transferBusy} onclick={doTransfer}>
      {transferBusy ? "Trabajando…" : transfer.copy ? "Copiar" : "Mover"}
    </button>
  {/if}
</Sheet>

<!-- Compatibilidad -->
<Sheet open={Boolean(compatMod)} onClose={() => (compatMod = null)} title="Compatibilidad del mod">
  {#if compatMod}
    <p class="sheet-sub">Se guarda dentro de la carpeta del mod (archivo .funkvault.json), así viaja con él si lo mueves.</p>
    <button class="btn ghost full" onclick={detect} disabled={detecting}>
      <Icon name="search" size={17} /> {detecting ? "Revisando archivos…" : "Detectar automáticamente"}
    </button>
    {#if detection}
      <div class="detect" transition:slide={{ duration: motion(220) }}>
        <b>{modKindLabel[detection.kind] || detection.kind}</b> · {detection.files} archivos · {formatBytes(detection.size)}
        {#if detection.signals.length}
          <ul>{#each detection.signals as s}<li>{s}</li>{/each}</ul>
        {/if}
      </div>
    {/if}
    <p class="label">Motores compatibles <small>(toca varios)</small></p>
    <div class="chips-select">
      {#each compatEngines as k}
        <button class:on={compatList.includes(k)} style="--c:{engineStyle[k].color}" onclick={() => toggleCompat(k)}>
          {#if compatList.includes(k)}<Icon name="check" size={13} stroke={3} />{/if}{engineStyle[k].name}
        </button>
      {/each}
    </div>
    {#if compatList.length > 1}
      <p class="label">Motor principal <small>(en el que debe ir)</small></p>
      <div class="chips-select">
        {#each compatList as k}
          <button class="main-pick" class:on={compatEngine === k} style="--c:{engineStyle[k].color}" onclick={() => (compatEngine = k)}>
            {#if compatEngine === k}<Icon name="star" size={13} stroke={2.6} />{/if}{engineStyle[k].name}
          </button>
        {/each}
      </div>
    {/if}
    <p class="sheet-sub">Si alguien activa o mueve el mod a un motor que no está marcado, FunkVault le avisa y lo deja en el registro.</p>
    <p class="label">Versión de la base principal</p>
    <input class="field" bind:value={compatVersion} placeholder="Ej. 1.0.4, 0.7.3…" />
    <button class="btn btn-main full" onclick={saveCompat}>Guardar</button>
  {/if}
</Sheet>

<!-- Ajustes del motor -->
<Sheet open={settingsOpen} onClose={() => (settingsOpen = false)} title="Ajustes del motor">
  <p class="label">App del juego</p>
  <button class="linked" onclick={() => { pickerOpen = true; settingsOpen = false; }}>
    {#if info.app}
      <img src={info.app.icon} alt="" />
      <div>
        <b>{info.app.label}</b>
        <small>{info.app.package} · v{info.app.version}{info.auto ? " · automático" : ""}</small>
      </div>
    {:else}
      <div class="letter small">?</div>
      <div><b>Sin vincular</b><small>Toca para elegir la app de este motor</small></div>
    {/if}
    <span class="chev"><Icon name="chevron" size={18} /></span>
  </button>

  <p class="label">Versión de {info.style.name === "Otro" ? "la base" : info.style.name}</p>
  <input class="field" bind:value={baseValue} placeholder={engine.kind === "psych" ? "Ej. 1.0.4" : "Ej. 0.7.4"} />
  {#if engine.kind === "psych"}
    <div class="chips-select vers-pick">
      {#each ["0.6.3", "0.7.3", "1.0", "1.0.4"] as v}<button class:on={baseValue === v} onclick={() => (baseValue = v)}>{v}</button>{/each}
    </div>
  {/if}
  <p class="label">Versión de FNF que usa</p>
  <input class="field" bind:value={fnfValue} placeholder="Ej. 0.2.8" />
  <button class="btn btn-main full" onclick={saveFnf}>Guardar versiones</button>
  {#if info.app?.version}<p class="sheet-sub">La app dice v{info.app.version}. Muchos ports de Psych traen ahí la versión de FNF, por eso puedes corregirla.</p>{/if}
  {#if engine.locked}
    <p class="label">Dónde quedan los mods apagados</p>
    <div class="chips-select vers-pick">
      <button class:on={!offChoice} onclick={() => pickOff("")}>Detectar sola</button>
      <button class:on={offChoice === "offmods"} onclick={() => pickOff("offmods")}>offmods</button>
      <button class:on={offChoice === "disabled-mods"} onclick={() => pickOff("disabled-mods")}>disabled-mods</button>
    </div>
    <div class="row">
      <input class="field" bind:value={offCustom} placeholder="Otro nombre de carpeta" />
      <button class="btn btn-main small" onclick={() => offCustom.trim() && pickOff(offCustom)} disabled={!offCustom.trim()}>Usar</button>
    </div>
    <p class="sheet-sub">Al apagar un mod aquí, se mueve a esa carpeta (al lado de mods) y el juego ya no lo ve. El menú de mods del juego beta guarda su propio prendido/apagado aparte.</p>
  {/if}
  {#if unlinked && mods.length}
    <button class="linked look-btn" onclick={() => { settingsOpen = false; gbLinkMods = mods.filter((m) => !m.meta?.origin); }}>
      <div class="letter small" style="background:#ffd34d;color:#2a1f00"><Icon name="bell" size={18} /></div>
      <div><b>Avisos de versiones nuevas</b><small>Busco tus {unlinked} mod(s) en GameBanana para avisarte cuando se actualicen</small></div>
      <span class="chev"><Icon name="chevron" size={18} /></span>
    </button>
  {/if}
  <button class="linked look-btn" onclick={() => { settingsOpen = false; lookOpen = true; }}>
    <div class="letter small" style="background:var(--c)"><Icon name="palette" size={18} /></div>
    <div><b>Personalizar tarjeta</b><small>Color, fondo (degradado, cristal, neón…) y colores del juego</small></div>
    <span class="chev"><Icon name="chevron" size={18} /></span>
  </button>
  <p class="sheet-sub">Carpeta: {engine.path}</p>
</Sheet>

<EngineLook {engine} open={lookOpen} onClose={() => (lookOpen = false)} />

<Sheet open={Boolean(vsAsk)} onClose={() => { vsAsk = null; load(); }} title="Ordenar mods del FNF oficial">
  <p class="sheet-sub">El FNF oficial carga los mods en orden alfabético por el nombre de su carpeta, y si dos cambian lo mismo, <b>gana el que carga al último</b> (el de más abajo).</p>
  <p class="sheet-sub">Para ordenarlos, FunkVault les pone un número al inicio de la carpeta (<b>01-</b>, <b>02-</b>…). El nombre que ves en el juego no cambia.</p>
  <p class="sheet-sub warn-line"><Icon name="alert" size={15} /> Si en el menú de mods del juego tenías alguno apagado, revísalo después: el juego puede verlos como nuevos.</p>
  <div class="row">
    <button class="btn ghost" onclick={() => { vsAsk = null; load(); }}>Cancelar</button>
    <button class="btn btn-main" onclick={acceptVsOrder}>Ordenar</button>
  </div>
</Sheet>

<GbLink {engine} {folder} mods={gbLinkMods} onClose={() => (gbLinkMods = null)} onLinked={() => (mods = [...mods])} />

<!-- Elegir app -->
<Sheet open={pickerOpen} onClose={() => (pickerOpen = false)} title="¿Qué app usa esta carpeta?">
  {#if app.appsLoading || !app.appsLoaded}
    <div class="loading-apps"><Loader label="Leyendo apps instaladas…" /></div>
  {:else}
    <div class="apps">
      <button class="app-row" onclick={() => pick(null)}>
        <div class="letter small"><Icon name="close" size={18} /></div>
        <div><b>Ninguna</b><small>Usar el ícono del motor</small></div>
      </button>
      {#each candidates as a (a.package)}
        <button class="app-row" class:sel={info.app?.package === a.package} onclick={() => pick(a.package)}>
          {#if a.icon}<img src={a.icon} alt="" />{:else}<div class="letter small">{a.label.slice(0, 1)}</div>{/if}
          <div><b>{a.label}</b><small>{a.package} · v{a.version}</small></div>
        </button>
      {/each}
    </div>
  {/if}
</Sheet>

<!-- Perfiles -->
<Sheet open={profilesOpen} onClose={() => (profilesOpen = false)} title="Perfiles de mods">
  <p class="sheet-sub">Guarda qué mods están activos y cámbialos de golpe (por ejemplo «Grabar», «Pruebas» o «Gama baja»).</p>
  <div class="row">
    <input class="field" bind:value={profileName} placeholder="Nombre del perfil" onkeydown={(e) => e.key === "Enter" && createProfile()} />
    <button class="btn btn-main small" onclick={createProfile} disabled={!profileName.trim()}>Guardar</button>
  </div>
  <p class="sheet-sub">Se guardan los {activeCount} mods activos de {folder}/.</p>
  <div class="profiles">
    {#each profiles as p (p.name)}
      <div class="profile">
        <button class="p-main" onclick={() => applyProfile(p)} disabled={profileBusy}>
          <span class="p-ico"><Icon name="layers" size={18} /></span>
          <span><b>{p.name}</b><small>{p.enabled.length} mods activos</small></span>
        </button>
        <button class="p-del" onclick={() => removeProfile(p)} aria-label="Borrar perfil"><Icon name="trash" size={17} /></button>
      </div>
    {:else}
      <p class="sheet-sub center">Todavía no hay perfiles en este motor.</p>
    {/each}
  </div>
</Sheet>

<!-- Revisar y reparar -->
<Sheet open={Boolean(repairMod)} onClose={() => (repairMod = null)} title="Revisar y reparar">
  {#if repairMod}
    <p class="sheet-sub">{repairMod.title}: revisa imágenes y audios dañados, JSON, scripts Lua (con el mismo revisor de LuaJIT que usa Psych), HScript y XML. Solo arregla si el archivo queda bien de verdad.</p>
    {#if repairError}
      <p class="sheet-sub bad">{repairError}</p>
    {:else if !repair}
      <div class="loading-apps"><Loader label="Revisando archivos…" /></div>
    {:else}
      <div class="audit-grid">
        <div><b>{repair.checked}</b><small>revisados de {repair.files}</small></div>
        <div><b>{repair.items.filter((i) => i.level === "bad").length}</b><small>dañados</small></div>
        <div><b>{repair.fixable}</b><small>con arreglo</small></div>
        <div><b>{repair.fixed}</b><small>arreglados</small></div>
      </div>
      {#if repair.items.length}
        <div class="issues">
          {#each repair.items as it}
            <div class="issue {it.level === 'fixed' || it.level === 'fixable' ? 'info' : it.level}">
              <Icon name={repairIco[it.level] || "info"} size={16} stroke={2.6} />
              <span><b>{it.path}</b><small>{repairLabel[it.level]}: {it.text}</small></span>
            </div>
          {/each}
        </div>
      {:else}
        <p class="sheet-sub good"><Icon name="check" size={16} /> Todo en orden: no encontré nada dañado.</p>
      {/if}
      {#if repair.fixable}
        <button class="btn btn-main full" onclick={doRepair} disabled={repairBusy}>
          <Icon name="wand" size={17} /> {repairBusy ? "Arreglando…" : `Arreglar ${repair.fixable} archivo(s)`}
        </button>
      {/if}
      <p class="sheet-sub">Los originales se guardan en FunkVault/Respaldos/Arreglos. Errores más grandes (lógica, archivos que faltan) hay que revisarlos a mano.</p>
    {/if}
  {/if}
</Sheet>

<!-- Revisión de optimización -->
<Sheet open={Boolean(auditMod)} onClose={() => (auditMod = null)} title="Revisar optimización">
  {#if auditMod}
    <p class="sheet-sub">{auditMod.title}</p>
    {#if auditError}
      <p class="sheet-sub bad">{auditError}</p>
    {:else if !audit}
      <div class="loading-apps"><Loader label="Revisando archivos…" /></div>
    {:else}
      <div class="audit-grid">
        <div><b>{formatBytes(audit.size)}</b><small>{audit.files} archivos</small></div>
        <div><b>{formatBytes(audit.images_size)}</b><small>{audit.images} imágenes</small></div>
        <div><b>{formatBytes(audit.audio_size)}</b><small>{audit.audio} audios</small></div>
        <div><b>{audit.shaders}</b><small>shaders</small></div>
      </div>
      {#if audit.issues.length}
        <div class="issues">
          {#each audit.issues as it}
            <div class="issue {it.level}">
              <Icon name={issueIco[it.level] || "info"} size={16} stroke={2.6} />
              <span><b>{it.path}</b><small>{it.text}</small></span>
              {#if /\.png$/i.test(it.path)}
                <button class="mini-act" onclick={() => prepareSprite(auditMod, it.path)} aria-label="Preparar para Spritesheet Generator"><Icon name="external" size={15} /></button>
              {/if}
            </div>
          {/each}
        </div>
      {:else}
        <p class="sheet-sub good"><Icon name="check" size={16} /> No encontré archivos pesados. Va bien para móvil.</p>
      {/if}
      <button class="btn ghost full" onclick={() => api.openUrl(WEB.spritesheet)}>
        <Icon name="external" size={17} /> Optimizar en Spritesheet Generator
      </button>
      <p class="sheet-sub">Toca <Icon name="external" size={12} /> en una imagen: se copian el PNG y su XML a FunkVault/Para editar para elegirlos rápido en la web.</p>
    {/if}
  {/if}
</Sheet>

{#if crashOpen}
  <CrashHunt {engine} {folder} onClose={() => { crashOpen = false; hunting = Boolean(getHunt(engine.path)); load(); scan(true); }} onChanged={() => { hunting = Boolean(getHunt(engine.path)); load(); }} />
{/if}

{#if toolsMod}
  <PorterTools
    mod={toolsMod}
    modPath={modPath(toolsMod)}
    {engine}
    onClose={() => (toolsMod = null)}
    onExplore={() => exploreMod(toolsMod)}
    onSprites={(tool) => (spriteOpen = { tool: typeof tool === "string" ? tool : "" })}
  />
{/if}

{#if workBusy}
  <div class="work-busy" transition:fade={{ duration: motion(160) }}><Loader label={workBusy} /></div>
{/if}

{#if explorerAt}
  <FileExplorer start={explorerAt} onClose={closeExplorer} />
{/if}

{#if spriteOpen}
  <SpriteTool tool={spriteOpen.tool} origin={toolsMod ? modPath(toolsMod) : ""} onClose={() => (spriteOpen = null)} />
{/if}

<style>
  .work-busy {
    position: fixed;
    inset: 0;
    z-index: 80;
    display: grid;
    place-items: center;
    background: rgba(8, 6, 14, 0.82);
  }

  .panel {
    position: fixed;
    inset: 0;
    z-index: 10;
    background: var(--panel);
    display: flex;
    flex-direction: column;
    padding: var(--top) 16px 0;
    overflow: hidden;
    will-change: transform;
  }

  .backdrop {
    position: absolute;
    top: -20%;
    left: -20%;
    width: 140%;
    height: 60%;
    object-fit: cover;
    filter: blur(60px) saturate(1.8);
    opacity: 0.3;
    pointer-events: none;
  }

  .glow {
    position: absolute;
    inset: 0 0 auto 0;
    height: 360px;
    background: radial-gradient(90% 100% at 50% 0%, var(--g), transparent 70%), linear-gradient(180deg, transparent 50%, var(--panel));
    pointer-events: none;
  }

  header {
    display: flex;
    justify-content: space-between;
    gap: 8px;
    padding: 8px 0;
    position: relative;
  }

  .round {
    width: 44px;
    height: 44px;
    border-radius: 15px;
    display: grid;
    place-items: center;
    background: rgba(12, 10, 20, 0.45);
    border: 1px solid var(--line);
  }

  .hero {
    display: flex;
    align-items: center;
    gap: 16px;
    padding: 8px 0 14px;
    position: relative;
    animation: rise 0.5s var(--ease) backwards;
  }

  .hero-icon {
    width: 76px;
    height: 76px;
    border-radius: 24px;
    flex: none;
    object-fit: cover;
    box-shadow: 0 14px 40px var(--g), 0 0 0 2px rgba(255, 255, 255, 0.1);
  }

  .letter {
    display: grid;
    place-items: center;
    font-weight: 900;
    color: #0b0912;
    background: var(--c, var(--accent));
  }

  .hero-text {
    flex: 1;
    min-width: 0;
  }

  h2 {
    margin: 0;
    font-size: 1.4rem;
    font-weight: 900;
    line-height: 1.15;
  }

  .vers {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
    margin-top: 8px;
  }

  .pill {
    font-size: 0.72rem;
    font-weight: 700;
    padding: 4px 10px;
    border-radius: 99px;
    background: rgba(255, 255, 255, 0.08);
    color: var(--muted);
  }

  .pill.strong {
    background: var(--c);
    color: #0b0912;
  }

  .round.hunting {
    color: var(--accent-2);
    border-color: var(--accent-2);
    animation: huntPulse 1.8s ease-in-out infinite;
  }

  @keyframes huntPulse {
    50% {
      box-shadow: 0 0 0 6px color-mix(in srgb, var(--accent-2) 20%, transparent);
    }
  }

  .solo {
    position: relative;
    display: flex;
    align-items: center;
    gap: 9px;
    width: 100%;
    margin-bottom: 10px;
    padding: 10px 10px 10px 14px;
    border-radius: 16px;
    text-align: left;
    color: var(--ok);
    background: color-mix(in srgb, var(--ok) 12%, transparent);
    border: 1px solid color-mix(in srgb, var(--ok) 35%, transparent);
    font-size: 0.84rem;
  }

  .solo span {
    flex: 1;
    min-width: 0;
    color: var(--text);
  }

  .solo button,
  .solo > b {
    padding: 8px 11px;
    border-radius: 11px;
    font-weight: 800;
    font-size: 0.76rem;
    color: #0b0912;
    background: var(--ok);
    white-space: nowrap;
  }

  .solo.hunt {
    color: var(--accent-2);
    background: color-mix(in srgb, var(--accent-2) 12%, transparent);
    border-color: color-mix(in srgb, var(--accent-2) 35%, transparent);
  }

  .solo.hunt > b {
    background: var(--accent-2);
  }

  .look-btn {
    margin-top: 14px;
  }

  .pill.ask {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    color: var(--c);
    background: color-mix(in srgb, var(--c) 14%, transparent);
    border: 1px dashed color-mix(in srgb, var(--c) 60%, transparent);
  }

  .vers-pick {
    margin: 8px 0 4px;
  }

  .access {
    margin: 6px 2px 20px;
    padding: 20px 18px;
    border-radius: 22px;
    background: linear-gradient(160deg, color-mix(in srgb, var(--c) 16%, transparent), rgba(255, 255, 255, 0.03));
    border: 1px solid color-mix(in srgb, var(--c) 35%, transparent);
    display: flex;
    flex-direction: column;
    gap: 10px;
  }

  .access h3 {
    margin: 4px 0 0;
    font-size: 1.12rem;
  }

  .access p,
  .access ol {
    margin: 0;
    color: var(--muted);
    font-size: 0.86rem;
    line-height: 1.5;
  }

  .access ol {
    padding-left: 20px;
  }

  .access b {
    color: var(--text);
  }

  .acc-ico {
    width: 56px;
    height: 56px;
    border-radius: 18px;
    display: grid;
    place-items: center;
    color: #0b0912;
    background: var(--c);
    box-shadow: 0 10px 30px var(--g);
    animation: accFloat 3s ease-in-out infinite;
  }

  @keyframes accFloat {
    50% {
      transform: translateY(-4px) rotate(-3deg);
    }
  }

  .acc-hint {
    display: flex;
    gap: 8px;
    align-items: flex-start;
    padding: 10px 12px;
    border-radius: 14px;
    background: rgba(250, 204, 21, 0.1);
    color: #fde68a !important;
  }

  .stats {
    position: relative;
    display: flex;
    gap: 8px;
    align-items: stretch;
    margin-bottom: 12px;
    animation: rise 0.5s var(--ease) 80ms backwards;
  }

  .stats div {
    flex: 1;
    padding: 10px 8px;
    border-radius: 16px;
    background: rgba(255, 255, 255, 0.05);
    border: 1px solid var(--line);
    text-align: center;
  }

  .stats b {
    display: block;
    font-size: 1.25rem;
    font-weight: 900;
    color: var(--c);
  }

  .stats span {
    font-size: 0.68rem;
    color: var(--muted);
  }

  .play {
    flex: 1.2;
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 6px;
    border-radius: 16px;
    font-size: 0.95rem;
  }

  .tabs {
    display: flex;
    gap: 8px;
    margin-bottom: 10px;
    position: relative;
  }

  .tabs button {
    flex: 1;
    padding: 10px;
    border-radius: 13px;
    background: var(--card);
    border: 1px solid var(--line);
    color: var(--muted);
    font-weight: 700;
  }

  .tabs button.on {
    color: #0b0912;
    background: var(--c);
    border-color: transparent;
  }

  .toolbar {
    position: relative;
    display: flex;
    gap: 8px;
  }

  .search {
    flex: 1;
    min-width: 0;
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 0 12px;
    border-radius: 14px;
    background: rgba(255, 255, 255, 0.05);
    border: 1px solid var(--line);
    color: var(--muted);
  }

  .search input {
    flex: 1;
    min-width: 0;
    background: none;
    border: none;
    outline: none;
    color: var(--text);
    padding: 12px 0;
  }

  .search .x {
    display: grid;
    place-items: center;
    color: var(--muted);
  }

  .chips-row {
    position: relative;
    margin-top: 10px;
  }

  .chip.on {
    --chip: var(--c);
  }

  .selbar {
    position: relative;
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 6px;
    border-radius: 16px;
    background: color-mix(in srgb, var(--c) 18%, #110e1a);
    border: 1px solid color-mix(in srgb, var(--c) 45%, transparent);
  }

  .selbar b {
    flex: 1;
  }

  .sb-x,
  .sb-all {
    display: flex;
    align-items: center;
    gap: 6px;
    padding: 9px 11px;
    border-radius: 12px;
    font-weight: 700;
    font-size: 0.85rem;
    background: rgba(255, 255, 255, 0.07);
  }

  .check {
    width: 24px;
    height: 24px;
    flex: none;
    border-radius: 8px;
    display: grid;
    place-items: center;
    border: 2px solid rgba(255, 255, 255, 0.25);
    transition: background 0.2s, border-color 0.2s, transform 0.3s var(--spring);
  }

  .check.on {
    color: #0b0912;
    background: var(--c);
    border-color: var(--c);
    transform: scale(1.1);
  }

  .mod.selecting {
    opacity: 1;
  }

  .mod.picked {
    border-color: var(--c) !important;
    background: color-mix(in srgb, var(--c) 16%, #110e1a) !important;
  }

  .dragwrap {
    position: relative;
    transform: translate3d(0, var(--sy), 0);
  }

  .dragwrap.moving {
    transition: transform 0.22s var(--ease);
  }

  .dragwrap.lifted {
    z-index: 5;
    transition: none;
  }

  .dragwrap.lifted :global(.mod) {
    transform: scale(1.03);
    border-color: var(--c) !important;
    box-shadow: 0 18px 40px rgba(0, 0, 0, 0.6), 0 0 0 1px var(--c);
  }

  .grip-h {
    flex: none;
    width: 26px;
    align-self: stretch;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 3px;
    touch-action: none;
    cursor: grab;
    color: var(--muted);
  }

  .grip-h i {
    display: block;
    width: 16px;
    height: 2.5px;
    border-radius: 3px;
    background: currentColor;
    opacity: 0.7;
  }

  .grip-h b {
    margin-top: 2px;
    font-size: 0.6rem;
    font-weight: 900;
    opacity: 0.8;
  }

  .dragwrap.lifted .grip-h {
    color: var(--c);
  }

  .tag.upd {
    color: #0b0912;
    background: var(--accent-3);
  }

  .tip {
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 6px;
    margin: 6px 0 0;
    font-size: 0.72rem;
    color: rgba(164, 157, 191, 0.75);
    text-align: center;
  }

  .batch {
    position: absolute;
    left: 14px;
    right: 14px;
    bottom: calc(var(--bottom) + 8px);
    z-index: 4;
    padding: 7px;
    border-radius: 22px;
    background: rgba(24, 19, 36, 0.96);
    border: 1px solid var(--line);
    box-shadow: 0 18px 44px rgba(0, 0, 0, 0.6);
  }

  .batch-scroll {
    display: flex;
    gap: 6px;
    overflow-x: auto;
    scrollbar-width: none;
  }

  .batch-scroll::-webkit-scrollbar {
    display: none;
  }

  .batch button {
    flex: 1 0 64px;
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 3px;
    padding: 9px 4px;
    border-radius: 15px;
    font-size: 0.75rem;
    font-weight: 800;
    color: var(--text);
    background: rgba(255, 255, 255, 0.05);
  }

  .batch button:disabled {
    opacity: 0.45;
  }

  .batch .del {
    color: var(--danger);
    background: rgba(255, 107, 122, 0.1);
  }

  .bb-load {
    position: absolute;
    top: -26px;
    left: 50%;
    transform: translateX(-50%);
    color: var(--c);
  }

  .menu-label {
    display: flex;
    align-items: center;
    gap: 6px;
    margin: 8px 4px 0;
    font-size: 0.7rem;
    font-weight: 800;
    text-transform: uppercase;
    letter-spacing: 0.8px;
    color: var(--accent);
  }

  .accent-text {
    color: var(--accent-3) !important;
  }

  .pack-prev {
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 12px;
    margin-bottom: 6px;
    border-radius: 16px;
    background: linear-gradient(90deg, color-mix(in srgb, var(--pc) 35%, transparent), rgba(255, 255, 255, 0.03));
    border: 1px solid color-mix(in srgb, var(--pc) 55%, transparent);
    transition: background 0.3s, border-color 0.3s;
  }

  .pack-prev img,
  .pack-prev .letter {
    width: 50px;
    height: 50px;
    border-radius: 14px;
    flex: none;
    object-fit: cover;
  }

  .pack-prev b,
  .pack-prev small {
    display: block;
  }

  .pack-prev small {
    color: var(--muted);
    font-size: 0.78rem;
    display: -webkit-box;
    -webkit-line-clamp: 2;
    line-clamp: 2;
    -webkit-box-orient: vertical;
    overflow: hidden;
  }

  .area {
    resize: vertical;
    min-height: 74px;
    font: inherit;
    user-select: text;
  }

  .color-row {
    display: flex;
    align-items: center;
    gap: 12px;
  }

  .color-row input {
    width: 54px;
    height: 40px;
    padding: 0;
    border: none;
    border-radius: 12px;
    background: none;
  }

  .color-row span {
    font-family: monospace;
    color: var(--muted);
  }

  .check-row {
    display: flex;
    align-items: center;
    gap: 10px;
    margin-top: 12px;
    font-size: 0.88rem;
  }

  .check-row input {
    width: 20px;
    height: 20px;
    accent-color: var(--accent);
  }

  b.g {
    color: var(--ok) !important;
  }

  b.y {
    color: var(--warn) !important;
  }

  b.r {
    color: var(--danger) !important;
  }

  .issue.ok-i {
    color: var(--ok);
  }

  .mini-act {
    flex: none;
    width: 32px;
    height: 32px;
    border-radius: 10px;
    display: grid;
    place-items: center;
    color: var(--accent);
    background: rgba(179, 136, 255, 0.12);
  }

  .prog {
    height: 8px;
    border-radius: 99px;
    overflow: hidden;
    background: rgba(255, 255, 255, 0.08);
    margin: 4px 0 8px;
  }

  .prog i {
    display: block;
    height: 100%;
    border-radius: 99px;
    background: linear-gradient(90deg, var(--accent-3), var(--accent), var(--accent-2));
    transition: width 0.3s var(--ease);
  }

  .list {
    flex: 1;
    overflow-y: auto;
    padding: 12px 0 calc(var(--bottom) + 24px);
    display: flex;
    flex-direction: column;
    gap: 9px;
    position: relative;
  }

  .row-skel {
    height: 68px;
    border-radius: 18px;
    flex: none;
  }

  /* Las filas que no se ven no se dibujan (mientras no se esté arrastrando). */
  .mrow:not(.still) {
    content-visibility: auto;
    contain-intrinsic-size: auto 80px;
  }

  .mod {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 9px 12px 9px 9px;
    border-radius: 18px;
    background: var(--surface-2);
    border: 1px solid var(--line);
    transition: border-color 0.3s, background 0.3s;
    position: relative;
    -webkit-touch-callout: none;
  }

  .mod.off > :global(*) {
    opacity: 0.5;
    transition: opacity 0.3s;
  }

  .mod.off > .switch,
  .mod.selecting > :global(*) {
    opacity: 1;
  }

  .mod:not(.off) {
    border-color: color-mix(in srgb, var(--c) 40%, transparent);
    background: linear-gradient(90deg, color-mix(in srgb, var(--c) 9%, #110e19), #110e19);
  }

  .prio {
    width: 20px;
    flex: none;
    text-align: center;
    font-size: 0.7rem;
    font-weight: 900;
    color: var(--muted);
  }

  .mod-main {
    flex: 1;
    min-width: 0;
    display: flex;
    align-items: center;
    gap: 12px;
    text-align: left;
  }

  .mod-main:active {
    transform: scale(0.98);
  }

  .mod-icon {
    width: 46px;
    height: 46px;
    border-radius: 13px;
    flex: none;
    object-fit: cover;
    background: rgba(255, 255, 255, 0.06);
  }

  .mod-info {
    flex: 1;
    min-width: 0;
  }

  .mod-name {
    font-weight: 700;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .mod-sub {
    display: flex;
    gap: 6px;
    align-items: center;
    margin-top: 3px;
    min-width: 0;
  }

  .tag {
    flex: none;
    font-size: 0.66rem;
    font-weight: 800;
    padding: 2px 7px;
    border-radius: 99px;
    background: rgba(74, 222, 128, 0.15);
    color: #bbf7d0;
  }

  .tag.warn {
    background: rgba(250, 204, 21, 0.15);
    color: #fef08a;
  }

  .tag.bad {
    background: rgba(255, 107, 122, 0.16);
    color: #fecaca;
  }

  .tag.unknown {
    background: rgba(148, 163, 184, 0.16);
    color: #cbd5e1;
  }

  .desc {
    font-size: 0.76rem;
    color: var(--muted);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .switch {
    flex: none;
    width: 52px;
    height: 30px;
    border-radius: 99px;
    background: rgba(255, 255, 255, 0.14);
    position: relative;
    transition: background 0.3s var(--ease), box-shadow 0.3s;
  }

  .switch span {
    position: absolute;
    top: 3px;
    left: 3px;
    width: 24px;
    height: 24px;
    border-radius: 50%;
    background: #fff;
    box-shadow: 0 2px 6px rgba(0, 0, 0, 0.35);
    transition: transform 0.4s var(--spring);
  }

  .switch.on {
    background: var(--c);
    box-shadow: 0 0 18px var(--g);
  }

  .switch.on span {
    transform: translateX(22px);
  }

  .switch:disabled {
    opacity: 0.5;
  }

  .hidden-note {
    display: flex;
    justify-content: space-between;
    align-items: center;
    padding: 12px 14px;
    border-radius: 14px;
    border: 1px dashed var(--line);
    color: var(--muted);
    font-size: 0.82rem;
    text-align: left;
  }

  .hidden-note span {
    transition: transform 0.3s var(--ease);
    font-size: 1.2rem;
  }

  .hidden-note span.open {
    transform: rotate(90deg);
  }

  .hidden-list {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
  }

  .hidden-list span {
    font-size: 0.75rem;
    padding: 4px 9px;
    border-radius: 99px;
    background: rgba(255, 255, 255, 0.05);
    color: var(--muted);
  }

  .empty {
    text-align: center;
    color: var(--muted);
    padding: 40px 20px;
  }

  /* Hojas */
  .sheet-sub {
    color: var(--muted);
    font-size: 0.85rem;
    line-height: 1.45;
    margin: 0 0 14px;
    word-break: break-word;
  }

  .menu {
    display: flex;
    flex-direction: column;
    gap: 8px;
  }

  .menu button {
    display: flex;
    align-items: center;
    gap: 12px;
    text-align: left;
    padding: 14px 16px;
    border-radius: 15px;
    background: var(--card-strong);
    font-weight: 700;
    font-size: 0.92rem;
  }

  .menu i {
    font-style: normal;
    width: 22px;
    color: var(--c);
    text-align: center;
  }

  .row2 {
    display: flex;
    gap: 8px;
  }

  .row2 button {
    flex: 1;
    font-size: 0.82rem;
    padding: 14px 12px;
  }

  .danger-text {
    color: var(--danger);
  }

  .field {
    width: 100%;
    flex: 1;
    min-width: 0;
    padding: 14px;
    border-radius: 14px;
    border: 1px solid var(--line);
    background: rgba(255, 255, 255, 0.05);
    color: var(--text);
    outline: none;
    margin-bottom: 12px;
  }

  .field:focus {
    border-color: var(--accent);
  }

  .row {
    display: flex;
    gap: 10px;
    align-items: flex-start;
  }

  .btn {
    flex: 1;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    gap: 8px;
    padding: 14px;
    border-radius: 14px;
    font-weight: 800;
  }

  .btn.full {
    width: 100%;
    margin-top: 12px;
  }

  .btn.small {
    flex: none;
    padding: 14px 18px;
  }

  .btn.ghost {
    background: var(--card-strong);
  }

  .btn.danger {
    background: var(--danger);
    color: #1a0b0b;
  }

  .btn:disabled {
    opacity: 0.45;
  }

  .label {
    margin: 14px 0 8px;
    font-size: 0.74rem;
    font-weight: 800;
    color: var(--muted);
    text-transform: uppercase;
    letter-spacing: 0.8px;
  }

  .detect {
    margin-top: 10px;
    padding: 12px;
    border-radius: 14px;
    background: rgba(46, 230, 255, 0.08);
    border: 1px solid rgba(46, 230, 255, 0.2);
    font-size: 0.85rem;
  }

  .detect ul {
    margin: 6px 0 0;
    padding-left: 18px;
    color: var(--muted);
    font-size: 0.78rem;
  }

  .chips-select {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
  }

  .chips-select button {
    padding: 9px 13px;
    border-radius: 99px;
    background: var(--card-strong);
    font-size: 0.82rem;
    font-weight: 700;
    border: 1px solid transparent;
  }

  .chips-select button.on {
    background: var(--c);
    color: #0b0912;
    box-shadow: 0 0 16px color-mix(in srgb, var(--c) 50%, transparent);
  }

  .linked,
  .app-row {
    width: 100%;
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 12px;
    border-radius: 15px;
    background: var(--card-strong);
    text-align: left;
    margin-bottom: 10px;
  }

  .app-row {
    margin-bottom: 8px;
    background: var(--card);
  }

  .app-row.sel {
    outline: 2px solid var(--accent);
  }

  .linked img,
  .app-row img,
  .letter.small {
    width: 42px;
    height: 42px;
    border-radius: 12px;
    flex: none;
  }

  .linked div,
  .app-row div {
    flex: 1;
    min-width: 0;
  }

  .linked b,
  .app-row b {
    display: block;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .linked small,
  .app-row small {
    display: block;
    color: var(--muted);
    font-size: 0.74rem;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .chev {
    font-size: 1.4rem;
    color: var(--muted);
  }

  .loading-apps {
    display: flex;
    align-items: center;
    gap: 12px;
    color: var(--muted);
    padding: 20px 0;
  }

  .spin {
    width: 22px;
    height: 22px;
    border-radius: 50%;
    border: 3px solid rgba(255, 255, 255, 0.12);
    border-top-color: var(--accent);
    animation: spin 0.8s linear infinite;
  }
  .grow {
    flex: 1;
  }

  .menu i,
  .detect-btn :global(.ico) {
    display: inline-grid;
    place-items: center;
  }

  .profiles {
    display: flex;
    flex-direction: column;
    gap: 8px;
    margin-top: 6px;
  }

  .profile {
    display: flex;
    gap: 8px;
  }

  .p-main {
    flex: 1;
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 12px;
    border-radius: 14px;
    text-align: left;
    background: rgba(255, 255, 255, 0.05);
    border: 1px solid var(--line);
  }

  .p-main b {
    display: block;
  }

  .p-main small {
    color: var(--muted);
    font-size: 0.76rem;
  }

  .p-ico {
    width: 36px;
    height: 36px;
    border-radius: 11px;
    display: grid;
    place-items: center;
    color: var(--c);
    background: rgba(255, 255, 255, 0.06);
  }

  .p-del {
    width: 46px;
    border-radius: 14px;
    display: grid;
    place-items: center;
    color: var(--danger);
    background: rgba(255, 107, 122, 0.08);
  }

  .center {
    text-align: center;
  }

  .audit-grid {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 8px;
    margin-bottom: 12px;
  }

  .audit-grid div {
    padding: 10px 12px;
    border-radius: 14px;
    background: rgba(255, 255, 255, 0.05);
  }

  .audit-grid b {
    display: block;
    font-size: 1.05rem;
  }

  .audit-grid small {
    color: var(--muted);
    font-size: 0.74rem;
  }

  .issues {
    display: flex;
    flex-direction: column;
    gap: 6px;
    max-height: 40vh;
    overflow-y: auto;
    margin-bottom: 12px;
  }

  .issue {
    display: flex;
    gap: 10px;
    align-items: flex-start;
    padding: 9px 11px;
    border-radius: 12px;
    background: rgba(255, 255, 255, 0.04);
  }

  .issue b {
    display: block;
    font-size: 0.78rem;
    word-break: break-all;
  }

  .issue small {
    color: var(--muted);
    font-size: 0.74rem;
  }

  .issue.bad {
    color: var(--danger);
  }

  .issue.warn {
    color: var(--warn);
  }

  .issue.info {
    color: var(--accent-3);
  }

  .issue span {
    color: var(--text);
  }

  .bad {
    color: var(--danger);
  }

  .good {
    display: flex;
    align-items: center;
    gap: 6px;
    color: var(--ok);
  }

  .chips-select button :global(.ico) {
    display: inline-block;
    vertical-align: -2px;
    margin-right: 4px;
  }

  .label small {
    text-transform: none;
    letter-spacing: 0;
    font-weight: 600;
  }

  .tag :global(.ico) {
    display: inline-block;
    vertical-align: -1px;
    margin-right: 3px;
  }

  @media (min-width: 760px) {
    .panel {
      padding-left: max(24px, calc((100vw - 900px) / 2));
      padding-right: max(24px, calc((100vw - 900px) / 2));
    }
  }

  .warn-line {
    display: flex;
    gap: 8px;
    align-items: flex-start;
    padding: 10px 12px;
    border-radius: 14px;
    background: rgba(255, 196, 0, 0.09);
    color: #ffd76b !important;
  }
</style>
