<script>
  import { untrack } from "svelte";
  import { slide, fade } from "svelte/transition";
  import { flip } from "svelte/animate";
  import { api, errorText, formatBytes, timeAgo, isTauri } from "../lib/api.js";
  import { app, dirs, toast, saveSettings } from "../lib/store.svelte.js";
  import { dl, refreshJobs, refreshLibrary, cancelJob, clearFinished, openFromLibrary, pauseJob, resumeJob, downloadNow, installFromDevice, restartJob, discardJob, applySlots, removeHistory, clearHistory, downloadLink } from "../lib/downloads.svelte.js";
  import SwipeRow from "./SwipeRow.svelte";
  import Empty from "./Empty.svelte";
  import Loader from "./Loader.svelte";
  import DownloadAnim from "./DownloadAnim.svelte";
  import { pullRefresh } from "../lib/gestures.js";
  import { removeFile } from "../lib/trash.js";
  import { haptic } from "../lib/haptics.js";
  import { installApk } from "../lib/importer.svelte.js";
  import Sheet from "./Sheet.svelte";
  import Icon from "./Icon.svelte";
  import Toggle from "./Toggle.svelte";
  import { setSetting, motion } from "../lib/store.svelte.js";

  let { visible = false } = $props();

  let selected = $state(null);
  let renaming = $state(false);
  let renameValue = $state("");
  let confirmDelete = $state(null);
  let notifOn = $state(true);
  let extracting = $state("");
  let jobMenu = $state(null);
  let showHistory = $state(false);

  function setSlots(n) {
    haptic();
    setSetting("downloadSlots", n);
    applySlots(n);
  }

  // Historial: solo lo que ya no está en Guardados (para no repetir).
  let history = $derived(dl.history.filter((h) => !dl.library.some((f) => f.path === h.path)));

  let queue = $derived(dl.jobs.filter((j) => j.status === "queued" || j.status === "running" || j.status === "paused" || j.status === "waiting"));
  let finishedJobs = $derived(dl.jobs.filter((j) => j.status === "error" || j.status === "cancelled"));

  const kindIcon = { zip: "box", "7z": "archive", rar: "archive", apk: "android", folder: "folder", other: "file" };
  const isArchive = (k) => k === "zip" || k === "7z" || (k === "rar" && app.rar);
  const kindLabel = { zip: "ZIP", "7z": "7Z", rar: "RAR", apk: "APK", folder: "Carpeta", other: "Archivo" };

  $effect(() => {
    if (visible) untrack(() => {
      refreshLibrary();
      refreshJobs();
      checkNotif();
    });
  });

  async function checkNotif() {
    if (!isTauri) return;
    try {
      const r = await api.native("notificationsEnabled");
      notifOn = r?.enabled !== false;
    } catch {
      notifOn = true;
    }
  }

  async function enableNotif() {
    await api.native("requestNotifications").catch(() => {});
    setTimeout(checkNotif, 1500);
  }

  function eta(j) {
    if (!j.speed || !j.total || j.done >= j.total) return "";
    const s = Math.round((j.total - j.done) / j.speed);
    if (s < 60) return `${s} s`;
    if (s < 3600) return `${Math.round(s / 60)} min`;
    return `${(s / 3600).toFixed(1)} h`;
  }

  function pct(j) {
    return j.total ? Math.min(100, Math.round((j.done / j.total) * 100)) : 0;
  }

  function act(item) {
    selected = item;
    renaming = false;
  }

  async function install(item) {
    selected = null;
    if (item.kind === "apk") {
      await installApk(item.path);
    } else {
      openFromLibrary(item.path, item.name);
    }
  }

  async function extractHere(item) {
    selected = null;
    const stem = item.name.replace(/\.(zip|7z|rar)$/i, "");
    extracting = item.path;
    toast(`Descomprimiendo ${item.name}…`);
    try {
      await api.extractAll("lib-" + Date.now(), item.path, `${dirs().downloads}/${stem}`);
      toast(`Listo: carpeta «${stem}» en Descargas`);
      refreshLibrary();
    } catch (e) {
      toast(errorText(e), "error");
    }
    extracting = "";
  }

  async function doRename() {
    const item = selected;
    const name = renameValue.trim();
    if (!item || !name || name === item.name) {
      renaming = false;
      return;
    }
    try {
      await api.renameDownload(item.path, name);
      selected = null;
      refreshLibrary();
    } catch (e) {
      toast(errorText(e), "error");
    }
  }

  function askDelete(item) {
    selected = null;
    // Con papelera se puede deshacer; sin ella se pregunta antes.
    if (!app.settings.useTrash && app.settings.confirmDelete) confirmDelete = item;
    else {
      confirmDelete = item;
      doDelete();
    }
  }

  async function doDelete() {
    const item = confirmDelete;
    confirmDelete = null;
    if (!item) return;
    try {
      await removeFile(item, {
        after: () => (dl.library = dl.library.filter((i) => i.path !== item.path)),
        undone: () => refreshLibrary(),
      });
    } catch (e) {
      toast(errorText(e), "error");
    }
  }

  function share(item) {
    selected = null;
    api.native("shareFile", { path: item.path }).catch((e) => toast(errorText(e), "error"));
  }

  let totalSize = $derived(dl.library.reduce((n, i) => n + (i.size || 0), 0));
