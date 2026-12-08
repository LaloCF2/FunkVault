<script>
  // Modo creador: descargas de LaloCF Ports (las mismas que cuenta la página en Firebase).
  import { onMount } from "svelte";
  import { fly, fade } from "svelte/transition";
  import { onBack } from "../lib/back.js";
  import { panelIn, panelOut } from "../lib/anim.js";
  import { api, errorText, log } from "../lib/api.js";
  import { motion } from "../lib/store.svelte.js";
  import { WEB } from "../lib/config.js";
  import { loadCatalog, cachedCatalog, weekKey, dayKey, KINDS } from "../lib/lalocf.js";
  import { openLayer } from "../lib/nav.js";
  import { haptic } from "../lib/haptics.js";
  import { thumb, fallback } from "../lib/img.js";
  import Icon from "./Icon.svelte";
  import Loader from "./Loader.svelte";
  import { pullRefresh } from "../lib/gestures.js";

  let { onClose } = $props();
  $effect(() => onBack(() => onClose()));

  let loading = $state(true);
  let error = $state("");
  let totals = $state({}); // id -> n
  let week = $state({});
  let lastWeek = $state({});
  let today = $state({});
  let days = $state([]); // [{ key, label, n }]
  let items = $state([]); // catálogo
  let tab = $state("week");
  let kind = $state("all");
  let updated = $state(0);

  async function get(path) {
    const r = await api.httpText(`${WEB.firebase}/${path}.json`);
    if (!r || r.status >= 400) throw new Error(`Firebase respondió ${r?.status || "nada"}`);
    return JSON.parse(r.body || "null") || {};
  }

  const sum = (o) => Object.values(o || {}).reduce((a, b) => a + (Number(b) || 0), 0);
  const DAYS = ["dom", "lun", "mar", "mié", "jue", "vie", "sáb"];

  async function load() {
    loading = true;
    error = "";
    try {
      const now = new Date();
      const prev = new Date(now.getTime() - 7 * 86400e3);
      const dayDates = Array.from({ length: 14 }, (_, i) => new Date(now.getTime() - (13 - i) * 86400e3));
      const [cat, t, w, lw, ...ds] = await Promise.all([
        loadCatalog().catch(() => cachedCatalog()),
        get("downloads"),
        get(`downloads_week/${weekKey(now)}`).catch(() => ({})),
        get(`downloads_week/${weekKey(prev)}`).catch(() => ({})),
        ...dayDates.map((d) => get(`downloads_day/${dayKey(d)}`).catch(() => ({}))),
      ]);
      items = cat?.items || [];
      totals = t;
      week = w;
      lastWeek = lw;
      today = ds[ds.length - 1] || {};
      days = dayDates.map((d, i) => ({ key: dayKey(d), label: i === 13 ? "hoy" : DAYS[d.getDay()], date: d.getDate(), n: sum(ds[i]) }));
      updated = Date.now();
    } catch (e) {
      error = errorText(e);
      log("info", "Estadísticas: " + error);
    }
    loading = false;
  }

  onMount(load);

  let byId = $derived(new Map(items.map((i) => [i.id, i])));
  let source = $derived(tab === "week" ? week : tab === "today" ? today : totals);
  let ranking = $derived(
    Object.entries(source || {})
      .map(([id, n]) => ({ id, n: Number(n) || 0, item: byId.get(id) }))
      .filter((r) => r.n > 0 && (kind === "all" || r.item?.kind === kind))
      .sort((a, b) => b.n - a.n)
      .slice(0, 30)
  );
  let maxN = $derived(Math.max(1, ...ranking.map((r) => r.n)));
  let maxDay = $derived(Math.max(1, ...days.map((d) => d.n)));
  let weekTotal = $derived(sum(week));
  let lastWeekTotal = $derived(sum(lastWeek));
  let diff = $derived(lastWeekTotal ? Math.round(((weekTotal - lastWeekTotal) / lastWeekTotal) * 100) : null);

  const fmt = (n) => Number(n || 0).toLocaleString("es-MX");

  function setTab(t) {
    haptic();
    tab = t;
  }
</script>

