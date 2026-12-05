<script>
  import { engineInfo } from "../lib/store.svelte.js";
  import { lookVars, normLook } from "../lib/look.js";
  import { longPress } from "../lib/gestures.js";
  import Icon from "./Icon.svelte";

  /** `preview`: la usa el editor de apariencia (sin animación de entrada ni toque). */
  let { engine, index = 0, onOpen = null, onLong = null, previewLook = null, preview = false } = $props();

  let info = $derived(engineInfo(engine));
  let look = $derived(normLook(previewLook ?? info.look));
  let lv = $derived(lookVars(look, info.baseColor));
  let total = $derived(engine.folders.reduce((n, f) => n + f.enabled + f.disabled, 0));
  let active = $derived(engine.folders.reduce((n, f) => n + f.enabled, 0));
  let pct = $derived(total ? Math.round((active / total) * 100) : 0);
  let needsAccess = $derived(Boolean(engine.locked && !engine.granted));
</script>

<button
  class="card bg-{look.bg} ink-{lv.ink}"
  class:rise={!preview}
  class:preview
  style="--d:{index * 80}ms; {lv.vars}"
  onclick={() => onOpen?.(engine)}
  use:longPress={() => onLong?.(engine)}
>
  <div class="layer" aria-hidden="true">
    {#if info.icon && (look.bg === "aurora" || look.bg === "glass" || look.bg === "icon")}
      <img class="backdrop" src={info.icon} alt="" decoding="async" />
    {/if}
    {#if look.bg === "mesh"}
      {#each lv.pal as col, n}<i class="blob b{n + 1}" style="background:{col}"></i>{/each}
    {/if}
    <div class="shade"></div>
  </div>

  <div class="top">
    {#if info.icon}
      <img class="icon" src={info.icon} alt="" decoding="async" />
    {:else}
      <div class="icon letter">{info.style.label}</div>
    {/if}
    <div class="info">
      <div class="name">{info.fullName}</div>
      <div class="path">{engine.id}</div>
    </div>
    <svg class="chev" viewBox="0 0 24 24" width="22" height="22" fill="none" stroke="currentColor" stroke-width="2.4" stroke-linecap="round"><path d="M9 6l6 6-6 6" /></svg>
  </div>

  <div class="chips">
    {#if info.baseVersion}<span class="chip v">{info.style.name === "Otro" ? "Base" : info.style.name} {info.baseVersion}</span>{/if}
    {#if info.fnfVersion && engine.kind !== "vslice"}<span class="chip">FNF {info.fnfVersion}</span>{/if}
    {#each engine.folders as f}
      <span class="chip">{f.name}/</span>
    {/each}
    {#if needsAccess}<span class="chip warn"><Icon name="shield" size={11} stroke={2.6} /> Toca para dar acceso</span>{/if}
    {#if !engine.known}<span class="chip warn">detectado</span>{/if}
  </div>

  <div class="meter">
    <div class="meter-text"><b>{active}</b> activos <span>de {total} mods</span></div>
    <div class="bar"><i style="width:{pct}%"></i></div>
  </div>
</button>

<style>
  .card {
    width: 100%;
    position: relative;
    overflow: hidden;
    isolation: isolate;
    padding: 16px;
    text-align: left;
    border-radius: var(--radius);
    background:
      linear-gradient(var(--card-base, #120f1c), var(--card-base, #120f1c)) padding-box,
      linear-gradient(140deg, var(--c), transparent 45%, rgba(255, 255, 255, 0.08)) border-box;
    border: 1px solid transparent;
    box-shadow: 0 14px 40px rgba(0, 0, 0, 0.35);
    contain: layout paint;
    transition: transform 0.25s var(--spring);
  }

  .card:active:not(.preview) {
    transform: scale(0.985);
  }

  .layer {
    position: absolute;
    inset: 0;
    z-index: -1;
    border-radius: inherit;
    overflow: hidden;
    pointer-events: none;
  }

  .backdrop {
    position: absolute;
    inset: -40%;
    width: 180%;
    height: 180%;
    object-fit: cover;
    filter: blur(40px) saturate(1.6);
    opacity: calc(0.12 + var(--k) * 0.32);
  }

  .shade {
    position: absolute;
    inset: 0;
    background:
      radial-gradient(120% 90% at 0% 0%, var(--ca), transparent 60%),
      radial-gradient(90% 80% at 100% 100%, var(--c3a), transparent 65%),
      linear-gradient(180deg, transparent, rgba(7, 6, 13, 0.6));
  }

  /* ---------- Fondos ---------- */
  .bg-gradient .shade {
    background:
      linear-gradient(var(--ang), var(--grad)),
      linear-gradient(180deg, transparent 40%, rgba(7, 6, 13, 0.45));
  }

  .bg-solid {
    background:
      linear-gradient(var(--ang), var(--bands)) padding-box,
      linear-gradient(140deg, var(--bar)) border-box;
  }

  .bg-solid .shade {
    background: linear-gradient(180deg, rgba(255, 255, 255, 0.06), transparent 50%, rgba(0, 0, 0, 0.18));
  }

  .bg-glass {
    background:
      linear-gradient(rgba(255, 255, 255, calc(0.04 + var(--k) * 0.06)), rgba(255, 255, 255, 0.02)) padding-box,
      linear-gradient(140deg, rgba(255, 255, 255, 0.45), rgba(255, 255, 255, 0.05) 40%, var(--c)) border-box;
    backdrop-filter: blur(18px) saturate(1.4);
    -webkit-backdrop-filter: blur(18px) saturate(1.4);
  }

  .bg-glass .backdrop {
    filter: blur(28px) saturate(1.8);
    opacity: calc(0.18 + var(--k) * 0.3);
  }

  .bg-glass .shade {
    background:
      linear-gradient(115deg, rgba(255, 255, 255, 0.16) 0%, rgba(255, 255, 255, 0.02) 32%, transparent 33%),
      radial-gradient(90% 80% at 100% 100%, var(--ca), transparent 70%),
      radial-gradient(70% 70% at 0% 100%, var(--c2a), transparent 70%);
  }

  .bg-mesh .shade {
    background: linear-gradient(180deg, transparent 30%, rgba(7, 6, 13, 0.5));
  }

  .blob {
    position: absolute;
    width: 70%;
    aspect-ratio: 1;
    border-radius: 50%;
    filter: blur(36px);
    opacity: calc(0.25 + var(--k) * 0.55);
    animation: drift 14s ease-in-out infinite alternate;
  }

  .b1 {
    left: -20%;
    top: -40%;
  }

  .b2 {
    right: -25%;
    top: 10%;
    animation-delay: -5s;
  }

  .b3 {
    left: 20%;
    bottom: -60%;
    animation-delay: -9s;
  }

  .b4 {
    right: 5%;
    top: -55%;
    width: 50%;
    animation-delay: -3s;
  }

  .b5 {
    left: -15%;
    bottom: -45%;
    width: 50%;
    animation-delay: -11s;
  }

  @keyframes drift {
    to {
      transform: translate(12%, 8%) scale(1.15);
    }
  }

  .bg-neon {
    background:
      linear-gradient(#07060c, #07060c) padding-box,
      linear-gradient(var(--ang, 135deg), var(--ring)) border-box;
    border-width: 1.5px;
    box-shadow:
      0 0 calc(8px + var(--k) * 22px) var(--g),
      inset 0 0 calc(6px + var(--k) * 18px) var(--g);
    animation: neonPulse 3.2s ease-in-out infinite;
  }

  .bg-neon .shade {
    background: radial-gradient(80% 60% at 50% 120%, var(--ca), transparent 70%);
  }

  .bg-neon .name {
    text-shadow: 0 0 12px var(--g);
  }

  @keyframes neonPulse {
    50% {
      box-shadow:
        0 0 calc(14px + var(--k) * 30px) var(--g),
        inset 0 0 calc(10px + var(--k) * 22px) var(--g);
    }
  }

  .bg-stripes .shade {
    background:
      repeating-linear-gradient(var(--ang), var(--stripes)),
      linear-gradient(180deg, rgba(7, 6, 13, 0.35), rgba(7, 6, 13, 0.75));
  }

  .bg-icon .backdrop {
    inset: 0;
    width: 100%;
    height: 100%;
    filter: blur(calc(14px - var(--k) * 10px)) saturate(1.3);
    opacity: calc(0.35 + var(--k) * 0.45);
    transform: scale(1.15);
  }

  .bg-icon .shade {
    background:
      linear-gradient(90deg, rgba(7, 6, 13, 0.88), rgba(7, 6, 13, 0.45) 70%, rgba(7, 6, 13, 0.2)),
      linear-gradient(var(--ang, 135deg), var(--grad));
    mix-blend-mode: normal;
  }

  .ink-dark {
    color: #0b0912;
  }

  .ink-dark .path,
  .ink-dark .meter-text,
  .ink-dark .chev,
  .ink-dark .chip {
    color: rgba(11, 9, 18, 0.75);
  }

  .ink-dark .chip {
    background: rgba(11, 9, 18, 0.1);
  }

  .ink-dark .chip.v {
    color: #fff;
    background: #0b0912;
  }

  .ink-dark .meter-text b {
    color: #0b0912;
  }

  :global(.reduce-motion) .blob,
  :global(.reduce-motion) .bg-neon {
    animation: none;
  }

  /* ---------- Contenido ---------- */
  .top,
  .chips,
  .meter {
    position: relative;
  }

  .top {
    display: flex;
    align-items: center;
    gap: 14px;
  }

  .icon {
    width: 58px;
    height: 58px;
    flex: none;
    border-radius: 18px;
    object-fit: cover;
    box-shadow: 0 10px 26px var(--g), 0 0 0 2px rgba(255, 255, 255, 0.08);
  }

  .letter {
    display: grid;
    place-items: center;
    font-weight: 900;
    font-size: 1.1rem;
    color: #0b0912;
    background: linear-gradient(135deg, var(--c), #fff 180%);
  }

  .info {
    flex: 1;
    min-width: 0;
  }

  .name {
    font-weight: 800;
    font-size: 1.08rem;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .path {
    color: var(--muted);
    font-size: 0.78rem;
    margin-top: 3px;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .chev {
    color: var(--muted);
    flex: none;
    transition: transform 0.3s var(--spring);
  }

  .card:active .chev {
    transform: translateX(4px);
  }

  .chips {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
    margin-top: 12px;
  }

  .chip {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    font-size: 0.7rem;
    font-weight: 600;
    padding: 4px 9px;
    border-radius: 99px;
    background: rgba(255, 255, 255, 0.07);
    color: var(--muted);
  }

  .chip.v {
    color: #0b0912;
    background: var(--c);
  }

  .chip.warn {
    color: #fde68a;
    background: rgba(250, 204, 21, 0.14);
  }

  .meter {
    margin-top: 14px;
  }

  .meter-text {
    font-size: 0.8rem;
    color: var(--muted);
    margin-bottom: 6px;
  }

  .meter-text b {
    color: var(--c);
    font-size: 1rem;
  }

  .bar {
    height: 6px;
    border-radius: 9px;
    background: rgba(255, 255, 255, 0.07);
    overflow: hidden;
  }

  .bar i {
    display: block;
    height: 100%;
    border-radius: 9px;
    background: linear-gradient(90deg, var(--bar));
    box-shadow: 0 0 12px var(--g);
    transition: width 0.8s var(--ease);
  }
</style>
