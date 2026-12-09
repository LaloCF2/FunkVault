<script>
  import { onMount } from "svelte";
  import Panel from "./Panel.svelte";
  import Sheet from "./Sheet.svelte";
  import Icon from "./Icon.svelte";
  import { api, errorText, formatBytes, timeAgo, onProgress } from "../lib/api.js";
  import { app, engineInfo, dirs, toast, scan } from "../lib/store.svelte.js";

  let { onClose } = $props();

  let list = $state([]);
  let loading = $state(true);
  let working = $state(null); // { id, label, done, total }
  let restoreItem = $state(null);
  let restoreInfo = $state(null);
  let restoreTo = $state("");
  let confirmDel = $state(null);
  let cfgList = $state([]);
  let cfgRestore = $state(null);

  async function refresh() {
    loading = true;
    try {
      const all = (await api.listDownloads(dirs().backups)) || [];
      list = all.filter((f) => f.kind === "zip");
      cfgList = all.filter((f) => /^FunkVault-ajustes.*\.json$/i.test(f.name)).sort((a, b) => b.modified - a.modified);
    } catch (e) {
      toast(errorText(e), "error");
    }
    loading = false;
  }

  onMount(() => {
    refresh();
    let stop = () => {};
    onProgress((p) => {
      if (working && p.id === working.id) {
        working.done = p.done;
        working.total = p.total;
      }
    }).then((f) => (stop = f));
    return () => stop();
  });

  async function backup(engine) {
    if (working) return;
    const name = engineInfo(engine).fullName;
    working = { id: "bk-" + Date.now(), label: `Respaldando ${name}`, done: 0, total: 0 };
    try {
      await api.backupEngine(working.id, engine.path, name, dirs().backups);
      toast(`Respaldo de ${name} listo`);
      refresh();
    } catch (e) {
      toast(errorText(e), "error");
    }
    working = null;
  }

  async function openRestore(item) {
    restoreItem = item;
    restoreInfo = null;
    restoreTo = app.engines[0]?.path || "";
    try {
      restoreInfo = await api.backupInfo(item.path);
      const match = app.engines.find((e) => e.id === restoreInfo?.folder || e.path.endsWith("/" + restoreInfo?.folder));
      if (match) restoreTo = match.path;
    } catch {
      restoreInfo = { unknown: true };
    }
  }

  async function doRestore() {
    const item = restoreItem;
    const engine = app.engines.find((e) => e.path === restoreTo);
    if (!item || !engine) return;
    restoreItem = null;
    working = { id: "rs-" + Date.now(), label: `Restaurando en ${engineInfo(engine).fullName}`, done: 0, total: 0 };
    try {
      const n = await api.restoreBackup(working.id, item.path, engine.path);
      toast(`Restaurado: ${n} archivos`);
      scan(true);
    } catch (e) {
      toast(errorText(e), "error");
    }
    working = null;
  }

  // ---------- Ajustes de FunkVault (colores, bases, favoritos, historial…) ----------
  const KEY = "funkvault.";
  // Lo que es de este celular o se vuelve a pedir solo no se respalda.
  const SKIP = /^(notifAsked|soloTest)$/;

  function stampNow() {
    const d = new Date();
    const p = (n) => String(n).padStart(2, "0");
    return `${d.getFullYear()}-${p(d.getMonth() + 1)}-${p(d.getDate())}_${p(d.getHours())}${p(d.getMinutes())}`;
  }

  async function saveSettings(quiet = false) {
    const data = {};
    for (let i = 0; i < localStorage.length; i++) {
      const k = localStorage.key(i);
      if (!k?.startsWith(KEY) || SKIP.test(k.slice(KEY.length))) continue;
      data[k.slice(KEY.length)] = localStorage.getItem(k);
    }
    const out = { app: "FunkVault", kind: "ajustes", version: 1, at: Date.now(), engines: app.engines.map((e) => e.path), data };
    const path = `${dirs().backups}/FunkVault-ajustes_${stampNow()}.json`;
    try {
      await api.fsWriteText(path, JSON.stringify(out));
      if (!quiet) toast("Ajustes guardados");
      refresh();
      return true;
    } catch (e) {
      toast(errorText(e), "error");
      return false;
    }
  }

  async function applySettings() {
    const item = cfgRestore;
    cfgRestore = null;
    try {
      const out = JSON.parse(await api.fsReadText(item.path));
      if (out?.app !== "FunkVault" || typeof out.data !== "object") throw new Error("Ese archivo no es un respaldo de ajustes de FunkVault");
      for (const [k, v] of Object.entries(out.data)) {
        if (typeof v === "string" && !SKIP.test(k)) localStorage.setItem(KEY + k, v);
      }
      toast("Ajustes restaurados: reiniciando…");
      setTimeout(() => location.reload(), 900);
    } catch (e) {
      toast(errorText(e), "error");
    }
  }

  // Todo de una: ajustes + un .zip por cada base.
  async function backupAll() {
    if (working) return;
    if (!(await saveSettings(true))) return;
    for (const engine of app.engines) await backup(engine);
    toast("Respaldo completo listo");
  }

  async function share(item) {
    try {
      await api.native("shareFile", { path: item.path });
    } catch (e) {
      toast(errorText(e), "error");
    }
  }

  async function doDelete() {
    const item = confirmDel;
    confirmDel = null;
    try {
      await api.deleteDownload(item.path);
      list = list.filter((x) => x !== item);
      cfgList = cfgList.filter((x) => x !== item);
      toast("Respaldo borrado");
    } catch (e) {
      toast(errorText(e), "error");
    }
  }

  function dateOf(ms) {
    try {
      return new Date(ms).toLocaleString("es-MX", { day: "numeric", month: "short", hour: "2-digit", minute: "2-digit" });
    } catch {
      return timeAgo(ms);
    }
  }
