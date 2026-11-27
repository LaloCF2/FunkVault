<script>
  import { onMount } from "svelte";
  import { fly, slide } from "svelte/transition";
  import { Tween } from "svelte/motion";
  import { cubicOut } from "svelte/easing";
  import { page } from "$app/state";
  import { replaceState } from "$app/navigation";
  import Permission from "../components/Permission.svelte";
  import EngineCard from "../components/EngineCard.svelte";
  import EngineDetail from "../components/EngineDetail.svelte";
  import BottomNav from "../components/BottomNav.svelte";
  import Explore from "../components/Explore.svelte";
  import Downloads from "../components/Downloads.svelte";
  import GbMod from "../components/GbMod.svelte";
  import ImportFlow from "../components/ImportFlow.svelte";
  import Logs from "../components/Logs.svelte";
  import Settings from "../components/Settings.svelte";
  import PortsItem from "../components/PortsItem.svelte";
  import StorageView from "../components/StorageView.svelte";
  import Backups from "../components/Backups.svelte";
  import Suggestions from "../components/Suggestions.svelte";
  import GithubRepo from "../components/GithubRepo.svelte";
  import { parseGithub } from "../lib/github.js";
  import Icon from "../components/Icon.svelte";
  import { api, errorText, log, errorBus } from "../lib/api.js";
  import { app, scan, setExtraPaths, loadApps, toast, applyLook, motion } from "../lib/store.svelte.js";
  import { job, importLocal, markCopying } from "../lib/importer.svelte.js";
  import { dl, refreshJobs, refreshLibrary, downloadLink, setOpener, activeJobs } from "../lib/downloads.svelte.js";
  import { openLayer, closeLayer } from "../lib/nav.js";
  import { setBackFallback } from "../lib/back.js";
  import { shareId } from "../lib/lalocf.js";
  import { safeCheck } from "../lib/update.js";
  import { updates } from "../lib/updates.svelte.js";

  // "loading" | "permission" | "ready"
  let view = $state("loading");
  let tab = $state("engines");
  let exploreSource = $state(null);
  let requesting = $state(false);
  let permError = $state("");
  let showAdd = $state(false);
  let newPath = $state("");
  let errorsUnseen = $state(0);
  let lastAppsLoad = 0;

  let layer = $derived(page.state?.layer ? page.state : null);
  let layerEngine = $derived(
    layer?.layer === "engine" ? app.engines.find((e) => e.path === layer.path) || null : null
  );
  // Copias de la última capa abierta: al cerrar, la animación de salida sigue teniendo sus datos
  // (antes se quedaba sin motor a media animación y desaparecía de golpe).
  let shown = $state(null);
  let shownEngine = $state(null);
  $effect(() => {
    if (layer) shown = layer;
  });
  $effect(() => {
    if (layerEngine) shownEngine = layerEngine;
  });

  let totalMods = $derived(
    app.engines.reduce((n, e) => n + e.folders.reduce((m, f) => m + f.enabled + f.disabled, 0), 0)
  );
  let activeMods = $derived(app.engines.reduce((n, e) => n + e.folders.reduce((m, f) => m + f.enabled, 0), 0));
  let jobPercent = $derived(job.total ? Math.round((job.done / job.total) * 100) : 0);
  let downloading = $derived(activeJobs().length);

  // Contadores animados
  const tEngines = new Tween(0, { duration: 700, easing: cubicOut });
  const tMods = new Tween(0, { duration: 900, easing: cubicOut });
  const tActive = new Tween(0, { duration: 900, easing: cubicOut });
  const tFiles = new Tween(0, { duration: 700, easing: cubicOut });
  $effect(() => {
    tEngines.target = app.engines.length;
    tMods.target = totalMods;
    tActive.target = activeMods;
    tFiles.target = dl.library.length;
  });

  async function checkPermission() {
    try {
      const st = await api.status();
      app.root = st.root;
      if (st.granted) {
        permError = "";
        if (view !== "ready") {
          view = "ready";
          await scan(true);
          loadApps();
          lastAppsLoad = Date.now();
          refreshLibrary();
          refreshJobs();
          pollPending();
        }
      } else {
        view = "permission";
      }
    } catch (e) {
      permError = errorText(e);
      view = "permission";
    }
  }

  async function requestAccess() {
    requesting = true;
    permError = "";
    try {
      await api.requestAccess();
    } catch (e) {
      permError = errorText(e);
    }
    requesting = false;
  }

  function showImport() {
    if (page.state?.layer !== "import") openLayer({ layer: "import" });
  }

  function openFile(path, name, temp = false, source = "Descargas") {
    showImport();
    importLocal(path, name, temp, source);
  }

  // Archivos o enlaces que llegaron con "Abrir con", "Compartir" o al tocar una notificación.
  let polling = false;
  async function pollPending() {
    if (view !== "ready" || polling) return;
    polling = true;
    try {
      const p = await api.takePendingImport().catch(() => null);
      if (!p || p.kind === "none") return;
      if (p.kind === "copying") {
        if (job.stage !== "copying") {
          markCopying(p.name);
          showImport();
        }
        setTimeout(() => pollPending(), 700);
      } else if (p.kind === "file") {
        log("info", `Archivo recibido: ${p.name}`);
        openFile(p.path, p.name, true, "Archivo del móvil");
      } else if (p.kind === "download") {
        openFile(p.path, p.name, false, "Descargas");
      } else if (p.kind === "text") {
        const url = (p.text.match(/https?:\/\/\S+/) || [""])[0];
        // Enlaces que abren una ficha (LaloCF Ports o GitHub) no cambian de pestaña.
        const opensItem = shareId(url) !== null || parseGithub(url) !== null;
        if (!opensItem) tab = "downloads";
        downloadLink(p.text);
      } else if (p.kind === "error") {
        toast(p.error || "No se pudo recibir el archivo", "error");
        log("error", `Archivo recibido con error: ${p.error}`);
        if (job.stage === "copying") {
          job.stage = "error";
          job.error = p.error;
        }
      }
    } finally {
      polling = false;
    }
  }

  function openEngine(engine) {
    openLayer({ layer: "engine", path: engine.path });
  }

  function openEngineFromImport(path) {
    replaceState("", { layer: "engine", path });
  }

  function showLogsFromImport() {
    closeLayer();
    setTab("logs");
  }

  function setTab(t) {
    tab = t;
    if (t === "logs") errorsUnseen = 0;
  }

  /** Abre Explorar en una fuente (desde Sugerencias). */
  function goExplore(source) {
    exploreSource = { source, at: Date.now() };
    closeLayer();
    setTab("explore");
  }

  function addPath() {
    const p = newPath.trim().replace(/\/+$/, "");
    if (!p) return;
    if (!app.extraPaths.includes(p)) setExtraPaths([...app.extraPaths, p]);
    newPath = "";
    showAdd = false;
    scan(false);
  }

  function removePath(p) {
    setExtraPaths(app.extraPaths.filter((x) => x !== p));
    scan(true);
  }

  function greeting() {
    const h = new Date().getHours();
    if (h < 12) return "Buenos días";
    if (h < 19) return "Buenas tardes";
    return "Buenas noches";
  }

  const night = new Date().getHours() >= 19 || new Date().getHours() < 6;

  async function startupChecks() {
    app.rar = Boolean(await api.rarSupported());
    try {
      updates.current = (await api.version()) || updates.current;
    } catch {
      /* se queda la versión por defecto */
    }
    if (!app.settings.checkUpdates) return;
    const info = await safeCheck(updates.current);
    if (info?.newer) {
      updates.info = info;
      toast(`FunkVault v${info.version} disponible`, "ok", { label: "Ver", run: () => openLayer({ layer: "settings" }) });
    }
  }

  onMount(() => {
    applyLook();
    setOpener((path, name) => openFile(path, name, false, "Descargas"));
    // Atrás sin nada abierto: primero vuelve a Motores; desde Motores, la app se va al fondo.
    setBackFallback(() => {
      if (view === "ready" && tab !== "engines") {
        setTab("engines");
        return true;
      }
      return false;
    });
    api.native("armBack").catch(() => {});
    checkPermission();
    startupChecks();

    const onVisible = () => {
      if (document.visibilityState !== "visible") return;
      if (view === "permission") {
        checkPermission();
        return;
      }
      pollPending();
      refreshJobs();
      scan(true);
      // Si instalaste un juego, aparece su ícono sin reiniciar.
      if (Date.now() - lastAppsLoad > 20000) {
        lastAppsLoad = Date.now();
        loadApps(true);
      }
    };
    const onError = () => {
      if (tab !== "logs") errorsUnseen += 1;
    };
    const onWindowError = (e) => log("error", `Interfaz: ${e.message || e.reason || e}`);

    document.addEventListener("visibilitychange", onVisible);
    window.addEventListener("focus", onVisible);
    window.addEventListener("error", onWindowError);
    window.addEventListener("unhandledrejection", onWindowError);
    errorBus?.addEventListener("error", onError);
    return () => {
      document.removeEventListener("visibilitychange", onVisible);
      window.removeEventListener("focus", onVisible);
      window.removeEventListener("error", onWindowError);
      window.removeEventListener("unhandledrejection", onWindowError);
      errorBus?.removeEventListener("error", onError);
    };
  });