</script>

<main use:pullRefresh={{ onRefresh: async () => { refreshJobs(); await refreshLibrary(); } }}>
  <header class="rise">
    <h1>Descargas</h1>
    <p>Se bajan en segundo plano, {app.settings.downloadSlots > 1 ? `hasta ${app.settings.downloadSlots} a la vez` : "de una en una"}. Si pausas, cancelas o se corta, al reintentar sigue donde se quedó. Quedan en <b>FunkVault/Descargas</b>.</p>
  </header>

  <button class="from-device rise" style="--d:40ms" onclick={installFromDevice}>
    <span class="fd-ico"><Icon name="folderOpen" size={22} /></span>
    <span class="fd-txt"><b>Instalar desde archivo</b><small>Elige un .zip, .7z{app.rar ? ", .rar" : ""} o .apk de tu celular: detecto si es de Psych, V-Slice u otra base</small></span>
    <Icon name="chevron" size={18} />
  </button>

  {#if !notifOn}
    <button class="notif rise" onclick={enableNotif}>
      <Icon name="bell" size={18} /> Activa las notificaciones para ver el progreso aunque salgas de la app
    </button>
  {/if}

  {#if queue.length}
    <section class="queue">
      <h3>En curso</h3>
      {#each queue as j (j.id)}
        <div animate:flip={{ duration: motion(300) }} in:slide={{ duration: motion(250) }} out:slide={{ duration: motion(250) }}>
          <SwipeRow left={{ icon: "close", label: "Cancelar", color: "var(--danger)", run: () => cancelJob(j.id), remove: true }}>
            <div class="job" class:running={j.status === "running"} class:paused={j.status === "paused"}>
              <div class="job-top">
                <span class="job-ico">
                  {#if j.status === "running"}<DownloadAnim size={22} progress={j.total ? j.done / j.total : null} />
                  {:else if j.status === "paused"}<Icon name="pause" size={20} stroke={2.6} />
                  {:else if j.status === "waiting"}<Icon name="globe" size={20} />
                  {:else}<Loader size={5} />{/if}
                </span>
                <div class="job-info">
                  <b>{j.title}</b>
                  <small>
                    {#if j.status === "queued"}{j.wifiOnly ? "En cola · solo con Wi-Fi" : "En cola…"}
                    {:else if j.status === "waiting"}Esperando Wi-Fi para no gastar tus datos
                    {:else if j.status === "paused"}En pausa · {formatBytes(j.done)}{j.total ? ` de ${formatBytes(j.total)} · ${pct(j)}%` : ""}
                    {:else if j.total}{formatBytes(j.done)} de {formatBytes(j.total)} · {pct(j)}%{#if j.speed} · {formatBytes(j.speed)}/s{/if}{#if eta(j)} · faltan {eta(j)}{/if}{#if j.conns > 1} · {j.conns} conexiones{/if}
                    {:else}{formatBytes(j.done)}{#if j.speed} · {formatBytes(j.speed)}/s{/if}{/if}
                  </small>
                </div>
                {#if j.status === "running"}
                  <button class="jbtn" onclick={() => { haptic(); pauseJob(j.id); }} aria-label="Pausar"><Icon name="pause" size={17} stroke={2.6} /></button>
                {:else if j.status === "paused"}
                  <button class="jbtn play" onclick={() => { haptic(); resumeJob(j.id); }} aria-label="Reanudar"><Icon name="play" size={16} /></button>
                {:else if j.status === "waiting" || (j.status === "queued" && j.wifiOnly)}
                  <button class="jbtn now" onclick={() => { haptic(); downloadNow(j.id); }} aria-label="Bajar ya con datos">Bajar ya</button>
                {/if}
                <button class="cancel" onclick={() => cancelJob(j.id)} aria-label="Cancelar"><Icon name="close" size={16} /></button>
              </div>
              <div class="bar" class:indet={j.status === "running" && !j.total} class:paused={j.status === "paused"}>
                <i style="width:{j.status === 'queued' ? 0 : j.total ? pct(j) : 30}%"></i>
              </div>
            </div>
          </SwipeRow>
        </div>
      {/each}
    </section>
  {/if}

  {#if finishedJobs.length}
    <section class="queue">
      <div class="h3row">
        <h3>Con problemas</h3>
        <button class="link" onclick={clearFinished}>Limpiar</button>
      </div>
      {#each finishedJobs as j (j.id)}
        <div class="job failed" transition:slide={{ duration: motion(250) }}>
          <div class="job-top">
            <div class="job-info">
              <b>{j.title}</b>
              <small>{j.status === "cancelled" ? "Cancelada" : j.error}{#if j.done > 0} · lleva {formatBytes(j.done)}{j.total ? ` de ${formatBytes(j.total)}` : ""}{/if}</small>
            </div>
            <button class="retry" onclick={() => { haptic(); resumeJob(j.id); }}><Icon name="refresh" size={15} stroke={2.6} /> {j.done > 0 ? "Seguir" : "Reintentar"}</button>
            <button class="cancel" onclick={() => { haptic(); jobMenu = j; }} aria-label="Más opciones"><Icon name="tune" size={16} /></button>
          </div>
          {#if j.done > 0 && j.total}
            <div class="bar paused"><i style="width:{pct(j)}%"></i></div>
          {/if}
        </div>
      {/each}
    </section>
  {/if}

  <section>
    <div class="h3row">
      <h3>Guardados · {dl.library.length} · {formatBytes(totalSize)}</h3>
      <button class="link" onclick={refreshLibrary}>{#if dl.libLoading}<Loader size={5} />{:else}Actualizar{/if}</button>
    </div>

    <div class="lib">
      {#each dl.library as item, i (item.path)}
        <div animate:flip={{ duration: motion(300) }} out:slide={{ duration: motion(220) }}>
          <SwipeRow
            right={isArchive(item.kind) || item.kind === "apk" ? { icon: item.kind === "apk" ? "android" : "bolt", label: item.kind === "apk" ? "Instalar" : "Usar", color: "var(--accent-3)", run: () => install(item) } : null}
            left={{ icon: "trash", label: app.settings.useTrash ? "A la papelera" : "Borrar", color: "var(--danger)", run: () => askDelete(item), remove: app.settings.useTrash }}
          >
            <button class="file" style="--d:{Math.min(i, 10) * 40}ms" onclick={() => act(item)}>
              <span class="ficon {item.kind}"><Icon name={kindIcon[item.kind] || "file"} size={22} /></span>
              <div class="finfo">
                <b>{item.name}</b>
                <small>{kindLabel[item.kind]} · {formatBytes(item.size)} · {timeAgo(item.modified)}</small>
              </div>
              {#if extracting === item.path}
                <Loader size={5} />
              {:else if isArchive(item.kind) || item.kind === "apk"}
                <span class="go" role="presentation" onclick={(e) => { e.stopPropagation(); install(item); }}>
                  {item.kind === "apk" ? "Instalar" : "Usar"}
                </span>
              {/if}
            </button>
          </SwipeRow>
        </div>
      {:else}
        {#if dl.libLoading}
          {#each [0, 1, 2] as k}<div class="skel lib-skel" style="animation-delay:{k * 100}ms"></div>{/each}
        {:else}
          <Empty icon="download" title="Todavía no hay descargas" text="Busca mods en Explorar, comparte un enlace con FunkVault o toca el botón + para pegar uno." />
        {/if}
      {/each}
    </div>
    {#if dl.library.length}
      <p class="tip">Desliza un archivo a la derecha para usarlo o a la izquierda para borrarlo</p>
    {/if}
  </section>

  {#if history.length}
    <section>
      <div class="h3row">
        <button class="link hist-toggle" onclick={() => { haptic(); showHistory = !showHistory; }}>
          <h3>Historial · {history.length}</h3>
          <span class="chev" class:open={showHistory}><Icon name="chevron" size={16} /></span>
        </button>
        {#if showHistory}<button class="link" onclick={clearHistory}>Borrar historial</button>{/if}
      </div>
      {#if showHistory}
        <div class="lib" transition:slide={{ duration: motion(250) }}>
          {#each history as h (h.id)}
            <div class="file hist" out:slide={{ duration: motion(200) }}>
              <span class="ficon other"><Icon name="history" size={20} /></span>
              <div class="finfo">
                <b>{h.title}</b>
                <small>{h.name}{h.size ? ` · ${formatBytes(h.size)}` : ""} · {timeAgo(h.at)}</small>
              </div>
              {#if h.url}
                <button class="go" onclick={() => { haptic(); downloadLink(h.url, h.title); }}>Bajar otra vez</button>
              {/if}
              <button class="cancel" onclick={() => removeHistory(h.id)} aria-label="Quitar del historial"><Icon name="close" size={15} /></button>
            </div>
          {/each}
        </div>
      {/if}
    </section>
  {/if}

  <div class="setting">
    <div class="slots">
      <span class="slots-l"><Icon name="download" size={18} /><span><b>Descargas a la vez</b><small>Más a la vez reparte tu internet entre ellas</small></span></span>
      <div class="seg">
        {#each [1, 2, 3] as n}
          <button class:on={app.settings.downloadSlots === n} onclick={() => setSlots(n)}>{n}</button>
        {/each}
      </div>
    </div>
    <Toggle icon="trash" label="Borrar el archivo después de instalar" checked={app.settings.deleteAfterInstall} onChange={(v) => setSetting("deleteAfterInstall", v)} />
  </div>
</main>

<Sheet open={Boolean(jobMenu)} onClose={() => (jobMenu = null)} title={jobMenu?.title}>
  {#if jobMenu}
    <p class="sub">{jobMenu.done > 0 ? `Lleva ${formatBytes(jobMenu.done)}${jobMenu.total ? ` de ${formatBytes(jobMenu.total)}` : ""} guardado.` : "Todavía no se bajó nada."}</p>
    <div class="menu">
      <button class="primary" onclick={() => { const id = jobMenu.id; jobMenu = null; resumeJob(id); }}><i><Icon name="refresh" size={18} /></i>{jobMenu.done > 0 ? "Seguir donde se quedó" : "Reintentar"}</button>
      {#if jobMenu.done > 0}
        <button onclick={() => { const id = jobMenu.id; jobMenu = null; restartJob(id); }}><i><Icon name="undo" size={18} /></i>Empezar de cero</button>
      {/if}
      <button class="danger" onclick={() => { const id = jobMenu.id; jobMenu = null; discardJob(id); }}><i><Icon name="trash" size={18} /></i>Quitar y borrar lo bajado</button>
    </div>
  {/if}
</Sheet>
<Sheet open={Boolean(selected)} onClose={() => (selected = null)} title={selected?.name}>
  {#if selected}
    <p class="sub">{kindLabel[selected.kind]} · {formatBytes(selected.size)} · {timeAgo(selected.modified)}</p>
    {#if renaming}
      <input class="field" bind:value={renameValue} onkeydown={(e) => e.key === "Enter" && doRename()} />
      <div class="row">
        <button class="btn ghost" onclick={() => (renaming = false)}>Cancelar</button>
        <button class="btn btn-main" onclick={doRename}>Guardar</button>
      </div>
    {:else}
      <div class="menu">
        {#if isArchive(selected.kind)}
          <button class="primary" onclick={() => install(selected)}><i><Icon name="bolt" size={18} /></i>Instalar mods en un motor</button>
          <button onclick={() => extractHere(selected)}><i><Icon name="folderOpen" size={18} /></i>Descomprimir todo aquí</button>
        {:else if selected.kind === "apk"}
          <button class="primary" onclick={() => install(selected)}><i><Icon name="android" size={18} /></i>Instalar APK</button>
        {:else if selected.kind === "rar"}
          <p class="sub">Esta versión de FunkVault no extrae .rar. Extráelo con otra app (por ejemplo ZArchiver) o busca la versión .zip.</p>
        {/if}
        {#if selected.kind !== "folder"}
          <button onclick={() => share(selected)}><i><Icon name="share" size={18} /></i>Compartir</button>
        {/if}
        <button onclick={() => { renaming = true; renameValue = selected.name; }}><i><Icon name="edit" size={18} /></i>Renombrar</button>
        <button class="danger-text" onclick={() => askDelete(selected)}><i><Icon name="trash" size={18} /></i>{app.settings.useTrash ? "Mandar a la papelera" : "Borrar"}</button>
      </div>
    {/if}
  {/if}
</Sheet>

<Sheet open={Boolean(confirmDelete)} onClose={() => (confirmDelete = null)} title={`¿Borrar «${confirmDelete?.name ?? ""}»?`}>
  <p class="sub">Se elimina de FunkVault/Descargas. Los mods que ya instalaste no se tocan.</p>
  <div class="row">
    <button class="btn ghost" onclick={() => (confirmDelete = null)}>Cancelar</button>
    <button class="btn danger" onclick={doDelete}>Borrar</button>
  </div>
</Sheet>

<style>
  .job-ico {
    width: 36px;
    height: 36px;
    flex: none;
    border-radius: 12px;
    display: grid;
    place-items: center;
    color: var(--accent-3);
    background: rgba(46, 230, 255, 0.1);
  }

  .job.paused .job-ico {
    color: var(--warn);
    background: rgba(250, 204, 21, 0.1);
  }

  .jbtn {
    width: 34px;
    height: 34px;
    flex: none;
    border-radius: 11px;
    display: grid;
    place-items: center;
    background: rgba(255, 255, 255, 0.07);
  }

  .jbtn.play {
    color: #0b0912;
    background: var(--ok);
  }

  .jbtn.now {
    width: auto;
    padding: 0 11px;
    font-size: 0.72rem;
    font-weight: 800;
    color: #0b0912;
    background: var(--accent-3);
  }

  .bar.paused i {
    background: var(--warn) !important;
    animation: none !important;
  }

  .retry {
    flex: none;
    display: flex;
    align-items: center;
    gap: 5px;
    padding: 8px 11px;
    border-radius: 11px;
    font-size: 0.78rem;
    font-weight: 800;
    color: #0b0912;
    background: var(--accent-3);
  }

  .job.failed .bar {
    margin-top: 10px;
  }

  .hist-toggle {
    display: flex;
    align-items: center;
    gap: 6px;
    padding: 0;
  }

  .hist-toggle h3 {
    margin: 0;
  }

  .chev {
    display: grid;
    transition: transform 0.3s var(--spring, ease);
  }

  .chev.open {
    transform: rotate(90deg);
  }

  .file.hist {
    cursor: default;
  }

  .file.hist .go {
    flex: none;
  }

  .slots {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 10px;
    padding: 12px 14px;
    border-bottom: 1px solid var(--line);
  }

  .slots-l {
    display: flex;
    align-items: center;
    gap: 12px;
    min-width: 0;
  }

  .slots-l span {
    display: grid;
  }

  .slots-l small {
    color: var(--muted);
    font-size: 0.72rem;
  }

  .seg {
    flex: none;
    display: flex;
    gap: 4px;
    padding: 3px;
    border-radius: 12px;
    background: rgba(255, 255, 255, 0.06);
  }

  .seg button {
    width: 34px;
    padding: 7px 0;
    border-radius: 9px;
    font-weight: 800;
    color: var(--muted);
    transition:
      background 0.25s,
      color 0.25s,
      transform 0.25s var(--spring, ease);
  }

  .seg button.on {
    color: #0b0912;
    background: var(--accent-3);
    transform: scale(1.05);
  }

  .menu button.danger {
    color: var(--danger);
  }

  .lib-skel {
    height: 64px;
    border-radius: 18px;
  }

  .tip {
    margin: 10px 0 0;
    text-align: center;
    font-size: 0.72rem;
    color: rgba(164, 157, 191, 0.75);
  }

  main {
    padding: var(--top) 16px calc(var(--bottom) + 100px);
    max-width: 680px;
    margin: 0 auto;
  }

  .from-device {
    width: 100%;
    display: flex;
    align-items: center;
    gap: 12px;
    margin-bottom: 14px;
    padding: 14px;
    border-radius: 20px;
    text-align: left;
    background: linear-gradient(120deg, color-mix(in srgb, var(--warn) 16%, transparent), var(--card));
    border: 1px solid color-mix(in srgb, var(--warn) 35%, transparent);
  }

  .fd-ico {
    width: 46px;
    height: 46px;
    flex: none;
    border-radius: 15px;
    display: grid;
    place-items: center;
    color: #0b0912;
    background: var(--warn);
  }

  .fd-txt {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 2px;
  }

  .fd-txt small {
    color: var(--muted);
    font-size: 0.76rem;
    line-height: 1.35;
  }

  header {
    padding: 14px 4px 10px;
  }

  h1 {
    margin: 0;
    font-size: 2.2rem;
    font-weight: 900;
    letter-spacing: -0.8px;
    background: linear-gradient(90deg, #fff, var(--fnf-green));
    -webkit-background-clip: text;
    background-clip: text;
    color: transparent;
  }

  header p {
    margin: 6px 0 0;
    color: var(--muted);
    font-size: 0.86rem;
    line-height: 1.45;
  }

  header b {
    color: var(--text);
  }

  .notif {
    width: 100%;
    margin: 6px 0 4px;
    padding: 13px 14px;
    border-radius: 16px;
    text-align: left;
    background: rgba(250, 204, 21, 0.1);
    border: 1px solid rgba(250, 204, 21, 0.3);
    color: #fef08a;
    font-size: 0.85rem;
    font-weight: 600;
    display: flex;
    align-items: center;
    gap: 10px;
  }

  h3 {
    margin: 18px 4px 10px;
    font-size: 0.74rem;
    font-weight: 800;
    color: var(--muted);
    text-transform: uppercase;
    letter-spacing: 0.8px;
  }

  .h3row {
    display: flex;
    justify-content: space-between;
    align-items: center;
  }

  .link {
    color: var(--accent);
    font-weight: 700;
    font-size: 0.82rem;
    padding: 6px;
  }

  .queue {
    display: flex;
    flex-direction: column;
    gap: 10px;
  }

  .job {
    padding: 14px;
    border-radius: 18px;
    background:
      linear-gradient(#110e1a, #110e1a) padding-box,
      linear-gradient(120deg, var(--accent-3), transparent 60%) border-box;
    border: 1px solid transparent;
  }

  .job.running {
    box-shadow: 0 0 26px rgba(46, 230, 255, 0.15);
  }

  .job.failed {
    background: rgba(255, 107, 122, 0.08);
    border: 1px solid rgba(255, 107, 122, 0.25);
    display: flex;
    flex-direction: column;
    gap: 3px;
  }

  .job.failed small {
    color: #fecaca;
    font-size: 0.78rem;
  }

  .job-top {
    display: flex;
    align-items: center;
    gap: 10px;
  }

  .job-info {
    flex: 1;
    min-width: 0;
  }

  .job-info b {
    display: block;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .job-info small {
    color: var(--muted);
    font-size: 0.78rem;
  }

  .cancel {
    display: grid;
    place-items: center;
    width: 34px;
    height: 34px;
    border-radius: 11px;
    background: var(--card-strong);
    color: var(--muted);
  }

  .bar {
    margin-top: 10px;
    height: 8px;
    border-radius: 9px;
    background: rgba(255, 255, 255, 0.07);
    overflow: hidden;
  }

  .bar i {
    display: block;
    height: 100%;
    border-radius: 9px;
    background:
      repeating-linear-gradient(45deg, rgba(255, 255, 255, 0.18) 0 10px, transparent 10px 20px),
      linear-gradient(90deg, var(--accent-3), var(--accent), var(--accent-2));
    background-size: 28px 28px, 100% 100%;
    animation: stripes 0.8s linear infinite;
    transition: width 0.5s var(--ease);
  }

  .bar.indet i {
    animation: stripes 0.8s linear infinite, slidebar 1.3s ease-in-out infinite;
  }

  @keyframes stripes {
    to {
      background-position: 28px 0, 0 0;
    }
  }

  @keyframes slidebar {
    from {
      transform: translateX(-100%);
    }
    to {
      transform: translateX(340%);
    }
  }

  .lib {
    display: flex;
    flex-direction: column;
    gap: 8px;
  }

  .file {
    width: 100%;
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 12px;
    border-radius: 16px;
    background: var(--surface-2);
    border: 1px solid var(--line);
    text-align: left;
    animation: rise 0.5s var(--ease) backwards;
    animation-delay: var(--d);
  }

  .ficon {
    width: 44px;
    height: 44px;
    flex: none;
    border-radius: 13px;
    display: grid;
    place-items: center;
    color: var(--accent);
    background: rgba(179, 136, 255, 0.14);
  }

  .ficon.apk {
    background: rgba(18, 250, 5, 0.12);
  }

  .ficon.rar {
    background: rgba(255, 107, 122, 0.12);
  }

  .finfo {
    flex: 1;
    min-width: 0;
  }

  .finfo b {
    display: block;
    font-size: 0.9rem;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .finfo small {
    color: var(--muted);
    font-size: 0.74rem;
  }

  .go {
    flex: none;
    padding: 8px 14px;
    border-radius: 12px;
    font-size: 0.8rem;
    font-weight: 800;
    color: #0b0912;
    background: linear-gradient(120deg, var(--accent-3), var(--accent));
  }


  .empty {
    text-align: center;
    color: var(--muted);
    padding: 40px 20px;
    line-height: 1.5;
    border-radius: 20px;
    border: 1px dashed var(--line);
  }


  .big {
    display: grid;
    place-items: center;
    color: var(--accent-3);
    margin-bottom: 8px;
  }

  .setting {
    margin-top: 18px;
    overflow: hidden;
    border-radius: 16px;
    background: rgba(255, 255, 255, 0.04);
    border: 1px solid var(--line);
    font-size: 0.86rem;
  }


  .sub {
    color: var(--muted);
    font-size: 0.85rem;
    line-height: 1.45;
    margin: 0 0 14px;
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
    padding: 15px 16px;
    border-radius: 15px;
    background: var(--card-strong);
    font-weight: 700;
  }

  .menu button.primary {
    background: linear-gradient(120deg, rgba(46, 230, 255, 0.22), rgba(179, 136, 255, 0.22));
    border: 1px solid rgba(46, 230, 255, 0.3);
  }

  .menu i {
    font-style: normal;
    display: grid;
    place-items: center;
    width: 22px;
    text-align: center;
  }

  .danger-text {
    color: var(--danger);
  }

  .field {
    width: 100%;
    padding: 14px;
    border-radius: 14px;
    border: 1px solid var(--line);
    background: rgba(255, 255, 255, 0.05);
    color: var(--text);
    outline: none;
    margin-bottom: 12px;
  }

  .row {
    display: flex;
    gap: 10px;
  }

  .btn {
    flex: 1;
    padding: 14px;
    border-radius: 14px;
    font-weight: 800;
  }

  .btn.ghost {
    background: var(--card-strong);
  }

  .btn.danger {
    background: var(--danger);
    color: #1a0b0b;
  }
</style>