<div class="panel" in:panelIn out:panelOut>
  <header>
    <button class="round" onclick={onClose} aria-label="Atrás"><Icon name="back" size={24} stroke={2.2} /></button>
    <div class="titles">
      <h2>Estadísticas</h2>
      <small>Descargas de LaloCF Ports{updated ? ` · ${new Date(updated).toLocaleTimeString("es-MX", { hour: "2-digit", minute: "2-digit" })}` : ""}</small>
    </div>
    <button class="round" onclick={() => { haptic(); load(); }} aria-label="Actualizar" disabled={loading}>
      {#if loading}<Loader size={5} />{:else}<Icon name="refresh" size={19} />{/if}
    </button>
  </header>

  <div class="scroll" use:pullRefresh={load}>
    {#if error && !items.length}
      <p class="err"><Icon name="alert" size={16} /> {error}</p>
    {/if}

    <section class="tiles">
      {#each [{ l: "En total", v: sum(totals), c: "var(--accent)" }, { l: "Esta semana", v: weekTotal, c: "var(--accent-3)", d: diff }, { l: "Hoy", v: sum(today), c: "var(--accent-2)" }] as t, i}
        <div class="tile" style="--c:{t.c}; --d:{i * 60}ms">
          <small>{t.l}</small>
          {#if loading && !updated}<span class="skel sk-num"></span>{:else}<b in:fly={{ y: 8, duration: motion(300) }}>{fmt(t.v)}</b>{/if}
          {#if t.d !== undefined && t.d !== null}
            <em class:up={t.d >= 0}>{t.d >= 0 ? "+" : ""}{t.d}% vs. la pasada</em>
          {/if}
        </div>
      {/each}
    </section>

    <section class="chart">
      <h3>Últimos 14 días</h3>
      <div class="bars">
        {#each days as d, i (d.key)}
          <div class="bar-col" title="{d.key}: {d.n}">
            <span class="bn">{d.n || ""}</span>
            <i style="--h:{(d.n / maxDay) * 100}%; --d:{i * 25}ms" class:today={i === days.length - 1}></i>
            <small>{d.label}</small>
          </div>
        {/each}
      </div>
    </section>

    <div class="tabs">
      <button class:on={tab === "week"} onclick={() => setTab("week")}>Top semana</button>
      <button class:on={tab === "today"} onclick={() => setTab("today")}>Hoy</button>
      <button class:on={tab === "total"} onclick={() => setTab("total")}>De siempre</button>
    </div>
    <div class="kinds no-ptr">
      <button class:on={kind === "all"} onclick={() => (kind = "all")}>Todo</button>
      {#each Object.entries(KINDS) as [k, v]}
        <button class:on={kind === k} onclick={() => (kind = k)}>{v.label}</button>
      {/each}
    </div>

    <div class="rank">
      {#each ranking as r, i (r.id)}
        <button class="rrow" in:fly={{ y: 10, duration: motion(240), delay: motion(Math.min(i, 10) * 30) }} onclick={() => r.item && openLayer({ layer: "ports", id: r.id })}>
          <span class="pos" class:gold={i === 0} class:silver={i === 1} class:bronze={i === 2}>{i + 1}</span>
          {#if r.item?.img}<img src={thumb(r.item.img, 160)} data-orig={r.item.img} alt="" loading="lazy" onerror={fallback} />{:else}<span class="ph"></span>{/if}
          <span class="rt">
            <b>{r.item?.title || r.id}</b>
            <span class="meter"><i style="width:{(r.n / maxN) * 100}%"></i></span>
          </span>
          <span class="n">{fmt(r.n)}</span>
        </button>
      {:else}
        {#if !loading}<p class="empty" in:fade>Todavía no hay descargas aquí.</p>{/if}
      {/each}
    </div>
  </div>
</div>

<style>
  .panel {
    position: fixed;
    inset: 0;
    z-index: 12;
    display: flex;
    flex-direction: column;
    background: var(--panel);
    padding-top: var(--top);
  }

  header {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 8px 16px;
  }

  .titles {
    flex: 1;
    min-width: 0;
  }

  h2 {
    margin: 0;
    font-size: 1.3rem;
    font-weight: 900;
  }

  .titles small {
    color: var(--muted);
    font-size: 0.76rem;
  }

  .round {
    width: 42px;
    height: 42px;
    flex: none;
    border-radius: 14px;
    display: grid;
    place-items: center;
    background: var(--card);
    border: 1px solid var(--line);
  }

  .scroll {
    flex: 1;
    overflow-y: auto;
    padding: 4px 16px calc(var(--bottom) + 30px);
  }

  .err {
    display: flex;
    gap: 8px;
    padding: 10px 12px;
    border-radius: 14px;
    color: var(--warn);
    background: rgba(255, 196, 0, 0.08);
  }

  .tiles {
    display: grid;
    grid-template-columns: repeat(3, 1fr);
    gap: 8px;
  }

  .tile {
    position: relative;
    overflow: hidden;
    display: grid;
    gap: 2px;
    padding: 12px 11px;
    border-radius: 18px;
    background: linear-gradient(150deg, color-mix(in srgb, var(--c) 22%, transparent), rgba(255, 255, 255, 0.03));
    border: 1px solid color-mix(in srgb, var(--c) 35%, transparent);
    animation: rise 0.45s var(--spring, ease) both;
    animation-delay: var(--d);
  }

  .tile small {
    font-size: 0.7rem;
    color: var(--muted);
  }

  .tile b {
    font-size: 1.35rem;
    font-weight: 900;
    letter-spacing: -0.02em;
  }

  .tile em {
    font-style: normal;
    font-size: 0.64rem;
    font-weight: 800;
    color: var(--danger);
  }

  .tile em.up {
    color: var(--ok, #4ade80);
  }

  .sk-num {
    height: 26px;
    border-radius: 8px;
  }

  .chart {
    margin-top: 14px;
    padding: 12px 12px 8px;
    border-radius: 18px;
    background: rgba(255, 255, 255, 0.035);
    border: 1px solid var(--line);
  }

  h3 {
    margin: 0 0 8px;
    font-size: 0.86rem;
  }

  .bars {
    display: grid;
    grid-template-columns: repeat(14, 1fr);
    gap: 4px;
    height: 130px;
    align-items: end;
  }

  .bar-col {
    height: 100%;
    display: flex;
    flex-direction: column;
    justify-content: flex-end;
    align-items: center;
    gap: 3px;
    min-width: 0;
  }

  .bar-col i {
    width: 100%;
    max-width: 22px;
    height: var(--h);
    min-height: 3px;
    border-radius: 6px 6px 3px 3px;
    background: linear-gradient(180deg, var(--accent), color-mix(in srgb, var(--accent) 40%, transparent));
    transform-origin: bottom;
    animation: grow 0.6s var(--spring, ease) both;
    animation-delay: var(--d);
  }

  .bar-col i.today {
    background: linear-gradient(180deg, var(--accent-3), color-mix(in srgb, var(--accent-3) 40%, transparent));
  }

  @keyframes grow {
    from {
      transform: scaleY(0);
    }
  }

  .bn {
    font-size: 0.56rem;
    color: var(--muted);
  }

  .bar-col small {
    font-size: 0.56rem;
    color: var(--muted);
  }

  .tabs {
    display: flex;
    gap: 4px;
    margin-top: 14px;
    padding: 3px;
    border-radius: 14px;
    background: rgba(255, 255, 255, 0.06);
  }

  .tabs button {
    flex: 1;
    padding: 9px 4px;
    border-radius: 11px;
    font-weight: 800;
    font-size: 0.82rem;
    color: var(--muted);
    transition:
      background 0.25s,
      color 0.25s;
  }

  .tabs button.on {
    color: #0b0912;
    background: var(--accent-3);
  }

  .kinds {
    display: flex;
    gap: 6px;
    margin: 10px 0 6px;
    overflow-x: auto;
    scrollbar-width: none;
  }

  .kinds button {
    flex: none;
    padding: 6px 11px;
    border-radius: 999px;
    font-size: 0.74rem;
    font-weight: 700;
    color: var(--muted);
    background: rgba(255, 255, 255, 0.05);
    border: 1px solid var(--line);
  }

  .kinds button.on {
    color: #fff;
    background: var(--accent);
    border-color: transparent;
  }

  .rank {
    display: grid;
    gap: 7px;
  }

  .rrow {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 7px 12px 7px 8px;
    border-radius: 15px;
    text-align: left;
    background: rgba(255, 255, 255, 0.04);
    border: 1px solid var(--line);
  }

  .pos {
    flex: none;
    width: 26px;
    text-align: center;
    font-weight: 900;
    color: var(--muted);
  }

  .pos.gold {
    color: #facc15;
  }

  .pos.silver {
    color: #d4d4d8;
  }

  .pos.bronze {
    color: #f59e0b;
  }

  .rrow img,
  .rrow .ph {
    flex: none;
    width: 56px;
    height: 36px;
    object-fit: cover;
    border-radius: 9px;
    background: rgba(255, 255, 255, 0.06);
  }

  .rt {
    flex: 1;
    min-width: 0;
    display: grid;
    gap: 5px;
  }

  .rt b {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    font-size: 0.86rem;
  }

  .meter {
    height: 5px;
    border-radius: 9px;
    overflow: hidden;
    background: rgba(255, 255, 255, 0.07);
  }

  .meter i {
    display: block;
    height: 100%;
    border-radius: inherit;
    background: linear-gradient(90deg, var(--accent), var(--accent-3));
    transition: width 0.5s var(--spring, ease);
  }

  .n {
    flex: none;
    font-weight: 900;
    font-size: 0.9rem;
  }

  .empty {
    text-align: center;
    color: var(--muted);
    margin: 24px 0;
  }

  @keyframes rise {
    from {
      opacity: 0;
      transform: translateY(10px);
    }
  }
</style>
