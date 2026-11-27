<script>
  import { onMount } from "svelte";
  import { replaceState } from "$app/navigation";
  import Panel from "./Panel.svelte";
  import Icon from "./Icon.svelte";
  import { api, errorText, formatBytes } from "../lib/api.js";
  import { app, engineInfo, toast } from "../lib/store.svelte.js";

  let { onClose } = $props();

  let rows = $state([]); // { engine, folder, id, title, size, files, enabled }
  let loading = $state(true);
  let progress = $state("");
  let view = $state("size"); // size | dupes

  async function load() {
    loading = true;
    const out = [];
    try {
      for (const engine of app.engines) {
        for (const f of engine.folders) {
          if (!f.exists) continue;
          progress = `${engineInfo(engine).fullName} · ${f.name}/`;
          const list = await api.modsUsage(engine.path, f.name);
          for (const m of list || []) out.push({ ...m, engine, folder: f.name });
        }
      }
    } catch (e) {
      toast(errorText(e), "error");
    }
    rows = out;
    loading = false;
  }

  onMount(load);

  let total = $derived(rows.reduce((n, r) => n + r.size, 0));
  let byEngine = $derived(
    app.engines
      .map((e) => ({ engine: e, size: rows.filter((r) => r.engine.path === e.path).reduce((n, r) => n + r.size, 0), count: rows.filter((r) => r.engine.path === e.path).length }))
      .filter((x) => x.count)
      .sort((a, b) => b.size - a.size)
  );
  let heaviest = $derived([...rows].sort((a, b) => b.size - a.size).slice(0, 20));

  const norm = (s) => String(s || "").toLowerCase().replace(/\(.*?\)|\[.*?\]/g, "").replace(/[^a-z0-9]/g, "");

  // Duplicados: mismo nombre (sin mayúsculas, espacios ni símbolos) o mismo peso y número de archivos.
  let dupes = $derived.by(() => {
    const groups = new Map();
    const add = (key, r) => {
      if (!groups.has(key)) groups.set(key, []);
      groups.get(key).push(r);
    };
    for (const r of rows) {
      if (norm(r.id)) add("n:" + norm(r.id), r);
      if (r.size > 1024 * 1024) add(`s:${r.size}:${r.files}`, r);
    }
    const seen = new Set();
    const list = [];
    for (const [key, items] of groups) {
      if (items.length < 2) continue;
      const sig = items.map((r) => `${r.engine.path}/${r.folder}/${r.id}`).sort().join("|");
      if (seen.has(sig)) continue;
      seen.add(sig);
      const max = Math.max(...items.map((r) => r.size));
      list.push({ key, same: key.startsWith("s:"), items, free: items.reduce((n, r) => n + r.size, 0) - max });
    }
    return list.sort((a, b) => b.free - a.free);
  });
  let canFree = $derived(dupes.reduce((n, d) => n + d.free, 0));

  function openEngine(r) {
    replaceState("", { layer: "engine", path: r.engine.path });
  }
</script>

