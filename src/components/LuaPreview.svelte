<script>
  // Vista previa de un .lua: lo corre y dibuja cómo se vería en el juego (1280×720).
  import { onMount, onDestroy } from "svelte";
  import { fly } from "svelte/transition";
  import { onBack } from "../lib/back.js";
  import { api } from "../lib/api.js";
  import { motion } from "../lib/store.svelte.js";
  import { createRunner } from "../lib/luapreview.js";
  import Icon from "./Icon.svelte";
  import Loader from "./Loader.svelte";

  let { code, path, onClose } = $props();

  let canvas = $state(null);
  let runner = null;
  let loading = $state(true);
  let logs = $state([]);
  let info = $state({ step: 0, beat: 0, playing: false, unknown: [] });
  let bpm = $state(120);
  let goStep = $state("");
  let tab = $state("log");

  $effect(() => onBack(() => onClose?.()));

  function addLog(level, text) {
    logs = [...logs.slice(-150), { level, text, t: Date.now() }];
  }

  async function guessBpm() {
    // Si el script está en data/<canción>/, el BPM sale de su chart.
    const m = path.match(/^(.*\/data\/[^/]+)\//);
    if (!m) return;
    try {
      const list = await api.fsList(m[1]);
      const chart = list.find((e) => !e.dir && /\.json$/i.test(e.name) && !/events|dialogue/i.test(e.name));
      if (!chart) return;
      const j = JSON.parse(await api.fsReadText(chart.path));
      const b = j?.song?.bpm || j?.bpm;
      if (b) {
        bpm = b;
        addLog("info", `BPM ${b} (de ${chart.name})`);
      }
    } catch {
      /* se queda en 120 */
    }
  }

  async function start() {
    runner?.destroy();
    logs = [];
    loading = true;
    try {
      runner = await createRunner({
        canvas,
        code,
        path,
        bpm,
        readText: (p) => api.fsReadText(p),
        imageUrl: (p) => api.fileUrl(p),
        onLog: addLog,
        onState: (s) => (info = s),
      });
      runner.play?.();
    } catch (e) {
      addLog("error", "No se pudo arrancar la vista previa: " + (e?.message || e));
    }
    loading = false;
  }

  onMount(async () => {
    await guessBpm();
    start();
  });
  onDestroy(() => runner?.destroy());

  function toggle() {
    if (!runner) return;
    info.playing ? runner.pause() : runner.play();
  }

  function seek() {
    const n = Number(goStep);
    if (!runner || isNaN(n)) return;
    if (n < info.step) {
      // Para regresar hay que empezar de nuevo.
      start().then(() => runner?.seek(n));
    } else runner.seek(n);
  }
</script>

<div class="pv" in:fly={{ y: 30, duration: motion(240) }}>
  <header>
    <button class="round" onclick={() => onClose?.()} aria-label="Cerrar"><Icon name="back" size={22} stroke={2.2} /></button>
    <div class="t">
      <b>Vista previa</b>
      <small>{path.split("/").pop()} · paso {info.step} · beat {info.beat}</small>
    </div>
  </header>

  <div class="stage">
    <canvas bind:this={canvas} width="1280" height="720"></canvas>
    {#if loading}<div class="cover"><Loader label="Preparando…" /></div>{/if}
  </div>

  <div class="ctrl">
    <button class="main" onclick={toggle}><Icon name={info.playing ? "pause" : "play"} size={18} /> {info.playing ? "Pausa" : "Seguir"}</button>
    <button onclick={start}><Icon name="refresh" size={17} /> Reiniciar</button>
    <label class="num">BPM <input type="number" bind:value={bpm} onchange={() => runner?.setBpm(bpm)} /></label>
    <label class="num">Paso <input type="number" bind:value={goStep} placeholder="128" onkeydown={(e) => e.key === "Enter" && seek()} /></label>
    <button onclick={seek} disabled={goStep === ""}><Icon name="chevron" size={17} /> Ir</button>
  </div>

  <div class="tabs">
    <button class:on={tab === "log"} onclick={() => (tab = "log")}>Registro ({logs.length})</button>
    <button class:on={tab === "unk"} onclick={() => (tab = "unk")}>No simulado ({info.unknown.length})</button>
  </div>
  <div class="out">
    {#if tab === "log"}
      {#each [...logs].reverse() as l}
        <p class={l.level}>{l.level === "print" ? "debugPrint: " : ""}{l.text}</p>
      {:else}
        <p class="muted">Aquí salen los errores del script, lo que imprime con debugPrint y avisos.</p>
      {/each}
    {:else}
      {#each info.unknown as u}
        <p class="warn">{u}</p>
      {:else}
        <p class="muted">Todo lo que usa el script se pudo simular.</p>
      {/each}
      <p class="muted">Lo de esta lista no se ve aquí, pero puede funcionar bien en el juego. Personajes, flechas y barra son siluetas.</p>
    {/if}
  </div>
</div>

<style>
  .pv {
    position: fixed;
    inset: 0;
    z-index: 30;
    display: flex;
    flex-direction: column;
    background: var(--panel);
    padding-top: var(--top);
  }

  header {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 6px 12px 8px;
  }

  .t {
    display: flex;
    flex-direction: column;
    min-width: 0;
  }

  .t small {
    color: var(--muted);
    font-size: 0.74rem;
  }

  .round {
    width: 42px;
    height: 42px;
    display: grid;
    place-items: center;
    border-radius: 14px;
    color: var(--text);
    background: var(--card);
  }

  .stage {
    position: relative;
    margin: 0 12px;
    border-radius: 14px;
    overflow: hidden;
    border: 1px solid var(--line);
    background: #000;
    aspect-ratio: 16 / 9;
    max-height: 52vh;
  }

  canvas {
    width: 100%;
    height: 100%;
    display: block;
    object-fit: contain;
  }

  .cover {
    position: absolute;
    inset: 0;
    display: grid;
    place-items: center;
    background: rgba(0, 0, 0, 0.6);
  }

  .ctrl {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px;
    padding: 10px 12px 6px;
  }

  .ctrl button {
    display: flex;
    align-items: center;
    gap: 6px;
    padding: 9px 12px;
    border-radius: 12px;
    font-weight: 700;
    color: var(--text);
    background: var(--card);
    border: 1px solid var(--line);
  }

  .ctrl .main {
    color: #0b0912;
    background: linear-gradient(120deg, var(--accent), var(--accent-3));
    border: 0;
  }

  .num {
    display: flex;
    align-items: center;
    gap: 6px;
    font-size: 0.8rem;
    color: var(--muted);
  }

  .num input {
    width: 64px;
    padding: 8px;
    border-radius: 10px;
    color: var(--text);
    background: var(--card);
    border: 1px solid var(--line);
  }

  .tabs {
    display: flex;
    gap: 6px;
    padding: 4px 12px;
  }

  .tabs button {
    padding: 7px 12px;
    border-radius: 999px;
    font-size: 0.8rem;
    font-weight: 700;
    color: var(--muted);
    background: transparent;
  }

  .tabs button.on {
    color: var(--text);
    background: var(--card-strong);
  }

  .out {
    flex: 1;
    overflow: auto;
    padding: 6px 14px 20px;
    font-family: ui-monospace, monospace;
    font-size: 0.78rem;
  }

  .out p {
    margin: 0 0 5px;
    line-height: 1.4;
    word-break: break-word;
  }

  .out .error {
    color: #ff8fa3;
  }

  .out .warn {
    color: #ffd166;
  }

  .out .print {
    color: #8be9fd;
  }

  .out .info,
  .muted {
    color: var(--muted);
  }
</style>
