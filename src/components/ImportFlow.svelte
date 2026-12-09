<script>
  import Loader from "./Loader.svelte";
  import { untrack } from "svelte";
  import { fly, fade, slide, scale } from "svelte/transition";
  import { job, install, cancel, close, installApkFromArchive, convertPc, repairInstalled, takePreferredEngine } from "../lib/importer.svelte.js";
  import { metaCompat } from "../lib/compat.js";
  import { makePackIcon } from "../lib/packicon.js";
  import { log, errorText } from "../lib/api.js";
  import { toast, motion } from "../lib/store.svelte.js";
  import { app, engineInfo, loadApps } from "../lib/store.svelte.js";
  import { checkCompat } from "../lib/compat.js";
  import { formatBytes, modKindLabel, api } from "../lib/api.js";
  import { onBack } from "../lib/back.js";
  import { riseIn, riseOut } from "../lib/anim.js";
  import EnginePicker from "./EnginePicker.svelte";
  import Icon from "./Icon.svelte";

  let { onClose, onOpenEngine, onShowLogs } = $props();

  // Atrás minimiza (o cierra si ya terminó).
  let closing = false;
  $effect(() =>
    onBack(() => {
      if (closing) return;
      closing = true;
      setTimeout(() => (closing = false), 700);
      if (job.stage === "done" || job.stage === "error") finish();
      else onClose();
    })
  );
  const levelIco = { ok: "check", warn: "alert", bad: "close", unknown: "info" };

  let picks = $state([]);
  let enginePath = $state("");
  let folder = $state("mods");
  let replace = $state(false);
  let openSignals = $state(-1);
  let lastAnalysis = null;

  $effect(() => {
    const a = job.analysis;
    if (a && a !== lastAnalysis) {
      lastAnalysis = a;
      untrack(() => {
        picks = a.candidates.map((c) => ({ ...c, selected: true, installName: c.name }));
        replace = false;
        chooseDefaultEngine();
      });
    }
  });

  let engine = $derived(app.engines.find((e) => e.path === enginePath) || null);
  let info = $derived(engine ? engineInfo(engine) : null);
  let selected = $derived(picks.filter((p) => p.selected));
  let exists = $derived(/ya existe/i.test(job.error || ""));
  let percent = $derived(job.total ? Math.min(100, Math.round((job.done / job.total) * 100)) : 0);

  function compatFor(p, e = engine) {
    if (!e) return null;
    return metaCompat(p.meta, e.kind) || checkCompat(p.kind, e.kind, engineInfo(e).baseVersion);
  }

  // ---------- Mod de PC ----------
  let pcOpen = $state(false);
  let pcName = $state("");
  let pcOptimize = $state(false);
  let pngOk = $state(false);
  api.pngAvailable().then((v) => (pngOk = Boolean(v)));
  let pcIcon = $state(null); // base64 de 150×150
  let pcIconIdx = $state(0);
  let pcIconBusy = $state(false);
  let lastPc = null;
  const PSYCH_FAMILY = ["psych", "pslice", "nova", "js"];

  $effect(() => {
    const pc = job.pc;
    if (pc && pc !== lastPc) {
      lastPc = pc;
      untrack(() => {
        pcName = pc.title;
        pcOpen = !pc.mods_inside.length;
        pcIcon = null;
        pcIconIdx = 0;
        if (pc.icons.length) loadIcon(0);
        const psychEngine = app.engines.find((e) => PSYCH_FAMILY.includes(e.kind));
        if (psychEngine) enginePath = psychEngine.path;
      });
    }
  });

  async function loadIcon(i) {
    const entry = job.pc?.icons[i];
    if (!entry) {
      pcIcon = null;
      return;
    }
    pcIconBusy = true;
    try {
      const raw = await api.readEntryB64(job.archivePath, entry);
      pcIcon = await makePackIcon(raw, entry);
      pcIconIdx = i;
    } catch (e) {
      log("info", `Ícono ${entry}: ${errorText(e)}`);
      if (i + 1 < job.pc.icons.length) return loadIcon(i + 1);
      pcIcon = null;
    }
    pcIconBusy = false;
  }

  function nextIcon() {
    const n = job.pc.icons.length;
    if (n > 1) loadIcon((pcIconIdx + 1) % n);
  }

  async function doConvert() {
    if (!engine || !pcName.trim()) return;
    const res = await convertPc({
      name: pcName.trim(),
      engine,
      folder,
      replace,
      icon: pcIcon,
      baseVersion: info?.baseVersion || "",
      optimize: pngOk && pcOptimize,
    });
    if (res === "exists") replace = false;
  }

  let pcWarn = $derived(engine && !PSYCH_FAMILY.includes(engine.kind));

  function chooseDefaultEngine() {
    loadApps();
    if (!app.engines.length) return;
    const wanted = takePreferredEngine();
    if (wanted && app.engines.some((e) => e.path === wanted)) {
      enginePath = wanted;
      folder = "mods";
      return;
    }
    const first = picks[0];
    if (!first) {
      enginePath = app.engines[0].path;
      return;
    }
    const rank = { ok: 0, warn: 1, unknown: 2, bad: 3 };
    const sorted = [...app.engines].sort(
      (a, b) => rank[compatFor(first, a).level] - rank[compatFor(first, b).level]
    );
    enginePath = sorted[0].path;
    folder = "mods";
  }

  function setAll(v) {
    for (const p of picks) p.selected = v;
  }

  async function doInstall() {
    if (!engine || !selected.length) return;
    const bad = selected.filter((p) => compatFor(p)?.level === "bad");
    for (const p of bad) log("error", `«${p.installName || p.name}» no es compatible con ${info?.fullName}: ${compatFor(p).text}`);
    if (bad.length && app.settings.blockIncompatible) {
      toast("Ese motor no es compatible con el mod (bloqueado en Ajustes)", "error");
      return;
    }
    const res = await install(
      selected.map((p) => ({ prefix: p.prefix, name: p.installName.trim() || p.name, kind: p.kind, api_version: p.api_version })),
      engine,
      folder,
      replace,
      info?.baseVersion || ""
    );
    if (res === "exists") replace = false;
  }

  function finish() {
    close();
    onClose();
  }

  function stop() {
    cancel();
    onClose();
  }

  async function play() {
    if (info?.app) await api.launchApp(info.app.package).catch(() => {});
  }

  const stageText = {
    copying: "Recibiendo el archivo…",
    analyze: "Revisando qué trae el comprimido…",
    optimize: "Optimizando sus PNG (sin perder calidad)…",
  };