<Panel {onClose} title="Espacio" subtitle={loading ? "Calculando…" : `${formatBytes(total)} en ${rows.length} mods`}>
  <div class="tabs">
    <button class:on={view === "size"} onclick={() => (view = "size")}><Icon name="pie" size={17} /> Peso</button>
    <button class:on={view === "dupes"} onclick={() => (view = "dupes")}>
      <Icon name="dupe" size={17} /> Duplicados {#if !loading && dupes.length}<i>{dupes.length}</i>{/if}
    </button>
  </div>

  {#if loading}
    <div class="loading"><span class="spin-c"></span> Midiendo mods… <small>{progress}</small></div>
  {:else if !rows.length}
    <p class="muted">No hay mods instalados todavía.</p>
  {:else if view === "size"}
    <h3>Por motor</h3>
    <div class="engines">
      {#each byEngine as x, i}
        {@const info = engineInfo(x.engine)}
        <div class="eng rise" style="--d:{i * 50}ms; --c:{info.style.color}">
          <div class="eng-top">
            <b>{info.fullName}</b>
            <span>{formatBytes(x.size)}</span>
          </div>
          <div class="bar"><span style="width:{total ? Math.max(2, (x.size / total) * 100) : 0}%"></span></div>
          <small>{x.count} mods</small>
        </div>
      {/each}
    </div>

    <h3>Los que más pesan</h3>
    <div class="mods">
      {#each heaviest as r, i}
        {@const info = engineInfo(r.engine)}
        <button class="mod rise" style="--d:{Math.min(i, 10) * 35}ms; --c:{info.style.color}" onclick={() => openEngine(r)}>
          <span class="rank">{i + 1}</span>
          <span class="m-info">
            <b>{r.title}</b>
            <small><i>{info.fullName}</i> · {r.files} archivos{r.enabled ? "" : " · apagado"}</small>
          </span>
          <span class="m-size">{formatBytes(r.size)}</span>
        </button>
      {/each}
    </div>
  {:else}
    {#if !dupes.length}
      <div class="ok-box"><Icon name="check" size={22} /> No encontré mods repetidos.</div>
    {:else}
      <div class="free">
        <Icon name="drive" size={20} />
        <span>Podrías liberar hasta <b>{formatBytes(canFree)}</b> quitando las copias.</span>
      </div>
      {#each dupes as d, i}
        <div class="group rise" style="--d:{Math.min(i, 8) * 40}ms">
          <p class="why">{d.same ? "Mismo peso y archivos" : "Mismo nombre"} · {formatBytes(d.free)} repetidos</p>
          {#each d.items as r}
            {@const info = engineInfo(r.engine)}
            <button class="loc" style="--c:{info.style.color}" onclick={() => openEngine(r)}>
              <span class="dot"></span>
              <span class="m-info">
                <b>{r.id}</b>
                <small>{info.fullName} · {r.folder}/ · {formatBytes(r.size)}</small>
              </span>
              <Icon name="chevron" size={16} />
            </button>
          {/each}
        </div>
      {/each}
      <p class="muted small">Abre el motor y borra o mueve la copia que no uses. Revisa antes: dos mods con el mismo nombre pueden ser versiones distintas.</p>
    {/if}
  {/if}
</Panel>

<style>
  .tabs {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 6px;
    padding: 4px;
    border-radius: 16px;
    background: rgba(255, 255, 255, 0.04);
    border: 1px solid var(--line);
  }

  .tabs button {
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 7px;
    padding: 10px;
    border-radius: 12px;
    font-weight: 800;
    color: var(--muted);
  }

  .tabs button.on {
    color: #0b0912;
    background: linear-gradient(120deg, var(--accent-3), var(--accent));
  }

  .tabs i {
    font-style: normal;
    font-size: 0.7rem;
    padding: 1px 7px;
    border-radius: 99px;
    background: var(--danger);
    color: #fff;
  }

  .loading {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 10px;
    padding: 50px 0;
    color: var(--muted);
  }

  .loading small {
    font-size: 0.75rem;
  }

  .spin-c {
    width: 30px;
    height: 30px;
    border-radius: 50%;
    border: 3px solid rgba(255, 255, 255, 0.12);
    border-top-color: var(--accent);
    animation: spin 0.9s linear infinite;
  }

  h3 {
    margin: 20px 4px 10px;
    font-size: 0.75rem;
    text-transform: uppercase;
    letter-spacing: 1px;
    color: var(--muted);
  }

  .engines {
    display: flex;
    flex-direction: column;
    gap: 10px;
  }

  .eng {
    padding: 12px 14px;
    border-radius: 16px;
    background: var(--card);
    border: 1px solid var(--line);
  }

  .eng-top {
    display: flex;
    justify-content: space-between;
    gap: 10px;
    font-size: 0.9rem;
  }

  .eng-top span {
    font-weight: 800;
    color: var(--c);
  }

  .bar {
    height: 8px;
    margin: 8px 0 6px;
    border-radius: 99px;
    background: rgba(255, 255, 255, 0.07);
    overflow: hidden;
  }

  .bar span {
    display: block;
    height: 100%;
    border-radius: 99px;
    background: linear-gradient(90deg, var(--c), var(--accent-2));
    animation: grow 0.9s var(--ease) backwards;
  }

  @keyframes grow {
    from {
      width: 0;
    }
  }

  .eng small {
    color: var(--muted);
    font-size: 0.74rem;
  }

  .mods {
    display: flex;
    flex-direction: column;
    gap: 8px;
  }

  .mod,
  .loc {
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 11px 12px;
    border-radius: 14px;
    text-align: left;
    background: var(--card);
    border: 1px solid var(--line);
    width: 100%;
  }

  .rank {
    width: 26px;
    height: 26px;
    flex: none;
    border-radius: 9px;
    display: grid;
    place-items: center;
    font-size: 0.75rem;
    font-weight: 900;
    background: rgba(255, 255, 255, 0.07);
  }

  .m-info {
    flex: 1;
    min-width: 0;
  }

  .m-info b {
    display: block;
    font-size: 0.88rem;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .m-info small {
    color: var(--muted);
    font-size: 0.74rem;
  }

  .m-info i {
    font-style: normal;
    color: var(--c);
    font-weight: 700;
  }

  .m-size {
    font-weight: 800;
    font-size: 0.85rem;
    flex: none;
  }

  .free,
  .ok-box {
    display: flex;
    align-items: center;
    gap: 10px;
    margin-top: 14px;
    padding: 12px 14px;
    border-radius: 16px;
    font-size: 0.88rem;
  }

  .free {
    background: rgba(46, 230, 255, 0.08);
    border: 1px solid rgba(46, 230, 255, 0.25);
    color: var(--accent-3);
  }

  .free span {
    color: var(--text);
  }

  .ok-box {
    color: var(--ok);
    background: rgba(74, 222, 128, 0.08);
    border: 1px solid rgba(74, 222, 128, 0.25);
  }

  .group {
    margin-top: 12px;
    display: flex;
    flex-direction: column;
    gap: 6px;
  }

  .why {
    margin: 0 4px 2px;
    font-size: 0.76rem;
    font-weight: 700;
    color: var(--warn);
  }

  .dot {
    width: 10px;
    height: 10px;
    flex: none;
    border-radius: 50%;
    background: var(--c);
  }

  .muted {
    color: var(--muted);
  }

  .small {
    font-size: 0.78rem;
    line-height: 1.45;
    margin-top: 14px;
  }
</style>