</script>

{#if view === "loading"}
  <div class="center">
    <div class="logo-pulse">
      <svg viewBox="0 0 100 100" width="46" height="46"><path d="M50 8 L92 50 L66 50 L66 92 L34 92 L34 50 L8 50 Z" fill="#fff" /></svg>
    </div>
  </div>
{:else if view === "permission"}
  <Permission onRequest={requestAccess} onRetry={checkPermission} busy={requesting} error={permError} />
{:else}
  <div class="tab" class:hide={tab !== "engines"}>
    <main>
      <header class="rise">
        <div>
          <p class="hello"><Icon name={night ? "moon" : "sun"} size={15} /> {greeting()}</p>
          <h1>Funk<span>Vault</span></h1>
        </div>
        <div class="head-btns">
          <button class="icon-btn" class:spin={app.scanning} onclick={() => scan(false)} aria-label="Buscar de nuevo">
            <Icon name="refresh" size={21} stroke={2.2} />
          </button>
          <button class="icon-btn" onclick={() => openLayer({ layer: "settings" })} aria-label="Ajustes">
            <Icon name="settings" size={21} />
            {#if updates.info?.newer}<i class="dot-new"></i>{/if}
          </button>
        </div>
      </header>

      <section class="stats rise" style="--d:80ms">
        <div class="stat" style="--c:var(--fnf-purple)"><b>{Math.round(tEngines.current)}</b><span>Motores</span></div>
        <div class="stat" style="--c:var(--fnf-cyan)"><b>{Math.round(tMods.current)}</b><span>Mods</span></div>
        <div class="stat" style="--c:var(--fnf-green)"><b>{Math.round(tActive.current)}</b><span>Activos</span></div>
        <button class="stat" style="--c:var(--fnf-red)" onclick={() => setTab("downloads")}>
          <b>{Math.round(tFiles.current)}</b><span>{downloading ? `${downloading} bajando` : "Descargas"}</span>
        </button>
      </section>

      <section class="quick rise" style="--d:110ms">
        <button style="--c:var(--accent-3)" onclick={() => openLayer({ layer: "storage" })}>
          <span class="q-ico"><Icon name="pie" size={20} /></span>
          <span><b>Espacio</b><small>Peso y duplicados</small></span>
        </button>
        <button style="--c:var(--ok)" onclick={() => openLayer({ layer: "backups" })}>
          <span class="q-ico"><Icon name="shield" size={20} /></span>
          <span><b>Respaldos</b><small>Guarda tus mods</small></span>
        </button>
      </section>

      <button class="promo rise" style="--d:140ms" onclick={() => openLayer({ layer: "suggest" })}>
        <span class="promo-ico"><Icon name="sparkle" size={22} /></span>
        <span class="promo-text">
          <b>Recomendado por LaloCF</b>
          <small>Bases, mods, scripts y herramientas para optimizar</small>
        </span>
        <Icon name="chevron" size={18} />
      </button>

      <h2 class="section-title rise" style="--d:160ms">Tus motores</h2>
      <section class="list">
        {#each app.engines as engine, i (engine.path)}
          <EngineCard {engine} index={i} onOpen={openEngine} />
        {:else}
          {#if !app.scanning}
            <div class="empty rise">
              <div class="empty-icon"><Icon name="mic" size={34} /></div>
              <h3>No encontré motores</h3>
              <p>
                Busco carpetas como <b>.PsychEngine</b> o <b>.NovaFlare</b> en <b>{app.root}</b>.
                Abre tu motor una vez para que cree su carpeta, o agrégala a mano abajo.
              </p>
              <button class="empty-btn" onclick={() => goExplore("ports")}>
                <Icon name="download" size={18} /> Descargar un motor
              </button>
            </div>
          {/if}
        {/each}
      </section>

      <section class="add rise" style="--d:200ms">
        <button class="add-toggle" onclick={() => (showAdd = !showAdd)}>
          <span class="plus" class:open={showAdd}><Icon name="plus" size={16} stroke={2.6} /></span>
          Agregar carpeta de otro motor
        </button>
        {#if showAdd}
          <div class="add-form" transition:slide={{ duration: motion(280) }}>
            <input bind:value={newPath} placeholder="{app.root}/.MiMotor" onkeydown={(e) => e.key === "Enter" && addPath()} />
            <button class="go btn-main" onclick={addPath}>Agregar</button>
          </div>
        {/if}
        {#each app.extraPaths as p (p)}
          <div class="extra" transition:slide={{ duration: motion(220) }}>
            <span>{p}</span>
            <button onclick={() => removePath(p)} aria-label="Quitar"><Icon name="close" size={16} /></button>
          </div>
        {/each}
      </section>

      <footer>
        <b class="brand">FunkVault</b>
        <span>Por LaloCF</span>
        <small>Basado en Solar Launcher de Team Solar Engine (MIT)</small>
        <small class="ver">v{updates.current}</small>
      </footer>
    </main>
  </div>

  <div class="tab" class:hide={tab !== "explore"}>
    <Explore visible={tab === "explore"} jump={exploreSource} />
  </div>

  <div class="tab" class:hide={tab !== "downloads"}>
    <Downloads visible={tab === "downloads"} />
  </div>

  <div class="tab" class:hide={tab !== "logs"}>
    <Logs visible={tab === "logs"} />
  </div>

  <BottomNav {tab} onChange={setTab} errors={errorsUnseen} active={downloading} />

  {#if job.active && layer?.layer !== "import"}
    <button class="pill" transition:fly={{ y: 30, duration: motion(300) }} onclick={() => openLayer({ layer: "import" })}>
      <span class="pill-dot" class:err={job.stage === "error"} class:ok={job.stage === "done"}></span>
      <span class="pill-text">
        {#if job.stage === "install"}Instalando {jobPercent}%
        {:else if job.stage === "choose"}Elige dónde instalar
        {:else if job.stage === "done"}Mod instalado
        {:else if job.stage === "error"}Hubo un error
        {:else}Preparando…{/if}
        · {job.title}
      </span>
    </button>
  {/if}
{/if}

{#if layer?.layer === "engine" && shownEngine}
  <EngineDetail engine={shownEngine} onClose={closeLayer} />
{/if}

{#if layer?.layer === "gbmod" && shown?.id}
  <GbMod id={shown.id} onClose={closeLayer} />
{/if}

{#if layer?.layer === "ports" && shown?.id}
  <PortsItem id={shown.id} onClose={closeLayer} />
{/if}

{#if layer?.layer === "github" && shown?.owner}
  <GithubRepo owner={shown.owner} repo={shown.repo} tag={shown.tag || ""} onClose={closeLayer} />
{/if}

{#if layer?.layer === "import" && job.active}
  <ImportFlow onClose={closeLayer} onOpenEngine={openEngineFromImport} onShowLogs={showLogsFromImport} />
{/if}

{#if layer?.layer === "settings"}
  <Settings onClose={closeLayer} onSuggest={() => replaceState("", { layer: "suggest" })} />
{/if}

{#if layer?.layer === "storage"}
  <StorageView onClose={closeLayer} />
{/if}

{#if layer?.layer === "backups"}
  <Backups onClose={closeLayer} />
{/if}

{#if layer?.layer === "suggest"}
  <Suggestions onClose={closeLayer} onExplore={goExplore} />
{/if}

{#if app.toast}
  {#key app.toast.id}
    <div class="toast" class:error={app.toast.type === "error"} in:fly={{ y: 40, duration: motion(320) }}>
      <Icon name={app.toast.type === "error" ? "alert" : "check"} size={18} />
      <span>{app.toast.text}</span>
      {#if app.toast.action}
        <button onclick={() => { const a = app.toast.action; app.toast = null; a.run(); }}>{app.toast.action.label}</button>
      {/if}
    </div>
  {/key}
{/if}

<style>
  .center {
    min-height: 100vh;
    display: grid;
    place-items: center;
  }

  .logo-pulse {
    width: 92px;
    height: 92px;
    border-radius: 28px;
    display: grid;
    place-items: center;
    background: linear-gradient(135deg, var(--accent), var(--accent-2));
    animation: breathe 1.4s ease-in-out infinite;
  }

  @keyframes breathe {
    50% {
      transform: scale(1.08);
      box-shadow: 0 0 50px rgba(255, 95, 176, 0.55);
    }
  }

  .tab.hide {
    display: none;
  }

  .tab {
    animation: tabIn 0.4s var(--ease);
  }

  @keyframes tabIn {
    from {
      opacity: 0;
      transform: translateY(10px);
    }
  }

  main {
    padding: var(--top) 16px calc(var(--bottom) + 100px);
    max-width: 640px;
    margin: 0 auto;
  }

  header {
    display: flex;
    align-items: flex-end;
    justify-content: space-between;
    padding: 10px 4px 18px;
  }

  .hello {
    margin: 0 0 2px;
    color: var(--muted);
    font-size: 0.9rem;
    font-weight: 600;
  }

  h1 {
    margin: 0;
    font-size: 2.5rem;
    letter-spacing: -1px;
    font-weight: 900;
    line-height: 1;
    text-shadow: 0 0 30px rgba(179, 136, 255, 0.35);
  }

  h1 span {
    background: linear-gradient(90deg, var(--accent), var(--accent-2), var(--accent-3), var(--accent));
    background-size: 300% auto;
    -webkit-background-clip: text;
    background-clip: text;
    color: transparent;
    animation: shine 7s linear infinite;
  }

  @keyframes shine {
    to {
      background-position: 300% center;
    }
  }

  .icon-btn {
    width: 50px;
    height: 50px;
    border-radius: 17px;
    display: grid;
    place-items: center;
    background: rgba(255, 255, 255, 0.06);
    border: 1px solid var(--line);
  }

  .icon-btn.spin svg {
    animation: spin 0.9s linear infinite;
  }

  .stats {
    display: grid;
    grid-template-columns: repeat(4, 1fr);
    gap: 8px;
  }

  .stat {
    padding: 12px 6px 10px;
    border-radius: 18px;
    text-align: center;
    background:
      linear-gradient(#110e1a, #110e1a) padding-box,
      linear-gradient(160deg, var(--c), transparent 70%) border-box;
    border: 1px solid transparent;
    position: relative;
    overflow: hidden;
  }

  .stat::before {
    content: "";
    position: absolute;
    inset: -40% -40% auto auto;
    width: 80%;
    height: 80%;
    border-radius: 50%;
    background: var(--c);
    filter: blur(24px);
    opacity: 0.25;
  }

  .stat b {
    display: block;
    position: relative;
    font-size: 1.5rem;
    font-weight: 900;
    color: #fff;
  }

  .stat span {
    position: relative;
    font-size: 0.66rem;
    font-weight: 700;
    color: var(--muted);
    text-transform: uppercase;
    letter-spacing: 0.4px;
  }

  .section-title {
    margin: 22px 4px 12px;
    font-size: 0.78rem;
    font-weight: 800;
    color: var(--muted);
    text-transform: uppercase;
    letter-spacing: 1px;
  }

  .list {
    display: flex;
    flex-direction: column;
    gap: 14px;
  }

  .empty {
    text-align: center;
    padding: 36px 20px;
    border-radius: var(--radius);
    background: var(--card);
    border: 1px dashed var(--line);
  }

  .empty-icon {
    font-size: 2.4rem;
  }

  .empty h3 {
    margin: 10px 0 6px;
  }

  .empty p {
    margin: 0;
    color: var(--muted);
    line-height: 1.5;
    font-size: 0.9rem;
  }

  .empty b {
    color: var(--text);
  }

  .add {
    margin-top: 18px;
    display: flex;
    flex-direction: column;
    gap: 8px;
  }

  .add-toggle {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 14px 16px;
    border-radius: 18px;
    background: rgba(255, 255, 255, 0.04);
    border: 1px dashed rgba(255, 255, 255, 0.14);
    color: var(--muted);
    text-align: left;
    font-weight: 600;
  }

  .plus {
    width: 28px;
    height: 28px;
    border-radius: 10px;
    display: grid;
    place-items: center;
    background: rgba(179, 136, 255, 0.2);
    color: var(--accent);
    transition: transform 0.4s var(--spring);
  }

  .plus.open {
    transform: rotate(45deg);
  }

  .add-form {
    display: flex;
    gap: 8px;
  }

  .add-form input {
    flex: 1;
    min-width: 0;
    padding: 13px 14px;
    border-radius: 14px;
    border: 1px solid var(--line);
    background: rgba(255, 255, 255, 0.04);
    color: var(--text);
    outline: none;
  }

  .add-form input:focus {
    border-color: var(--accent);
  }

  .go {
    padding: 0 18px;
    border-radius: 14px;
  }

  .extra {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 10px;
    padding: 10px 14px;
    border-radius: 12px;
    background: rgba(255, 255, 255, 0.03);
    font-size: 0.82rem;
    color: var(--muted);
  }

  .extra span {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  footer {
    margin-top: 32px;
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 3px;
    text-align: center;
  }

  .brand {
    font-size: 1.1rem;
    font-weight: 900;
    background: linear-gradient(90deg, var(--accent), var(--accent-2));
    -webkit-background-clip: text;
    background-clip: text;
    color: transparent;
  }

  footer span {
    font-size: 0.85rem;
    font-weight: 700;
    color: var(--text);
  }

  footer small {
    font-size: 0.72rem;
    color: rgba(164, 157, 191, 0.7);
  }

  .ver {
    margin-top: 2px;
    padding: 2px 10px;
    border-radius: 99px;
    background: rgba(255, 255, 255, 0.05);
  }

  .pill {
    position: fixed;
    left: 20px;
    right: 20px;
    bottom: calc(var(--bottom) + 76px);
    z-index: 6;
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 12px 16px;
    border-radius: 18px;
    background: rgba(26, 21, 38, 0.95);
    border: 1px solid rgba(46, 230, 255, 0.35);
    box-shadow: 0 12px 30px rgba(0, 0, 0, 0.5), 0 0 24px rgba(46, 230, 255, 0.15);
    text-align: left;
  }

  .pill-dot {
    width: 10px;
    height: 10px;
    flex: none;
    border-radius: 50%;
    background: var(--accent-3);
    animation: blink 1s ease-in-out infinite;
  }

  .pill-dot.err {
    background: var(--danger);
    animation: none;
  }

  .pill-dot.ok {
    background: var(--ok);
    animation: none;
  }

  @keyframes blink {
    50% {
      opacity: 0.3;
    }
  }

  .pill-text {
    font-size: 0.86rem;
    font-weight: 600;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .toast {
    position: fixed;
    left: 16px;
    right: 16px;
    bottom: calc(var(--bottom) + 132px);
    z-index: 40;
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 12px 12px 12px 16px;
    border-radius: 16px;
    background: rgba(28, 23, 41, 0.97);
    border: 1px solid rgba(74, 222, 128, 0.4);
    box-shadow: 0 14px 34px rgba(0, 0, 0, 0.5);
    font-size: 0.9rem;
  }

  .toast span {
    flex: 1;
    min-width: 0;
  }

  .toast button {
    flex: none;
    padding: 8px 14px;
    border-radius: 11px;
    font-weight: 800;
    color: #0b0912;
    background: var(--ok);
  }

  .toast.error {
    border-color: rgba(255, 107, 122, 0.55);
    color: #fecaca;
  }

  .toast.error button {
    background: var(--danger);
  }

  .hello {
    display: flex;
    align-items: center;
    gap: 6px;
  }

  .head-btns {
    display: flex;
    gap: 8px;
  }

  .icon-btn {
    position: relative;
  }

  .dot-new {
    position: absolute;
    top: 9px;
    right: 9px;
    width: 9px;
    height: 9px;
    border-radius: 50%;
    background: var(--accent-2);
    box-shadow: 0 0 10px var(--accent-2);
  }

  .quick {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 10px;
    margin-top: 12px;
  }

  .quick button {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 12px;
    border-radius: 18px;
    text-align: left;
    background: rgba(255, 255, 255, 0.045);
    border: 1px solid var(--line);
  }

  .q-ico {
    width: 38px;
    height: 38px;
    flex: none;
    border-radius: 12px;
    display: grid;
    place-items: center;
    color: var(--c);
    background: color-mix(in srgb, var(--c) 16%, transparent);
  }

  .quick b {
    display: block;
    font-size: 0.9rem;
  }

  .quick small {
    color: var(--muted);
    font-size: 0.72rem;
  }

  .promo {
    width: 100%;
    margin-top: 10px;
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 14px;
    border-radius: 20px;
    text-align: left;
    color: var(--text);
    background:
      linear-gradient(120deg, rgba(179, 136, 255, 0.16), rgba(255, 95, 176, 0.12) 60%, rgba(46, 230, 255, 0.1)) padding-box,
      linear-gradient(120deg, var(--accent), var(--accent-2), var(--accent-3)) border-box;
    border: 1px solid transparent;
    position: relative;
    overflow: hidden;
  }

  .promo::after {
    content: "";
    position: absolute;
    inset: 0;
    background: linear-gradient(100deg, transparent 35%, rgba(255, 255, 255, 0.14) 50%, transparent 65%);
    transform: translateX(-100%);
    animation: sweep 4.5s ease-in-out infinite 1.2s;
  }

  @keyframes sweep {
    40%,
    100% {
      transform: translateX(100%);
    }
  }

  .promo-ico {
    width: 42px;
    height: 42px;
    flex: none;
    border-radius: 14px;
    display: grid;
    place-items: center;
    color: #fff;
    background: linear-gradient(135deg, var(--accent), var(--accent-2));
  }

  .promo-text {
    flex: 1;
    min-width: 0;
  }

  .promo-text b {
    display: block;
  }

  .promo-text small {
    color: var(--muted);
    font-size: 0.78rem;
  }

  .empty-icon {
    display: grid;
    place-items: center;
    color: var(--accent);
  }

  .empty-btn {
    margin-top: 14px;
    display: inline-flex;
    align-items: center;
    gap: 8px;
    padding: 11px 16px;
    border-radius: 14px;
    font-weight: 800;
    color: #0b0912;
    background: linear-gradient(120deg, var(--accent-3), var(--accent));
  }

  .extra button {
    display: grid;
    place-items: center;
    color: var(--muted);
  }

  .toast :global(.ico) {
    color: var(--ok);
  }

  .toast.error :global(.ico) {
    color: var(--danger);
  }
</style>

