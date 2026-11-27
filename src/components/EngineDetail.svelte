<script>
  import { untrack } from "svelte";
  import { fly, fade, slide } from "svelte/transition";
  import { flip } from "svelte/animate";
  import { api, errorText, engineStyle, modKindLabel, formatBytes } from "../lib/api.js";
  import { app, engineInfo, toast, scan, loadApps, suggestedApps, setEngineApp, setEngineFnf, dirs, motion } from "../lib/store.svelte.js";
  import { checkCompat, metaCompat, metaEngines, suggestedEngines, engineNames } from "../lib/compat.js";
  import { log } from "../lib/api.js";
  import { onBack } from "../lib/back.js";
  import { panelIn, panelOut } from "../lib/anim.js";
  import { listProfiles, saveProfile, deleteProfile } from "../lib/profiles.js";
  import { buildFicha } from "../lib/ficha.js";
  import { WEB } from "../lib/config.js";
  import Sheet from "./Sheet.svelte";
  import EnginePicker from "./EnginePicker.svelte";
  import Icon from "./Icon.svelte";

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
  let folder = $state(engine.folders[0]?.name || "mods");
  let mods = $state([]);
  let hidden = $state([]);
  let usesList = $state(false);
  let showHidden = $state(false);
  let loading = $state(true);
  let busyId = $state("");
  let query = $state("");
  let filter = $state("all"); // all | on | off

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
  let pickerOpen = $state(false);
  let fnfValue = $state("");

  let filtered = $derived(
    mods.filter((m) => {
      const q = query.trim().toLowerCase();
      if (filter === "on" && !m.enabled) return false;
      if (filter === "off" && m.enabled) return false;
      return !q || m.title.toLowerCase().includes(q) || m.id.toLowerCase().includes(q);
    })
  );
  let activeCount = $derived(mods.filter((m) => m.enabled).length);
  let candidates = $derived(app.appsLoaded ? suggestedApps(engine) : []);
  let canOrder = $derived(usesList && folder === "mods");

  async function load() {
    loading = true;
    try {
      const res = await api.listMods(engine.path, folder);
      mods = res.mods.map((m, i) => ({ ...m, uid: `${folder}-${i}-${m.id}` }));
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
    return `${engine.path}/${mod.in_disabled ? "disabled-" + folder : folder}/${mod.id}`;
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
    if (app.settings.confirmDelete) confirmMod = mod;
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
      await api.deleteMod(engine.path, folder, mod.id, mod.in_disabled);
      mods = mods.filter((m) => m !== mod);
      toast(`Borrado: ${mod.title}`);
      scan(true);
    } catch (e) {
      toast(errorText(e), "error");
    }
    busyId = "";
  }

  function openTransfer(mod, copy) {
    actionMod = null;
    transfer = { mod, copy };
    transferTo = app.engines.find((e) => e.path !== engine.path)?.path || "";
    transferFolder = "mods";
  }

  async function doTransfer() {
    if (!transfer || !transferTo) return;
    const { mod, copy } = transfer;
    const target = app.engines.find((e) => e.path === transferTo);
    const c = target ? modCompat(mod, target.kind) : null;
    if (c?.level === "bad") {
      warnIncompatible(mod, copy ? "copiar" : "mover", engineInfo(target).fullName, c);
      if (app.settings.blockIncompatible) return;
    }
    transferBusy = true;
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
      const dest = app.engines.find((e) => e.path === transferTo);
      toast(`${copy ? "Copiado" : "Movido"} a ${dest ? engineInfo(dest).fullName : "otro motor"}`);
      transfer = null;
      if (!copy) mods = mods.filter((m) => m !== mod);
      scan(true);
    } catch (e) {
      toast(errorText(e), "error");
    }
    transferBusy = false;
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
      const ficha = app.settings.creatorMode && app.settings.exportSheet;
      if (ficha) await writeFicha(mod).catch((e) => toast("Ficha: " + errorText(e), "error"));
      toast(ficha ? "Exportado con ficha (copiada al portapapeles)" : "Guardado en FunkVault/Exportados", "ok", {
        label: "Compartir",
        run: () => api.native("shareFile", { path: out }).catch((e) => toast(errorText(e), "error")),
      });
    } catch (e) {
      toast(errorText(e), "error");
    }
  }

  function openSettings() {
    fnfValue = info.fnfVersion;
    settingsOpen = true;
    loadApps();
  }

  function saveFnf() {
    setEngineFnf(engine, fnfValue.trim());
    toast("Versión de FNF guardada");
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
        {#if info.baseVersion}<span class="pill strong">Base {info.baseVersion}</span>{/if}
        {#if info.fnfVersion}<span class="pill">FNF {info.fnfVersion}</span>{/if}
        {#if usesList && folder === "mods"}<span class="pill">modsList.txt</span>{/if}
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

  {#if engine.folders.length > 1}
    <div class="tabs">
      {#each engine.folders as f}
        <button class:on={folder === f.name} onclick={() => (folder = f.name)}>{f.name}/</button>
      {/each}
    </div>
  {/if}

  <div class="toolbar">
    <div class="search">
      <Icon name="search" size={18} />
      <input placeholder="Buscar mod…" bind:value={query} />
    </div>
    <div class="seg">
      <button class:on={filter === "all"} onclick={() => (filter = "all")}>Todos</button>
      <button class:on={filter === "on"} onclick={() => (filter = "on")}>On</button>
      <button class:on={filter === "off"} onclick={() => (filter = "off")}>Off</button>
    </div>
  </div>

  <div class="list">
    {#if loading}
      {#each [0, 1, 2, 3] as i}
        <div class="skel row-skel" style="animation-delay:{i * 90}ms"></div>
      {/each}
    {:else}
      {#if filtered.length === 0}
        <div class="empty" in:fade={{ duration: motion(250) }}>
          {query ? "No hay mods con ese nombre." : filter !== "all" ? "No hay mods en este filtro." : `No hay mods en ${folder}/ todavía.`}
        </div>
      {/if}
      {#each filtered as mod, i (mod.uid)}
        <div class="mod" class:off={!mod.enabled} animate:flip={{ duration: motion(320) }} in:fly={{ y: 16, duration: motion(350), delay: motion(Math.min(i, 8) * 30) }} out:slide={{ duration: motion(250) }}>
          {#if canOrder && filter === "all" && !query}<span class="prio">{i + 1}</span>{/if}
          <button class="mod-main" onclick={() => (actionMod = mod)}>
            {#if mod.icon}
              <img class="mod-icon" src={mod.icon} alt="" />
            {:else}
              <div class="mod-icon letter">{mod.title.slice(0, 1).toUpperCase()}</div>
            {/if}
            <div class="mod-info">
              <div class="mod-name">{mod.title}</div>
              <div class="mod-sub">
                {#if compatLabel(mod)}
                  <span class="tag {modCompat(mod)?.level || ''}">{#if modCompat(mod) && modCompat(mod).level !== "ok"}<Icon name={levelIco[modCompat(mod).level]} size={11} stroke={3} />{/if}{compatLabel(mod)}</span>
                {/if}
                {#if mod.description}<span class="desc">{mod.description}</span>{:else if mod.title !== mod.id}<span class="desc">{mod.id}</span>{/if}
              </div>
            </div>
          </button>
          <button class="switch" class:on={mod.enabled} onclick={() => toggle(mod)} disabled={busyId === mod.id} aria-label={mod.enabled ? "Desactivar" : "Activar"}>
            <span></span>
          </button>
        </div>
      {/each}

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
</div>

<!-- Acciones de un mod -->
<Sheet open={Boolean(actionMod)} onClose={() => (actionMod = null)} title={actionMod?.title}>
  {#if actionMod}
    <p class="sheet-sub">Carpeta: {actionMod.id} · {actionMod.enabled ? "activo" : "apagado"}</p>
    <div class="menu">
      <button onclick={() => { const m = actionMod; actionMod = null; toggle(m); }}>
        <i><Icon name="power" size={18} /></i>{actionMod.enabled ? "Desactivar" : "Activar"}
      </button>
      {#if canOrder && !actionMod.in_disabled}
        <div class="row2">
          <button onclick={() => priority(actionMod, -1)}><i><Icon name="up" size={18} /></i>Subir prioridad</button>
          <button onclick={() => priority(actionMod, 1)}><i><Icon name="down" size={18} /></i>Bajar prioridad</button>
        </div>
      {/if}
      <button onclick={() => openRename(actionMod)}><i><Icon name="edit" size={18} /></i>Renombrar carpeta</button>
      <button onclick={() => openCompat(actionMod)}><i><Icon name="puzzle" size={18} /></i>Compatibilidad (motor y versión)</button>
      <div class="row2">
        <button onclick={() => openTransfer(actionMod, false)}><i><Icon name="move" size={18} /></i>Mover a otro motor</button>
        <button onclick={() => openTransfer(actionMod, true)}><i><Icon name="copy" size={18} /></i>Copiar a otro motor</button>
      </div>
      <button onclick={() => exportMod(actionMod)}><i><Icon name="box" size={18} /></i>Exportar como .zip{app.settings.creatorMode && app.settings.exportSheet ? " + ficha" : ""}</button>
      <button onclick={() => openRepair(actionMod)}><i><Icon name="shield" size={18} /></i>Revisar y reparar archivos</button>
      {#if app.settings.creatorMode}
        <button onclick={() => openAudit(actionMod)}><i><Icon name="wand" size={18} /></i>Revisar optimización</button>
      {/if}
      <button class="danger-text" onclick={() => askDelete(actionMod)}><i><Icon name="trash" size={18} /></i>Borrar</button>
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
    <p class="sheet-sub">«{transfer.mod.title}» {transfer.copy ? "se copiará (se queda también aquí)" : "se moverá (deja de estar aquí)"}.</p>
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

  <p class="label">Versión de FNF que usa</p>
  <div class="row">
    <input class="field" bind:value={fnfValue} placeholder="Ej. 0.2.8" />
    <button class="btn btn-main small" onclick={saveFnf}>Guardar</button>
  </div>
  <p class="sheet-sub">Carpeta: {engine.path}</p>
</Sheet>

<!-- Elegir app -->
<Sheet open={pickerOpen} onClose={() => (pickerOpen = false)} title="¿Qué app usa esta carpeta?">
  {#if app.appsLoading || !app.appsLoaded}
    <div class="loading-apps"><div class="spin"></div> Leyendo apps instaladas…</div>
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
    <p class="sheet-sub">{repairMod.title}: busca archivos dañados, JSON con errores, scripts Lua con fallas comunes (!=, &&, ||, comentarios //) y XML sin cerrar.</p>
    {#if repairError}
      <p class="sheet-sub bad">{repairError}</p>
    {:else if !repair}
      <div class="loading-apps"><div class="spin"></div> Revisando {repairBusy ? "archivos…" : ""}</div>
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
      <div class="loading-apps"><div class="spin"></div> Revisando archivos…</div>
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
            </div>
          {/each}
        </div>
      {:else}
        <p class="sheet-sub good"><Icon name="check" size={16} /> No encontré archivos pesados. Va bien para móvil.</p>
      {/if}
      <button class="btn ghost full" onclick={() => api.openUrl(WEB.spritesheet)}>
        <Icon name="external" size={17} /> Optimizar en Spritesheet Generator
      </button>
    {/if}
  {/if}
</Sheet>

<style>
  .panel {
    position: fixed;
    inset: 0;
    z-index: 10;
    background: #08070e;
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
    background: radial-gradient(90% 100% at 50% 0%, var(--g), transparent 70%), linear-gradient(180deg, transparent 50%, #08070e);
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
    background: rgba(255, 255, 255, 0.07);
    border: 1px solid var(--line);
    backdrop-filter: blur(10px);
    -webkit-backdrop-filter: blur(10px);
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

  .seg {
    display: flex;
    padding: 3px;
    border-radius: 14px;
    background: rgba(255, 255, 255, 0.05);
    border: 1px solid var(--line);
  }

  .seg button {
    padding: 0 10px;
    border-radius: 11px;
    font-size: 0.78rem;
    font-weight: 700;
    color: var(--muted);
  }

  .seg button.on {
    background: var(--c);
    color: #0b0912;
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

  .mod {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 9px 12px 9px 9px;
    border-radius: 18px;
    background: rgba(255, 255, 255, 0.04);
    border: 1px solid var(--line);
    transition: opacity 0.3s, border-color 0.3s, background 0.3s;
    position: relative;
  }

  .mod.off {
    opacity: 0.5;
  }

  .mod:not(.off) {
    border-color: color-mix(in srgb, var(--c) 40%, transparent);
    background: linear-gradient(90deg, color-mix(in srgb, var(--c) 9%, transparent), rgba(255, 255, 255, 0.03));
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
</style>
