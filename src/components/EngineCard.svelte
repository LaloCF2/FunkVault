<script>
  import { engineInfo } from "../lib/store.svelte.js";

  let { engine, index = 0, onOpen } = $props();

  let info = $derived(engineInfo(engine));
  let total = $derived(engine.folders.reduce((n, f) => n + f.enabled + f.disabled, 0));
  let active = $derived(engine.folders.reduce((n, f) => n + f.enabled, 0));
  let pct = $derived(total ? Math.round((active / total) * 100) : 0);
</script>

<button
  class="card rise"
  style="--d:{index * 80}ms; --c:{info.style.color}; --g:{info.style.glow}"
  onclick={() => onOpen(engine)}
>
  {#if info.icon}
    <img class="backdrop" src={info.icon} alt="" />
  {/if}
  <div class="shade"></div>

  <div class="top">
    {#if info.icon}
      <img class="icon" src={info.icon} alt="" />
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
    {#if info.baseVersion}<span class="chip v">Base {info.baseVersion}</span>{/if}
    {#if info.fnfVersion}<span class="chip">FNF {info.fnfVersion}</span>{/if}
    {#each engine.folders as f}
      <span class="chip">{f.name}/</span>
    {/each}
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
    padding: 16px;
    text-align: left;
    border-radius: var(--radius);
    background:
      linear-gradient(#120f1c, #120f1c) padding-box,
      linear-gradient(140deg, var(--c), transparent 45%, rgba(255, 255, 255, 0.08)) border-box;
    border: 1px solid transparent;
    box-shadow: 0 14px 40px rgba(0, 0, 0, 0.35);
  }

  .backdrop {
    position: absolute;
    inset: -40%;
    width: 180%;
    height: 180%;
    object-fit: cover;
    filter: blur(40px) saturate(1.6);
    opacity: 0.28;
  }

  .shade {
    position: absolute;
    inset: 0;
    background:
      radial-gradient(120% 90% at 0% 0%, var(--g), transparent 60%),
      linear-gradient(180deg, transparent, rgba(7, 6, 13, 0.6));
  }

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
    background: linear-gradient(90deg, var(--c), #fff);
    box-shadow: 0 0 12px var(--g);
    transition: width 0.8s var(--ease);
  }
</style>
