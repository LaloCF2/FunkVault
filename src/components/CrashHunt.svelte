<script>
  // "Mi juego se cierra": lee el último crasheo y busca al mod culpable por rondas.
  import { onMount, untrack } from "svelte";
  import { fly, slide, fade } from "svelte/transition";
  import Panel from "./Panel.svelte";
  import Icon from "./Icon.svelte";
  import Loader from "./Loader.svelte";
  import { api, errorText, timeAgo } from "../lib/api.js";
  import { app, engineInfo, toast, scan, motion, dirs } from "../lib/store.svelte.js";
  import { haptic } from "../lib/haptics.js";
  import * as safApi from "../lib/saf.js";
  import { analyzeLog, splitModPath, getHunt, startHunt, answer, applyRound, restoreHunt, roundsLeft, saveHunt, clearHunt } from "../lib/crash.js";

  let { engine, folder = "mods", onClose, onChanged } = $props();

  let info = $derived(engineInfo(engine));
  let tab = $state(untrack(() => (getHunt(engine.path) ? "hunt" : "log")));

  // ---------- Registro de crasheo ----------
  let logs = $state(null);
  let logIdx = $state(0);
  let logText = $state("");
  let report = $state(null);
  let checks = $state([]);
  let showRaw = $state(false);
  let logBusy = $state(false);

  async function loadLogs() {
    logBusy = true;
    try {
      if (safApi.isSaf(engine.path)) {
        const out = [];
        for (const d of ["logs", "crash", "logs/crash"]) {
          const r = await safApi.list(`${engine.path}/${d}`).catch(() => null);
          for (const it of r?.items || []) {
            if (!it.dir && /\.(txt|log)$/i.test(it.name)) out.push({ path: `${engine.path}/${d}/${it.name}`, name: it.name, modified: it.modified, size: it.size });
          }
        }
        logs = out.sort((a, b) => b.modified - a.modified).slice(0, 20);
      } else {
        logs = await api.crashLogs(engine.path);
      }
      if (logs.length) await openLog(0);
    } catch (e) {
      toast(errorText(e), "error");
      logs = [];
    }
    logBusy = false;
  }

  async function openLog(i) {
    logIdx = i;
    report = null;
    checks = [];
    const f = logs[i];
    try {
      logText = safApi.isSaf(engine.path) ? await safApi.readText(f.path, 600_000) : await api.fsReadText(f.path);
    } catch (e) {
      logText = "";
      toast(errorText(e), "error");
      return;
    }
    report = analyzeLog(logText);
    checkFiles();
  }

  /** Revisa si los archivos que menciona el crasheo existen (o existen con otras mayúsculas). */
  async function checkFiles() {
    if (!report?.files.length || safApi.isSaf(engine.path)) return;
    const active = await api.listMods(engine.path, folder).then((r) => r.mods.filter((m) => m.enabled)).catch(() => []);
    const out = [];
    for (const f of report.files.slice(0, 12)) {
      const { mod, rel } = splitModPath(f);
      const targets = mod ? [mod] : active.map((m) => m.id).slice(0, 25);
      let found = null;
      for (const t of targets) {
        const r = await api.pathsExist(`${engine.path}/${folder}/${t}`, [rel]).catch(() => null);
        const c = r?.[0];
        if (c?.exists) {
          found = { state: "ok", mod: t, rel };
          break;
        }
        if (c?.actual) {
          found = { state: "case", mod: t, rel, actual: c.actual };
          break;
        }
      }
      out.push(found || { state: "missing", mod, rel });
    }
    checks = out;
  }

  async function fixCase(c) {
    const base = `${engine.path}/${folder}/${c.mod}`;
    // Renombra solo la última parte (el archivo); si cambian carpetas, mejor el revisor de mayúsculas.
    const want = c.rel.split("/").pop();
    const have = c.actual.split("/");
    if (have.slice(0, -1).join("/").toLowerCase() !== c.rel.split("/").slice(0, -1).join("/").toLowerCase()) return;
    try {
      await api.fsRename(`${base}/${c.actual}`, want);
      haptic("confirm");
      toast(`Renombrado a «${want}». Pruébalo otra vez.`);
      checkFiles();
    } catch (e) {
      toast(errorText(e), "error");
    }
  }

  // ---------- Buscar al culpable ----------
  let hunt = $state(untrack(() => getHunt(engine.path)));
  let huntBusy = $state(false);
  let where = $state(untrack(() => hunt?.where || "Freeplay"));
  const PLACES = ["Freeplay", "Modo historia", "Al jugar una canción", "Al abrir el juego", "Menú de mods", "Otro lado"];
  let modsById = $state({});

  onMount(async () => {
    loadLogs();
    const r = await api.listMods(engine.path, folder).catch(() => null);
    modsById = Object.fromEntries((r?.mods || []).map((m) => [m.id, m]));
  });

  const titleOf = (id) => modsById[id]?.title || id;

  async function begin() {
    const r = await api.listMods(engine.path, folder).catch((e) => (toast(errorText(e), "error"), null));
    if (!r) return;
    const on = r.mods.filter((m) => m.enabled).map((m) => m.id);
    if (!on.length) return toast("No tienes mods prendidos en este motor", "error");
    huntBusy = true;
    hunt = startHunt(engine.path, folder, on, where);
    try {
      await applyRound(engine.path, hunt);
      onChanged?.();
    } catch (e) {
      toast(errorText(e), "error");
    }
    huntBusy = false;
    haptic("confirm");
  }

  async function reply(crashed) {
    haptic(crashed ? "heavy" : "confirm");
    huntBusy = true;
    hunt = answer({ ...hunt }, crashed);
    saveHunt(engine.path, hunt);
    try {
      if (hunt.phase === "half") await applyRound(engine.path, hunt);
      else if (hunt.phase === "done" || hunt.phase === "notmod") await api.applyProfile(engine.path, folder, hunt.original);
      onChanged?.();
    } catch (e) {
      toast(errorText(e), "error");
    }
    huntBusy = false;
  }

  async function cancelHunt() {
    huntBusy = true;
    try {
      await restoreHunt(engine.path, hunt);
      toast("Tus mods quedaron como estaban");
    } catch (e) {
      toast(errorText(e), "error");
    }
    hunt = null;
    huntBusy = false;
    onChanged?.();
  }

  async function finish(keepOff) {
    huntBusy = true;
    try {
      await restoreHunt(engine.path, hunt, keepOff ? hunt.culprit : "");
      toast(keepOff ? `Listo: «${titleOf(hunt.culprit)}» quedó apagado` : "Tus mods quedaron como estaban");
    } catch (e) {
      toast(errorText(e), "error");
    }
    hunt = null;
    huntBusy = false;
    scan(true);
    onChanged?.();
  }

  // Revisar y reparar al culpable directo desde aquí.
  let repair = $state(null);
  let repairBusy = $state(false);
  async function checkCulprit(fix = false) {
    const id = hunt?.culprit;
    if (!id) return;
    const m = modsById[id];
    const path = `${engine.path}/${m?.in_disabled ? safApi.offDir(engine.path, folder) : folder}/${id}`;
    repairBusy = true;
    try {
      repair = await api.checkMod(path, fix, `${dirs().backups}/Arreglos/${id.replace(/[\\/:*?"<>|]/g, "_")}`);
      if (fix) toast(`${repair.fixed} archivo(s) arreglado(s)`);
    } catch (e) {
      toast(errorText(e), "error");
    }
    repairBusy = false;
  }

  function play() {
    if (!info.app) return toast("Vincula la app del juego en Ajustes del motor", "error");
    api.launchApp(info.app.package).catch((e) => toast(errorText(e), "error"));
  }

  let progress = $derived(hunt ? Math.min(100, Math.round(((hunt.round || 0) / (hunt.round + roundsLeft(hunt))) * 100)) : 0);