</script>

<div class="panel" in:riseIn out:riseOut>
  <div class="glow"></div>
  <header>
    <div>
      <small>{job.source || "Instalar"}</small>
      <h2>{job.title || "Mod"}</h2>
    </div>
    {#if job.stage === "done" || job.stage === "error"}
      <button class="round" onclick={finish} aria-label="Cerrar"><Icon name="close" size={22} stroke={2.2} /></button>
    {:else}
      <button class="round" onclick={onClose} aria-label="Minimizar">
        <Icon name="down" size={22} stroke={2.2} />
      </button>
    {/if}
  </header>

  <div class="body">
    {#if stageText[job.stage]}
      <div class="center" in:fade>
        <div class="orb"><div class="spin"></div></div>
        <p>{stageText[job.stage]}</p>
        <button class="btn ghost" onclick={stop}>Cancelar</button>
      </div>
    {:else if job.stage === "install"}
      <div class="center" in:fade>
        <div class="ring" style="--p:{job.total ? percent : 6}">
          <span>{job.total ? percent + "%" : "…"}</span>
        </div>
        <p>Instalando {job.done} de {job.total || "?"} archivos</p>
        <div class="bar"><i style="width:{job.total ? percent : 12}%"></i></div>
      </div>
    {:else if job.stage === "choose" && job.analysis}
      <div in:fade>
        <div class="summary">
          <span class="ficon"><Icon name={job.analysis.format === "zip" ? "box" : "archive"} size={24} /></span>
          <div>
            <b>{job.analysis.file_name}</b>
            <small>{job.analysis.total_files} archivos{job.analysis.total_size ? " · " + formatBytes(job.analysis.total_size) : ""}</small>
          </div>
        </div>

        {#each job.analysis.warnings as w}
          <div class="note warn">{w}</div>
        {/each}

        {#if job.analysis.apks.length}
          <p class="label">Trae {job.analysis.apks.length > 1 ? "APKs" : "un APK"}</p>
          {#each job.analysis.apks as apk}
            <button class="apk" onclick={() => installApkFromArchive(apk)}>
              <span><Icon name="android" size={24} /></span>
              <div><b>{apk.split("/").pop()}</b><small>Instalar el juego. Al abrirlo una vez, su carpeta aparece en Motores.</small></div>
              <i>Instalar</i>
            </button>
          {/each}
        {/if}

        {#if job.pc}
          <div class="pc-card" class:open={pcOpen}>
            <div class="pc-top">
              <span class="pc-ico"><Icon name="cpu" size={22} /></span>
              <div>
                <b>Mod de PC: {job.pc.title}</b>
                <small>{job.pc.files} archivos de assets{job.pc.size ? " · " + formatBytes(job.pc.size) : ""}{job.pc.has_songs ? " · trae canciones" : ""}</small>
              </div>
            </div>
            <p>FunkVault junta sus assets (images, songs, data…) en un <b>mod folder de Psych Engine</b> con pack.json e ícono. Solo lo deja funcionando; no lo optimiza.</p>
            {#if job.pc.mods_inside.length}
              <p class="soft">También trae mods ya hechos en mods/: {job.pc.mods_inside.join(", ")}. Esos se pueden instalar aparte, abajo.</p>
            {/if}
            {#if !pcOpen}
              <button class="btn btn-main full" onclick={() => (pcOpen = true)}><Icon name="wand" size={18} /> Convertir a mod folder</button>
            {/if}
          </div>
        {/if}

        {#if job.pc && pcOpen}
          <div class="pc-form" transition:slide={{ duration: motion(240) }}>
            <p class="label">Nombre e ícono del mod</p>
            <div class="pc-name">
              <button class="pc-icon" onclick={nextIcon} disabled={pcIconBusy || job.pc.icons.length < 2} aria-label="Cambiar ícono">
                {#if pcIcon}<img src="data:image/png;base64,{pcIcon}" alt="" />{:else}<Icon name="image" size={24} />{/if}
              </button>
              <input bind:value={pcName} aria-label="Nombre del mod" />
            </div>
            <small class="hint">
              {#if pcIcon}Ícono ajustado a 150×150 (pack.png){job.pc.icons.length > 1 ? ". Toca el ícono para probar otro." : "."}{:else}No encontré ícono; el motor usará el de siempre.{/if}
            </small>

            <p class="label">¿En qué motor lo pongo?</p>
            {#if app.engines.length === 0}
              <div class="note warn">No encontré motores. Abre tu juego una vez para que cree su carpeta.</div>
            {:else}
              <EnginePicker bind:selected={enginePath} bind:folder modKind="psych" />
              {#if pcWarn}
                <div class="note warn">El mod folder convertido es para Psych Engine y sus derivados (P-Slice, NovaFlare, JS Engine). En {info?.fullName} probablemente no funcione.</div>
              {/if}
              {#if exists}
                <div class="note bad" transition:slide>
                  {job.error}
                  <label class="replace">
                    <input type="checkbox" bind:checked={replace} /> Reemplazar el mod que ya está
                  </label>
                </div>
              {/if}
              <p class="soft">Al convertir le completo lo que falte: su semana con las canciones que trae y los escenarios que piden sus charts. Si le falta un personaje, te aviso.</p>
              {#if pngOk}
                <label class="replace"><input type="checkbox" bind:checked={pcOptimize} /> Optimizar sus PNG (sin perder calidad, tarda un poco más)</label>
              {/if}
              <button class="btn btn-main full big" disabled={!engine || !pcName.trim() || (exists && !replace)} onclick={doConvert}>
                <Icon name="wand" size={18} /> Convertir e instalar en {info?.fullName || "…"}
              </button>
            {/if}
            <button class="link-btn" onclick={() => (pcOpen = false)}>Mejor instalar como mod normal</button>
          </div>
        {/if}

        {#if picks.length && !(job.pc && pcOpen)}
          <div class="label-row">
            <p class="label">{picks.length > 1 ? `Encontré ${picks.length} mods` : "Mod encontrado"}</p>
            {#if picks.length > 1}
              <div class="selall">
                <button onclick={() => setAll(true)}>Todos</button>
                <button onclick={() => setAll(false)}>Ninguno</button>
              </div>
            {/if}
          </div>
          {#each picks as p, i}
            <div class="cand" class:off={!p.selected}>
              <div class="cand-top">
                {#if picks.length > 1}
                  <button class="check" class:on={p.selected} onclick={() => (p.selected = !p.selected)} aria-label="Elegir">
                    {#if p.selected}<Icon name="check" size={16} stroke={3} />{/if}
                  </button>
                {/if}
                <div class="cand-main">
                  <input bind:value={p.installName} aria-label="Nombre de la carpeta" />
                  <div class="kind">
                    <span class="tag">{modKindLabel[p.kind] || p.kind}</span>
                    {#if p.api_version}<span class="tag">API {p.api_version}</span>{/if}
                    {#if p.title && p.title !== p.name}<span class="tag soft">{p.title}</span>{/if}
                    <span class="tag soft">{p.files} archivos</span>
                  </div>
                </div>
              </div>
              {#if compatFor(p)}
                <div class="compat {compatFor(p).level}">
                  <i><Icon name={levelIco[compatFor(p).level]} size={14} stroke={3} /></i>
                  <span>{compatFor(p).text}</span>
                </div>
              {/if}
              {#if p.signals.length}
                <button class="why" onclick={() => (openSignals = openSignals === i ? -1 : i)}>
                  ¿Cómo lo detecté? <Icon name={openSignals === i ? "up" : "down"} size={14} />
                </button>
                {#if openSignals === i}
                  <ul transition:slide={{ duration: 220 }}>
                    {#each p.signals as s}<li>{s}</li>{/each}
                  </ul>
                {/if}
              {/if}
            </div>
          {/each}

          <p class="label">¿En qué motor lo instalo?</p>
          {#if app.engines.length === 0}
            <div class="note warn">No encontré motores. Abre tu juego una vez para que cree su carpeta, o agrégala en la pestaña Motores.</div>
          {:else}
            <EnginePicker bind:selected={enginePath} bind:folder modKind={selected[0]?.kind || picks[0]?.kind} />

            {#if exists}
              <div class="note bad" transition:slide>
                {job.error}
                <label class="replace">
                  <input type="checkbox" bind:checked={replace} /> Reemplazar el mod que ya está
                </label>
              </div>
            {/if}

            <button class="btn btn-main full big" disabled={!engine || !selected.length || (exists && !replace)} onclick={doInstall}>
              Instalar {selected.length > 1 ? selected.length + " mods" : ""} en {info?.fullName || "…"}
            </button>
          {/if}
        {/if}
        <button class="btn ghost full" onclick={stop}>Cancelar</button>
      </div>
    {:else if job.stage === "done"}
      <div class="center" in:scale={{ start: 0.85, duration: 400 }}>
        <div class="success"><Icon name="check" size={40} stroke={3} /></div>
        <h3>¡Listo!</h3>
        {#each job.installed as it}
          <p class="installed">{it.name}<small>{it.dest}</small></p>
          {#if it.added?.length || it.missing?.length}
            <div class="check-box" class:ok={!it.missing?.length}>
              {#if it.added?.length}
                <p><Icon name="wand" size={18} /> Le completé lo que le faltaba:</p>
                <ul>{#each it.added as a}<li class="ok">{a}</li>{/each}</ul>
              {/if}
              {#if it.missing?.length}
                <p><Icon name="alert" size={18} /> Esto no se puede inventar, revísalo:</p>
                <ul>{#each it.missing as m}<li class="warn">{m}</li>{/each}</ul>
              {/if}
            </div>
          {/if}
        {/each}
        {#if job.checking}
          <p class="check-line"><Loader size={5} /> Revisando archivos y scripts…</p>
        {:else if job.checks.length}
          {@const bad = job.checks.reduce((n, c) => n + c.report.items.filter((i) => i.level === "bad").length, 0)}
          {@const warns = job.checks.reduce((n, c) => n + c.report.items.filter((i) => i.level === "warn").length, 0)}
          {@const fixable = job.checks.reduce((n, c) => n + c.report.fixable, 0)}
          {@const fixed = job.checks.reduce((n, c) => n + c.report.fixed, 0)}
          <div class="check-box" class:ok={!bad && !warns && !fixable}>
            {#if !bad && !warns && !fixable}
              <p><Icon name="shield" size={18} /> Revisado: no encontré archivos dañados ni errores en scripts{fixed ? ` (${fixed} arreglados)` : ""}.</p>
            {:else}
              <p><Icon name="alert" size={18} /> Revisión: {[bad && `${bad} dañado(s)`, fixable && `${fixable} con arreglo`, warns && `${warns} aviso(s)`, fixed && `${fixed} arreglado(s)`].filter(Boolean).join(" · ")}</p>
              <ul>
                {#each job.checks.flatMap((c) => c.report.items).slice(0, 6) as it}
                  <li class={it.level}><b>{it.path}</b> {it.text}</li>
                {/each}
              </ul>
              {#if fixable}
                <button class="btn btn-main full" onclick={repairInstalled} disabled={job.checks.some((c) => c.fixing)}>
                  <Icon name="wand" size={18} /> Arreglar {fixable} archivo(s)
                </button>
              {/if}
              <small class="hint">Los originales se guardan en FunkVault/Respaldos/Arreglos. Lo demás está en el Registro.</small>
            {/if}
          </div>
        {/if}
        <div class="actions">
          {#if info?.app}
            <button class="btn btn-main" onclick={play}><Icon name="play" size={18} /> Jugar</button>
          {/if}
          <button class="btn ghost" onclick={() => { const p = job.engine?.path || enginePath; close(); onOpenEngine(p); }}>Ver mods</button>
        </div>
      </div>
    {:else if job.stage === "error"}
      <div class="center" in:fade>
        <div class="fail"><Icon name="alert" size={36} stroke={2.6} /></div>
        <h3>No se pudo completar</h3>
        <p class="errtext">{job.error}</p>
        <div class="actions">
          <button class="btn ghost" onclick={() => { close(); onShowLogs(); }}>Ver registro</button>
          <button class="btn btn-main" onclick={finish}>Cerrar</button>
        </div>
      </div>
    {/if}
  </div>
</div>

<style>
  .panel {
    position: fixed;
    inset: 0;
    z-index: 15;
    background: var(--panel);
    display: flex;
    flex-direction: column;
    padding-top: var(--top);
  }

  .glow {
    position: absolute;
    inset: 0 0 auto 0;
    height: 300px;
    background: radial-gradient(90% 100% at 50% 0%, rgba(46, 230, 255, 0.2), transparent 70%);
    pointer-events: none;
  }

  header {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 12px;
    padding: 10px 16px;
    position: relative;
  }

  header small {
    color: var(--accent-3);
    font-weight: 800;
    font-size: 0.75rem;
    text-transform: uppercase;
    letter-spacing: 0.6px;
  }

  h2 {
    margin: 2px 0 0;
    font-size: 1.3rem;
    font-weight: 900;
    word-break: break-word;
  }

  .round {
    width: 44px;
    height: 44px;
    flex: none;
    border-radius: 15px;
    display: grid;
    place-items: center;
    background: var(--card-strong);
    border: 1px solid var(--line);
  }

  .body {
    flex: 1;
    overflow-y: auto;
    padding: 8px 16px calc(var(--bottom) + 30px);
    position: relative;
  }

  .center {
    min-height: 60vh;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 16px;
    text-align: center;
  }

  .center p {
    color: var(--muted);
    margin: 0;
  }

  .orb {
    width: 96px;
    height: 96px;
    border-radius: 50%;
    display: grid;
    place-items: center;
    background: radial-gradient(circle, rgba(179, 136, 255, 0.3), transparent 70%);
  }

  .spin {
    width: 48px;
    height: 48px;
    border-radius: 50%;
    border: 4px solid rgba(255, 255, 255, 0.1);
    border-top-color: var(--accent-3);
    animation: spin 0.8s linear infinite;
  }

  .ring {
    width: 136px;
    height: 136px;
    border-radius: 50%;
    display: grid;
    place-items: center;
    background: conic-gradient(var(--accent-3), var(--accent) calc(var(--p) * 1%), rgba(255, 255, 255, 0.08) 0);
    position: relative;
    box-shadow: 0 0 40px rgba(46, 230, 255, 0.2);
  }

  .ring::after {
    content: "";
    position: absolute;
    inset: 11px;
    border-radius: 50%;
    background: var(--panel);
  }

  .ring span {
    position: relative;
    z-index: 1;
    font-size: 1.7rem;
    font-weight: 900;
  }

  .bar {
    width: 100%;
    max-width: 320px;
    height: 8px;
    border-radius: 9px;
    background: rgba(255, 255, 255, 0.08);
    overflow: hidden;
  }

  .bar i {
    display: block;
    height: 100%;
    border-radius: 9px;
    background: linear-gradient(90deg, var(--accent-3), var(--accent), var(--accent-2));
    transition: width 0.3s var(--ease);
  }

  .summary {
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 12px 14px;
    border-radius: 16px;
    background: var(--card);
    border: 1px solid var(--line);
  }

  .ficon {
    display: grid;
    place-items: center;
    color: var(--accent);
  }

  .summary b {
    display: block;
    font-size: 0.9rem;
    word-break: break-word;
  }

  .summary small {
    color: var(--muted);
    font-size: 0.78rem;
  }

  .label-row {
    display: flex;
    justify-content: space-between;
    align-items: center;
  }

  .label {
    margin: 18px 0 8px;
    font-size: 0.74rem;
    font-weight: 800;
    color: var(--muted);
    text-transform: uppercase;
    letter-spacing: 0.8px;
  }

  .selall {
    display: flex;
    gap: 6px;
    margin-top: 10px;
  }

  .selall button {
    padding: 6px 10px;
    border-radius: 10px;
    background: var(--card-strong);
    font-size: 0.76rem;
    font-weight: 700;
  }

  .note {
    margin-top: 10px;
    padding: 12px 14px;
    border-radius: 14px;
    font-size: 0.85rem;
    line-height: 1.45;
  }

  .note.warn {
    background: rgba(250, 204, 21, 0.1);
    border: 1px solid rgba(250, 204, 21, 0.3);
    color: #fef08a;
  }

  .note.bad {
    background: rgba(255, 107, 122, 0.1);
    border: 1px solid rgba(255, 107, 122, 0.35);
    color: #fecaca;
  }

  .replace {
    display: flex;
    align-items: center;
    gap: 8px;
    margin-top: 10px;
    color: var(--text);
  }

  .apk {
    width: 100%;
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 12px;
    border-radius: 16px;
    background: rgba(18, 250, 5, 0.07);
    border: 1px solid rgba(18, 250, 5, 0.25);
    text-align: left;
    margin-bottom: 8px;
  }

  .apk span {
    display: grid;
    place-items: center;
    color: var(--ok);
  }

  .apk div {
    flex: 1;
    min-width: 0;
  }

  .apk b {
    display: block;
    word-break: break-word;
  }

  .apk small {
    color: var(--muted);
    font-size: 0.75rem;
  }

  .apk i {
    font-style: normal;
    font-weight: 800;
    font-size: 0.8rem;
    padding: 8px 12px;
    border-radius: 12px;
    background: var(--fnf-green);
    color: #0b0912;
  }

  .cand {
    padding: 12px;
    border-radius: 18px;
    background: var(--card);
    border: 1px solid var(--line);
    margin-bottom: 10px;
    transition: opacity 0.3s;
  }

  .cand.off {
    opacity: 0.45;
  }

  .cand-top {
    display: flex;
    gap: 10px;
    align-items: flex-start;
  }

  .check {
    width: 28px;
    height: 28px;
    flex: none;
    margin-top: 8px;
    border-radius: 9px;
    border: 2px solid var(--line);
    display: grid;
    place-items: center;
    color: #0b0912;
  }

  .check.on {
    background: var(--accent);
    border-color: var(--accent);
  }

  .cand-main {
    flex: 1;
    min-width: 0;
  }

  .cand-main input {
    width: 100%;
    padding: 11px 12px;
    border-radius: 12px;
    border: 1px solid var(--line);
    background: rgba(0, 0, 0, 0.3);
    color: var(--text);
    font-weight: 700;
    outline: none;
  }

  .cand-main input:focus {
    border-color: var(--accent);
  }

  .kind {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
    margin-top: 8px;
  }

  .tag {
    font-size: 0.72rem;
    font-weight: 700;
    padding: 3px 9px;
    border-radius: 99px;
    background: rgba(179, 136, 255, 0.16);
    color: var(--accent);
  }

  .tag.soft {
    background: rgba(255, 255, 255, 0.06);
    color: var(--muted);
  }

  .compat {
    display: flex;
    gap: 10px;
    align-items: flex-start;
    margin-top: 10px;
    padding: 10px 12px;
    border-radius: 12px;
    font-size: 0.82rem;
    line-height: 1.4;
  }

  .compat i {
    width: 20px;
    height: 20px;
    flex: none;
    border-radius: 50%;
    display: grid;
    place-items: center;
    font-style: normal;
    font-weight: 900;
    font-size: 0.75rem;
    color: #0b0912;
  }

  .compat.ok {
    background: rgba(74, 222, 128, 0.1);
    color: #bbf7d0;
  }

  .compat.ok i {
    background: var(--ok);
  }

  .compat.warn {
    background: rgba(250, 204, 21, 0.1);
    color: #fef08a;
  }

  .compat.warn i {
    background: var(--warn);
  }

  .compat.bad {
    background: rgba(255, 107, 122, 0.12);
    color: #fecaca;
  }

  .compat.bad i {
    background: var(--danger);
  }

  .compat.unknown {
    background: rgba(148, 163, 184, 0.12);
    color: #cbd5e1;
  }

  .compat.unknown i {
    background: #94a3b8;
  }

  .why {
    margin-top: 8px;
    font-size: 0.78rem;
    color: var(--muted);
  }

  ul {
    margin: 6px 0 0;
    padding-left: 18px;
    color: var(--muted);
    font-size: 0.8rem;
    line-height: 1.5;
  }

  .btn {
    padding: 14px 18px;
    border-radius: 15px;
    font-weight: 800;
  }

  .btn.full {
    width: 100%;
    margin-top: 10px;
  }

  .btn.big {
    margin-top: 16px;
    padding: 17px;
    font-size: 1.02rem;
  }

  .btn:disabled {
    opacity: 0.4;
  }

  .btn.ghost {
    background: var(--card-strong);
  }

  .success,
  .fail {
    width: 100px;
    height: 100px;
    border-radius: 50%;
    display: grid;
    place-items: center;
    font-size: 3rem;
    font-weight: 900;
    color: #0b0912;
  }

  .success {
    background: var(--ok);
    animation: pulse 1.6s ease-out 2;
  }

  .fail {
    background: var(--danger);
  }

  @keyframes pulse {
    from {
      box-shadow: 0 0 0 0 rgba(74, 222, 128, 0.6);
    }
    to {
      box-shadow: 0 0 0 34px rgba(74, 222, 128, 0);
    }
  }

  h3 {
    margin: 0;
    font-size: 1.5rem;
    font-weight: 900;
  }

  .installed {
    color: var(--text) !important;
    font-weight: 700;
    display: flex;
    flex-direction: column;
    gap: 2px;
    word-break: break-all;
  }

  .installed small {
    color: var(--muted);
    font-weight: 400;
    font-size: 0.72rem;
  }

  .errtext {
    color: #fecaca !important;
    line-height: 1.5;
    max-width: 420px;
    word-break: break-word;
  }

  .actions {
    display: flex;
    gap: 10px;
    margin-top: 8px;
  }
  .pc-card {
    margin-top: 14px;
    padding: 14px;
    border-radius: 18px;
    background:
      linear-gradient(#141020, #141020) padding-box,
      linear-gradient(120deg, var(--accent-3), var(--accent)) border-box;
    border: 1.5px solid transparent;
  }

  .pc-top {
    display: flex;
    align-items: center;
    gap: 12px;
  }

  .pc-top b {
    display: block;
  }

  .pc-top small {
    color: var(--muted);
    font-size: 0.76rem;
  }

  .pc-ico {
    width: 42px;
    height: 42px;
    flex: none;
    border-radius: 13px;
    display: grid;
    place-items: center;
    color: #0b0912;
    background: linear-gradient(135deg, var(--accent-3), var(--accent));
  }

  .pc-card p {
    margin: 10px 0 0;
    font-size: 0.84rem;
    line-height: 1.5;
    color: #d6d0ea;
  }

  .pc-card p.soft {
    color: var(--muted);
  }

  .pc-card .btn {
    margin-top: 12px;
  }

  .pc-name {
    display: flex;
    gap: 10px;
    align-items: center;
  }

  .pc-name input {
    flex: 1;
    min-width: 0;
    padding: 13px;
    border-radius: 14px;
    border: 1px solid var(--line);
    background: rgba(255, 255, 255, 0.04);
    color: var(--text);
    outline: none;
  }

  .pc-icon {
    width: 58px;
    height: 58px;
    flex: none;
    border-radius: 16px;
    overflow: hidden;
    display: grid;
    place-items: center;
    color: var(--muted);
    background: rgba(255, 255, 255, 0.06);
    border: 1px solid var(--line);
  }

  .pc-icon img {
    width: 100%;
    height: 100%;
    object-fit: contain;
  }

  .hint {
    display: block;
    margin-top: 6px;
    color: var(--muted);
    font-size: 0.74rem;
  }

  .link-btn {
    display: block;
    margin: 12px auto 0;
    color: var(--accent);
    font-weight: 700;
    font-size: 0.85rem;
  }

  .check-line {
    display: flex;
    align-items: center;
    gap: 8px;
    color: var(--muted);
    font-size: 0.85rem;
  }

  .check-box {
    width: 100%;
    margin-top: 10px;
    padding: 12px 14px;
    border-radius: 16px;
    text-align: left;
    background: rgba(250, 204, 21, 0.07);
    border: 1px solid rgba(250, 204, 21, 0.25);
  }

  .check-box.ok {
    background: rgba(74, 222, 128, 0.07);
    border-color: rgba(74, 222, 128, 0.25);
  }

  .check-box p {
    display: flex;
    align-items: center;
    gap: 8px;
    margin: 0;
    font-size: 0.85rem;
    font-weight: 700;
  }

  .check-box ul {
    margin: 8px 0 0;
    padding-left: 18px;
    font-size: 0.76rem;
    color: var(--muted);
  }

  .check-box li b {
    color: var(--text);
    font-weight: 700;
    word-break: break-all;
  }

  .check-box li.bad b {
    color: var(--danger);
  }

  .check-box li.fixable b,
  .check-box li.fixed b {
    color: var(--ok);
  }

</style>