</script>

<Panel {onClose} title="Respaldos" subtitle="FunkVault/Respaldos">
  <p class="intro">Guarda tus ajustes y los mods de cada motor (con su modsList.txt) en un .zip. Sirve si cambias de móvil o algo se daña.</p>

  {#if working}
    <div class="working">
      <span class="spin-c"></span>
      <div>
        <b>{working.label}</b>
        <small>{working.total ? `${working.done} de ${working.total} archivos` : "Preparando…"}</small>
        <div class="bar"><span style="width:{working.total ? (working.done / working.total) * 100 : 4}%"></span></div>
      </div>
    </div>
  {/if}

  <h3>Ajustes de FunkVault</h3>
  <div class="cfg rise">
    <span class="f-ico"><Icon name="settings" size={20} /></span>
    <span class="e-info">
      <b>Colores, bases, favoritos e historial</b>
      <small>Un archivo chiquito (.json). No incluye los mods.</small>
    </span>
    <button class="go" onclick={() => saveSettings()} disabled={Boolean(working)}><Icon name="save" size={18} /> Guardar</button>
  </div>
  {#if app.engines.length}
    <button class="all" onclick={backupAll} disabled={Boolean(working)}><Icon name="shield" size={18} /> Respaldar todo (ajustes + todas las bases)</button>
  {/if}
  {#if cfgList.length}
    <div class="files">
      {#each cfgList.slice(0, 5) as item (item.path)}
        <div class="file">
          <span class="f-ico"><Icon name="settings" size={20} /></span>
          <span class="f-info">
            <b>Ajustes</b>
            <small>{formatBytes(item.size)} · {dateOf(item.modified)}</small>
          </span>
          <button class="mini" onclick={() => (cfgRestore = item)} aria-label="Restaurar"><Icon name="restore" size={18} /></button>
          <button class="mini" onclick={() => share(item)} aria-label="Compartir"><Icon name="share" size={18} /></button>
          <button class="mini danger" onclick={() => (confirmDel = item)} aria-label="Borrar"><Icon name="trash" size={18} /></button>
        </div>
      {/each}
    </div>
  {/if}

  <h3>Respaldar ahora</h3>
  <div class="engines">
    {#each app.engines as engine, i (engine.path)}
      {@const info = engineInfo(engine)}
      <div class="eng rise" style="--d:{i * 40}ms; --c:{info.style.color}">
        {#if info.icon}<img src={info.icon} alt="" />{:else}<span class="letter">{info.style.label}</span>{/if}
        <span class="e-info">
          <b>{info.fullName}</b>
          <small>{engine.folders.reduce((n, f) => n + f.enabled + f.disabled, 0)} mods</small>
        </span>
        <button class="go" onclick={() => backup(engine)} disabled={Boolean(working)}><Icon name="save" size={18} /> Respaldar</button>
      </div>
    {:else}
      <p class="muted">No hay motores para respaldar.</p>
    {/each}
  </div>

  <h3>Tus respaldos</h3>
  {#if loading}
    <div class="skel"></div>
  {:else if !list.length}
    <div class="empty"><Icon name="shield" size={30} /><span>Todavía no tienes respaldos.</span></div>
  {:else}
    <div class="files">
      {#each list as item (item.path)}
        <div class="file">
          <span class="f-ico"><Icon name="archive" size={20} /></span>
          <span class="f-info">
            <b>{item.name.replace(/\.zip$/i, "")}</b>
            <small>{formatBytes(item.size)} · {dateOf(item.modified)}</small>
          </span>
          <button class="mini" onclick={() => openRestore(item)} aria-label="Restaurar"><Icon name="restore" size={18} /></button>
          <button class="mini" onclick={() => share(item)} aria-label="Compartir"><Icon name="share" size={18} /></button>
          <button class="mini danger" onclick={() => (confirmDel = item)} aria-label="Borrar"><Icon name="trash" size={18} /></button>
        </div>
      {/each}
    </div>
  {/if}
</Panel>

<Sheet open={Boolean(restoreItem)} onClose={() => (restoreItem = null)} title="Restaurar respaldo">
  {#if restoreItem}
    <p class="sub">
      {#if restoreInfo?.engine}De <b>{restoreInfo.engine}</b> · {restoreInfo.files} archivos.{/if}
      Se copian los mods en el motor que elijas. Los archivos con el mismo nombre se reemplazan; no se borra nada más.
    </p>
    <div class="pick">
      {#each app.engines as engine (engine.path)}
        {@const info = engineInfo(engine)}
        <button class:on={restoreTo === engine.path} style="--c:{info.style.color}" onclick={() => (restoreTo = engine.path)}>
          <span class="dot"></span>{info.fullName}
        </button>
      {/each}
    </div>
    <button class="btn-main full" disabled={!restoreTo} onclick={doRestore}>Restaurar</button>
  {/if}
</Sheet>

<Sheet open={Boolean(cfgRestore)} onClose={() => (cfgRestore = null)} title="¿Restaurar estos ajustes?">
  <p class="sub">Se reemplazan tus ajustes de ahora (colores, bases agregadas, favoritos, historial). Los mods no se tocan. La app se reinicia sola.</p>
  <div class="row">
    <button class="ghost" onclick={() => (cfgRestore = null)}>Cancelar</button>
    <button class="del ok" onclick={applySettings}>Restaurar</button>
  </div>
</Sheet>

<Sheet open={Boolean(confirmDel)} onClose={() => (confirmDel = null)} title="¿Borrar este respaldo?">
  <p class="sub">{confirmDel?.name}</p>
  <div class="row">
    <button class="ghost" onclick={() => (confirmDel = null)}>Cancelar</button>
    <button class="del" onclick={doDelete}>Borrar</button>
  </div>
</Sheet>

<style>
  .intro {
    margin: 0 4px 6px;
    color: var(--muted);
    font-size: 0.86rem;
    line-height: 1.5;
  }

  h3 {
    margin: 20px 4px 10px;
    font-size: 0.75rem;
    text-transform: uppercase;
    letter-spacing: 1px;
    color: var(--muted);
  }

  .working {
    display: flex;
    gap: 12px;
    align-items: center;
    margin-top: 12px;
    padding: 14px;
    border-radius: 18px;
    background: rgba(46, 230, 255, 0.07);
    border: 1px solid rgba(46, 230, 255, 0.25);
  }

  .working > div {
    flex: 1;
    min-width: 0;
  }

  .working b {
    display: block;
  }

  .working small {
    color: var(--muted);
    font-size: 0.76rem;
  }

  .bar {
    height: 6px;
    margin-top: 8px;
    border-radius: 99px;
    background: rgba(255, 255, 255, 0.08);
    overflow: hidden;
  }

  .bar span {
    display: block;
    height: 100%;
    background: linear-gradient(90deg, var(--accent-3), var(--accent));
    transition: width 0.3s var(--ease);
  }

  .spin-c {
    width: 26px;
    height: 26px;
    flex: none;
    border-radius: 50%;
    border: 3px solid rgba(255, 255, 255, 0.12);
    border-top-color: var(--accent-3);
    animation: spin 0.9s linear infinite;
  }

  .engines,
  .files {
    display: flex;
    flex-direction: column;
    gap: 8px;
  }

  .cfg {
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 10px 10px 10px 12px;
    border-radius: 16px;
    background: linear-gradient(120deg, rgba(74, 222, 128, 0.08), var(--card));
    border: 1px solid var(--line);
  }

  .all {
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 8px;
    width: 100%;
    margin: 8px 0;
    padding: 12px;
    border-radius: 16px;
    font-weight: 800;
    color: var(--text);
    background: var(--card-strong);
    border: 1px solid var(--line);
    transition: transform 0.15s ease;
  }

  .all:active {
    transform: scale(0.98);
  }

  .all:disabled {
    opacity: 0.4;
  }

  .del.ok {
    color: #0b0912;
    background: linear-gradient(120deg, var(--ok), var(--accent-3));
  }

  .eng,
  .file {
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 10px 10px 10px 12px;
    border-radius: 16px;
    background: var(--card);
    border: 1px solid var(--line);
  }

  .eng img,
  .letter {
    width: 40px;
    height: 40px;
    flex: none;
    border-radius: 12px;
    object-fit: cover;
  }

  .letter {
    display: grid;
    place-items: center;
    font-weight: 900;
    color: #0b0912;
    background: var(--c);
  }

  .e-info,
  .f-info {
    flex: 1;
    min-width: 0;
  }

  .e-info b,
  .f-info b {
    display: block;
    font-size: 0.9rem;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .e-info small,
  .f-info small {
    color: var(--muted);
    font-size: 0.74rem;
  }

  .go {
    display: flex;
    align-items: center;
    gap: 6px;
    padding: 9px 12px;
    border-radius: 12px;
    font-weight: 800;
    font-size: 0.82rem;
    color: #0b0912;
    background: linear-gradient(120deg, var(--ok), var(--accent-3));
  }

  .go:disabled {
    opacity: 0.4;
  }

  .f-ico {
    width: 38px;
    height: 38px;
    flex: none;
    border-radius: 12px;
    display: grid;
    place-items: center;
    color: var(--ok);
    background: rgba(74, 222, 128, 0.1);
  }

  .mini {
    width: 38px;
    height: 38px;
    flex: none;
    border-radius: 11px;
    display: grid;
    place-items: center;
    background: rgba(255, 255, 255, 0.06);
  }

  .mini.danger {
    color: var(--danger);
  }

  .empty {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 8px;
    padding: 30px;
    border-radius: 18px;
    color: var(--muted);
    border: 1px dashed var(--line);
  }

  .skel {
    height: 64px;
    border-radius: 16px;
    background: var(--card);
  }

  .muted {
    color: var(--muted);
  }

  .sub {
    margin: 0 0 14px;
    color: var(--muted);
    font-size: 0.86rem;
    line-height: 1.5;
  }

  .sub b {
    color: var(--text);
  }

  .pick {
    display: flex;
    flex-direction: column;
    gap: 8px;
    margin-bottom: 14px;
  }

  .pick button {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 12px 14px;
    border-radius: 14px;
    text-align: left;
    font-weight: 700;
    background: var(--card);
    border: 1.5px solid var(--line);
  }

  .pick button.on {
    border-color: var(--c);
    background: color-mix(in srgb, var(--c) 12%, transparent);
  }

  .dot {
    width: 10px;
    height: 10px;
    border-radius: 50%;
    background: var(--c);
  }

  .full {
    width: 100%;
    padding: 14px;
    border-radius: 16px;
  }

  .row {
    display: flex;
    gap: 10px;
  }

  .row button {
    flex: 1;
    padding: 14px;
    border-radius: 14px;
    font-weight: 800;
  }

  .ghost {
    background: rgba(255, 255, 255, 0.07);
  }

  .del {
    color: #fff;
    background: var(--danger);
  }
</style>