</script>

<Panel {onClose} title="¿El juego se cierra?" subtitle={info.fullName}>
  <div class="tabs">
    <button class:on={tab === "log"} onclick={() => (tab = "log")}><Icon name="fileText" size={16} /> Qué pasó</button>
    <button class:on={tab === "hunt"} onclick={() => (tab = "hunt")}><Icon name="search" size={16} /> Buscar al culpable{#if hunt}<i></i>{/if}</button>
  </div>

  {#if tab === "log"}
    <div in:fade={{ duration: motion(200) }}>
      {#if logBusy && !logs}
        <div class="center"><Loader label="Buscando registros de crasheo…" /></div>
      {:else if !logs?.length}
        <div class="card soft">
          <Icon name="info" size={20} />
          <p>No encontré registros de crasheo en la carpeta del motor. Algunos ports no los guardan. Usa <b>Buscar al culpable</b>: va apagando mods hasta dar con el que lo cierra.</p>
        </div>
      {:else}
        {#if logs.length > 1}
          <div class="logs no-ptr">
            {#each logs as l, i}
              <button class:on={logIdx === i} onclick={() => openLog(i)}>{timeAgo(l.modified)}<small>{l.name}</small></button>
            {/each}
          </div>
        {/if}
        {#if report}
          <div class="card main" in:fly={{ y: 10, duration: motion(250) }}>
            <span class="big-ico"><Icon name="alert" size={24} /></span>
            <div>
              <b>Se cerró {report.where || "jugando"}</b>
              <small>{timeAgo(logs[logIdx].modified)}</small>
            </div>
          </div>
          {#if report.hint}<p class="hint"><Icon name="sparkle" size={15} /> {report.hint}</p>{/if}
          <p class="err">{report.error}</p>

          {#if checks.length}
            <h3>Archivos que menciona</h3>
            {#each checks as c}
              <div class="file {c.state}">
                <Icon name={c.state === "ok" ? "check" : c.state === "case" ? "tag" : "close"} size={16} stroke={2.6} />
                <span>
                  <b>{c.rel}</b>
                  <small>
                    {#if c.state === "ok"}Sí existe{c.mod ? ` en ${titleOf(c.mod)}` : ""}
                    {:else if c.state === "case"}Existe como «{c.actual}» en {titleOf(c.mod)}: cambian las mayúsculas
                    {:else}No existe en ningún mod activo: falta este archivo{/if}
                  </small>
                </span>
                {#if c.state === "case"}<button class="mini" onclick={() => fixCase(c)}>Arreglar</button>{/if}
              </div>
            {/each}
          {/if}

          {#if report.mods.length}
            <h3>Mods que aparecen en el error</h3>
            <div class="mods">
              {#each report.mods as m}<span class="chip">{titleOf(m)}</span>{/each}
            </div>
          {/if}

          <button class="raw-btn" onclick={() => (showRaw = !showRaw)}>{showRaw ? "Ocultar" : "Ver"} el registro completo</button>
          {#if showRaw}<pre class="raw" transition:slide={{ duration: motion(220) }}>{logText}</pre>{/if}
        {/if}
      {/if}
    </div>
  {:else}
    <div in:fade={{ duration: motion(200) }}>
      {#if !hunt}
        <div class="card hero">
          <span class="big-ico c"><Icon name="search" size={26} /></span>
          <b>Encuentra el mod que lo cierra</b>
          <p>Voy apagando la mitad de tus mods en cada ronda. Tú solo abres el juego, vas a donde se cierra y me dices qué pasó. Con 16 mods son unas 5 rondas. Al final te los regreso como estaban.</p>
        </div>
        <h3>¿Dónde se cierra?</h3>
        <div class="places">
          {#each PLACES as p}<button class:on={where === p} onclick={() => { haptic(); where = p; }}>{p}</button>{/each}
        </div>
        <button class="btn btn-main full" onclick={begin} disabled={huntBusy}>
          {#if huntBusy}<Loader size={6} color="#fff" />{:else}<Icon name="play" size={17} /> Empezar{/if}
        </button>
      {:else if hunt.phase === "zero" || hunt.phase === "half"}
        <div class="prog"><i style="width:{Math.max(6, progress)}%"></i></div>
        <p class="round">Ronda {hunt.round + 1} · faltan unas {roundsLeft(hunt) + (hunt.phase === "zero" ? 1 : 0)}</p>
        <div class="card step" in:fly={{ y: 12, duration: motion(260) }}>
          {#if hunt.phase === "zero"}
            <b>Primero, con todos los mods apagados</b>
            <p>Así sé si el problema es de un mod o de otra cosa.</p>
          {:else}
            <b>Dejé prendidos {hunt.testing.length} de {hunt.candidates.length} sospechosos</b>
            <div class="mods">
              {#each hunt.testing as id}<span class="chip on">{titleOf(id)}</span>{/each}
            </div>
          {/if}
          <ol>
            <li>Abre el juego.</li>
            <li>Ve a <b>{hunt.where}</b> y haz lo que hacías.</li>
            <li>Regresa aquí y dime qué pasó.</li>
          </ol>
          <button class="btn ghost full" onclick={play}><Icon name="play" size={16} /> Abrir el juego</button>
        </div>
        <div class="answers">
          <button class="ans bad" onclick={() => reply(true)} disabled={huntBusy}><Icon name="close" size={20} stroke={2.6} /><b>Se cerró</b></button>
          <button class="ans ok" onclick={() => reply(false)} disabled={huntBusy}><Icon name="check" size={20} stroke={2.6} /><b>Funcionó bien</b></button>
        </div>
        <button class="cancel" onclick={cancelHunt} disabled={huntBusy}>Cancelar y regresar mis mods como estaban</button>
      {:else if hunt.phase === "notmod"}
        <div class="card hero">
          <span class="big-ico w"><Icon name="info" size={26} /></span>
          <b>No es por un mod activo</b>
          <p>Con todos los mods apagados también se cerró. Puede ser algo suelto dentro de mods/ (carpetas como images, songs o scripts), un archivo del juego o que el celular se quede sin memoria. Ya regresé tus mods como estaban.</p>
        </div>
        <button class="btn btn-main full" onclick={() => { clearHunt(engine.path); hunt = null; tab = "log"; }}>Ver el registro de crasheo</button>
      {:else}
        <div class="card culprit" in:fly={{ y: 14, duration: motion(300) }}>
          <span class="big-ico r"><Icon name="alert" size={26} /></span>
          <small>El culpable es</small>
          <b>{titleOf(hunt.culprit)}</b>
          <p>Con este mod prendido el juego se cierra ({hunt.where}); sin él, funciona.</p>
        </div>
        {#if repair}
          <div class="card soft" transition:slide={{ duration: motion(200) }}>
            <Icon name="shield" size={18} />
            <p>{repair.items.length ? `${repair.items.length} problema(s): ${repair.fixable} se pueden arreglar.` : "No encontré archivos dañados; puede ser un archivo que falta o algo de lógica en sus scripts."}</p>
          </div>
        {/if}
        <div class="col">
          <button class="btn btn-main full" onclick={() => (repair?.fixable ? checkCulprit(true) : checkCulprit())} disabled={repairBusy}>
            {#if repairBusy}<Loader size={6} color="#fff" />{:else}<Icon name="wand" size={17} /> {repair?.fixable ? `Arreglar ${repair.fixable} archivo(s)` : "Revisar y reparar sus archivos"}{/if}
          </button>
          <button class="btn ghost full" onclick={() => finish(true)} disabled={huntBusy}><Icon name="power" size={16} /> Dejarlo apagado y prender los demás</button>
          <button class="btn ghost full" onclick={() => finish(false)} disabled={huntBusy}><Icon name="undo" size={16} /> Regresar todo como estaba</button>
          <button class="btn ghost full" onclick={() => (tab = "log")}><Icon name="fileText" size={16} /> Ver el registro de crasheo</button>
        </div>
      {/if}
    </div>
  {/if}
</Panel>

<style>
  .tabs {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 6px;
    padding: 4px;
    margin-bottom: 14px;
    border-radius: 16px;
    background: var(--card);
    border: 1px solid var(--line);
  }

  .tabs button {
    position: relative;
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 6px;
    padding: 10px 6px;
    border-radius: 12px;
    font-weight: 800;
    font-size: 0.84rem;
    color: var(--muted);
  }

  .tabs button.on {
    color: #0b0912;
    background: linear-gradient(120deg, var(--accent-3), var(--accent));
  }

  .tabs i {
    width: 8px;
    height: 8px;
    border-radius: 50%;
    background: var(--accent-2);
  }

  .center {
    padding: 40px 0;
    display: grid;
    place-items: center;
  }

  .card {
    padding: 16px;
    border-radius: 20px;
    background: var(--card);
    border: 1px solid var(--line);
  }

  .card p {
    margin: 6px 0 0;
    color: var(--muted);
    font-size: 0.86rem;
    line-height: 1.5;
  }

  .card.soft {
    display: flex;
    gap: 10px;
    align-items: flex-start;
    color: var(--accent-3);
  }

  .card.soft p {
    margin: 0;
  }

  .card.main {
    display: flex;
    align-items: center;
    gap: 12px;
    background: linear-gradient(120deg, rgba(255, 107, 122, 0.16), var(--card));
    border-color: rgba(255, 107, 122, 0.3);
  }

  .card.main div {
    display: flex;
    flex-direction: column;
  }

  .card.main small {
    color: var(--muted);
    font-size: 0.78rem;
  }

  .big-ico {
    width: 50px;
    height: 50px;
    flex: none;
    border-radius: 16px;
    display: grid;
    place-items: center;
    color: #0b0912;
    background: var(--danger);
  }

  .big-ico.c {
    background: var(--accent-3);
  }

  .big-ico.w {
    background: var(--warn);
  }

  .big-ico.r {
    background: var(--danger);
    animation: pulse 1.6s ease-in-out infinite;
  }

  @keyframes pulse {
    50% {
      box-shadow: 0 0 0 10px rgba(255, 107, 122, 0.15);
    }
  }

  .card.hero,
  .card.culprit {
    display: flex;
    flex-direction: column;
    align-items: center;
    text-align: center;
    gap: 6px;
    padding: 22px 18px;
  }

  .card.hero b,
  .card.culprit b {
    font-size: 1.12rem;
  }

  .card.culprit b {
    font-size: 1.35rem;
    color: var(--danger);
  }

  .card.culprit small {
    color: var(--muted);
  }

  .hint {
    display: flex;
    gap: 8px;
    margin: 12px 2px 4px;
    font-size: 0.86rem;
    line-height: 1.45;
    color: var(--accent-3);
  }

  .err {
    margin: 8px 0;
    padding: 10px 12px;
    border-radius: 12px;
    background: rgba(0, 0, 0, 0.35);
    font-family: ui-monospace, monospace;
    font-size: 0.75rem;
    color: #fecaca;
    word-break: break-word;
  }

  h3 {
    margin: 18px 2px 8px;
    font-size: 0.8rem;
    text-transform: uppercase;
    letter-spacing: 0.4px;
    color: var(--muted);
  }

  .logs {
    display: flex;
    gap: 6px;
    overflow-x: auto;
    scrollbar-width: none;
    margin-bottom: 12px;
  }

  .logs button {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    padding: 8px 12px;
    border-radius: 13px;
    background: var(--card);
    border: 1px solid var(--line);
    font-size: 0.8rem;
    font-weight: 800;
    white-space: nowrap;
  }

  .logs button small {
    font-weight: 500;
    color: var(--muted);
    font-size: 0.68rem;
  }

  .logs button.on {
    border-color: var(--accent);
  }

  .file {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 10px 12px;
    border-radius: 14px;
    background: var(--card);
    margin-bottom: 6px;
  }

  .file span {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
  }

  .file b {
    font-size: 0.82rem;
    word-break: break-all;
  }

  .file small {
    color: var(--muted);
    font-size: 0.74rem;
  }

  .file.ok {
    color: var(--ok);
  }

  .file.case {
    color: var(--warn);
  }

  .file.missing {
    color: var(--danger);
  }

  .mini {
    padding: 7px 11px;
    border-radius: 10px;
    font-size: 0.74rem;
    font-weight: 800;
    color: #0b0912;
    background: var(--warn);
  }

  .mods {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
    margin-top: 8px;
  }

  .chip {
    padding: 5px 10px;
    border-radius: 99px;
    font-size: 0.74rem;
    font-weight: 700;
    background: var(--card-strong);
  }

  .chip.on {
    color: #0b0912;
    background: var(--ok);
  }

  .raw-btn {
    margin-top: 14px;
    color: var(--accent-3);
    font-weight: 700;
    font-size: 0.84rem;
  }

  .raw {
    margin-top: 8px;
    max-height: 340px;
    overflow: auto;
    padding: 12px;
    border-radius: 12px;
    background: rgba(0, 0, 0, 0.4);
    font-size: 0.7rem;
    white-space: pre-wrap;
    word-break: break-word;
    user-select: text;
    -webkit-user-select: text;
  }

  .places {
    display: flex;
    flex-wrap: wrap;
    gap: 7px;
    margin-bottom: 16px;
  }

  .places button {
    padding: 9px 13px;
    border-radius: 99px;
    background: var(--card);
    border: 1px solid var(--line);
    font-weight: 700;
    font-size: 0.82rem;
  }

  .places button.on {
    color: #0b0912;
    background: var(--accent-3);
    border-color: var(--accent-3);
  }

  .btn {
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 8px;
    padding: 14px;
    border-radius: 16px;
    font-weight: 800;
  }

  .btn.full {
    width: 100%;
  }

  .btn.ghost {
    background: var(--card-strong);
  }

  .col {
    display: grid;
    gap: 8px;
    margin-top: 14px;
  }

  .prog {
    height: 8px;
    border-radius: 9px;
    background: var(--card-strong);
    overflow: hidden;
  }

  .prog i {
    display: block;
    height: 100%;
    border-radius: 9px;
    background: linear-gradient(90deg, var(--accent-3), var(--accent));
    transition: width 0.6s var(--ease);
  }

  .round {
    margin: 8px 2px 12px;
    color: var(--muted);
    font-size: 0.8rem;
    font-weight: 700;
  }

  .step ol {
    margin: 12px 0;
    padding-left: 20px;
    color: var(--muted);
    font-size: 0.88rem;
    line-height: 1.6;
  }

  .step ol b {
    color: var(--text);
  }

  .answers {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 10px;
    margin-top: 14px;
  }

  .ans {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 6px;
    padding: 18px 10px;
    border-radius: 20px;
    font-size: 0.95rem;
  }

  .ans.bad {
    color: var(--danger);
    background: rgba(255, 107, 122, 0.12);
    border: 1px solid rgba(255, 107, 122, 0.35);
  }

  .ans.ok {
    color: var(--ok);
    background: rgba(74, 222, 128, 0.12);
    border: 1px solid rgba(74, 222, 128, 0.35);
  }

  .cancel {
    width: 100%;
    margin-top: 16px;
    padding: 10px;
    color: var(--muted);
    font-size: 0.82rem;
    font-weight: 700;
  }
</style>
