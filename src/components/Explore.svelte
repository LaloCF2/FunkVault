<script>
  import { onMount, untrack } from "svelte";
  import { fade } from "svelte/transition";
  import { feed, search, category } from "../lib/gamebanana.js";
  import { errorText, formatCount, log, engineStyle } from "../lib/api.js";
  import { downloadLink } from "../lib/downloads.svelte.js";
  import { openLayer } from "../lib/nav.js";
  import { app } from "../lib/store.svelte.js";
  import { cachedCatalog, loadCatalog, KINDS, GAMA } from "../lib/lalocf.js";
  import Icon from "./Icon.svelte";

  let { visible = true, jump = null } = $props();

  // ---------- Fuente: LaloCF Ports o GameBanana ----------
  let hub = $state(app.settings.showPorts ? "ports" : "gb");
  let hubs = $derived(
    [
      app.settings.showPorts && { id: "ports", label: "LaloCF Ports", icon: "globe" },
      app.settings.showGameBanana && { id: "gb", label: "GameBanana", icon: "grid" },
    ].filter(Boolean)
  );
  $effect(() => {
    // Si apagan una fuente en Ajustes, cambiamos a la otra.
    if (hubs.length && !hubs.some((h) => h.id === hub)) untrack(() => setHub(hubs[0].id));
  });
  $effect(() => {
    if (jump?.source) untrack(() => setHub(jump.source === "ports" ? "ports" : "gb"));
  });

  function setHub(h) {
    hub = h;
    if (h === "ports" && !catalog) loadPorts();
    if (h === "gb" && !items.length) loadPage(true);
  }

  // ---------- LaloCF Ports ----------
  let catalog = $state(cachedCatalog());
  let portsLoading = $state(false);
  let portsError = $state("");
  let pKind = $state("mod");
  let pQuery = $state("");
  let pEngine = $state("all");
  let pSort = $state("recent");

  async function loadPorts() {
    if (portsLoading) return;
    portsLoading = true;
    portsError = "";
    try {
      catalog = await loadCatalog();
    } catch (e) {
      portsError = errorText(e);
      log("error", "LaloCF Ports: " + portsError);
    }
    portsLoading = false;
  }

  let pEngines = $derived(
    [...new Set((catalog?.items || []).filter((i) => i.kind === "mod" && i.engine).map((i) => i.engine))].sort()
  );
  let pItems = $derived.by(() => {
    const q = pQuery.trim().toLowerCase();
    let list = (catalog?.items || []).filter((i) => i.kind === pKind);
    if (pKind === "mod" && pEngine !== "all") list = list.filter((i) => i.engine === pEngine);
    if (q) list = list.filter((i) => (i.title + " " + i.desc + " " + i.engine).toLowerCase().includes(q));
    const byPin = (a, b) => Number(b.pinned) - Number(a.pinned);
    if (pSort === "downloads") list = [...list].sort((a, b) => byPin(a, b) || b.downloadsCount - a.downloadsCount);
    else if (pSort === "az") list = [...list].sort((a, b) => a.title.localeCompare(b.title));
    else list = [...list].sort((a, b) => byPin(a, b) || a.index - b.index);
    return list;
  });
  let pCounts = $derived(
    Object.fromEntries(Object.keys(KINDS).map((k) => [k, (catalog?.items || []).filter((i) => i.kind === k).length]))
  );

  let link = $state("");
  let linkBusy = $state(false);
  let query = $state("");
  let activeQuery = $state("");
  let source = $state("folders"); // folders | all
  let sort = $state("Generic_Newest");
  let items = $state([]);
  let page = $state(1);
  let loading = $state(false);
  let error = $state("");
  let more = $state(true);

  const sources = [
    { id: "folders", label: "Mod Folders" },
    { id: "all", label: "Todo FNF" },
  ];
  const sorts = {
    folders: [
      { id: "Generic_Newest", label: "Nuevos" },
      { id: "Generic_MostLiked", label: "Más gustados" },
      { id: "Generic_LatestUpdated", label: "Actualizados" },
    ],
    all: [
      { id: "default", label: "Destacados" },
      { id: "new", label: "Nuevos" },
      { id: "updated", label: "Actualizados" },
    ],
  };

  async function loadPage(reset = false) {
    if (loading) return;
    loading = true;
    error = "";
    if (reset) {
      page = 1;
      items = [];
      more = true;
    }
    try {
      let res;
      if (activeQuery) res = await search(activeQuery, page);
      else if (source === "folders") res = await category(page, sort);
      else res = await feed(page, sort);
      const seen = new Set(items.map((i) => i.id));
      items = [...items, ...res.filter((r) => !seen.has(r.id))];
      more = res.length > 0;
      page += 1;
    } catch (e) {
      error = errorText(e);
      log("error", "GameBanana: " + error);
    }
    loading = false;
  }

  function setSource(s) {
    source = s;
    sort = sorts[s][0].id;
    activeQuery = "";
    query = "";
    loadPage(true);
  }

  function setSort(s) {
    sort = s;
    loadPage(true);
  }

  function doSearch() {
    activeQuery = query.trim();
    loadPage(true);
  }

  function clearSearch() {
    query = "";
    activeQuery = "";
    loadPage(true);
  }

  async function goLink() {
    if (!link.trim() || linkBusy) return;
    linkBusy = true;
    const ok = await downloadLink(link.trim());
    linkBusy = false;
    if (ok) link = "";
  }

  async function paste() {
    try {
      const t = await navigator.clipboard.readText();
      if (t) link = t;
    } catch {
      /* el portapapeles puede no estar disponible */
    }
  }

  onMount(() => {
    // El catálogo guardado se muestra al instante y se actualiza por detrás.
    if (hub === "ports") loadPorts();
    else if (!items.length) loadPage(true);
  });
</script>

<main>
  <header class="rise">
    <h1>Explorar</h1>
    <p>Descarga dentro de la app, o pega un enlace de MediaFire, Drive, GitHub o directo.</p>
  </header>

  <section class="linkbox rise" style="--d:60ms">
    <div class="link-row">
      <Icon name="link" size={20} />
      <input bind:value={link} placeholder="Pega un enlace…" onkeydown={(e) => e.key === "Enter" && goLink()} />
      {#if !link}
        <button class="paste" onclick={paste}>Pegar</button>
      {:else}
        <button class="go btn-main" onclick={goLink} disabled={linkBusy}>{linkBusy ? "…" : "Descargar"}</button>
      {/if}
    </div>
  </section>

  {#if hubs.length > 1}
    <div class="hubs rise" style="--d:90ms" style:--i={hubs.findIndex((h) => h.id === hub)}>
      <span class="hub-ind"></span>
      {#each hubs as h}
        <button class:on={hub === h.id} onclick={() => setHub(h.id)}><Icon name={h.icon} size={17} /> {h.label}</button>
      {/each}
    </div>
  {/if}

  {#if !hubs.length}
    <p class="results">Activa LaloCF Ports o GameBanana en Ajustes para explorar mods.</p>
  {:else if hub === "ports"}
    <div class="search rise" style="--d:110ms">
      <Icon name="search" size={18} />
      <input bind:value={pQuery} placeholder="Buscar en LaloCF Ports…" />
      {#if pQuery}<button class="x" onclick={() => (pQuery = "")} aria-label="Quitar búsqueda"><Icon name="close" size={16} /></button>{/if}
    </div>

    <div class="sources rise" style="--d:140ms">
      {#each Object.entries(KINDS) as [k, info]}
        <button class:on={pKind === k} onclick={() => (pKind = k)}>{info.label}{#if pCounts[k]}<small>{pCounts[k]}</small>{/if}</button>
      {/each}
    </div>

    <div class="sorts">
      <button class:on={pSort === "recent"} onclick={() => (pSort = "recent")}>Recientes</button>
      <button class:on={pSort === "downloads"} onclick={() => (pSort = "downloads")}>Más descargados</button>
      <button class:on={pSort === "az"} onclick={() => (pSort = "az")}>A–Z</button>
      {#if pKind === "mod" && pEngines.length > 1}
        <span class="sep"></span>
        <button class:on={pEngine === "all"} onclick={() => (pEngine = "all")}>Todos los motores</button>
        {#each pEngines as e}
          <button class:on={pEngine === e} onclick={() => (pEngine = e)}>{e}</button>
        {/each}
      {/if}
    </div>

    {#if catalog?.partial}
      <p class="note"><Icon name="info" size={15} /> Solo se ve una parte del catálogo (no respondió el servidor de la página).</p>
    {/if}

    <div class="grid">
      {#each pItems as m, i (m.id)}
        {@const st = engineStyle[m.engineKind] || engineStyle.other}
        <button class="item" class:feat={i === 0 && pKind === "mod" && !pQuery} class:logo={m.kind === "apk"} style="--d:{(i % 10) * 45}ms" onclick={() => openLayer({ layer: "ports", id: m.id })}>
          <div class="thumb">
            {#if m.img}<img src={m.img} alt="" loading="lazy" />{/if}
            <span class="likes">
              {#if m.pinned}<Icon name="star" size={11} />{/if}
              {#if m.isNew}Nuevo{:else if m.downloadsCount}<Icon name="download" size={11} /> {formatCount(m.downloadsCount)}{:else if m.version}{m.version.slice(0, 18)}{/if}
            </span>
          </div>
          <div class="meta">
            <b>{m.title}</b>
            <small>
              {#if m.kind === "mod"}<i class="eng" style="--c:{st.color}">{m.engine || "Mod"}</i>{m.gama ? ` · ${GAMA[m.gama] || m.gama}` : ""}
              {:else}{m.version || KINDS[m.kind].label}{/if}
            </small>
          </div>
        </button>
      {/each}
      {#if portsLoading && !pItems.length}
        {#each [0, 1, 2, 3] as i}
          <div class="item skel ph" in:fade></div>
        {/each}
      {/if}
    </div>

    {#if portsError && !pItems.length}
      <div class="error">
        {portsError}
        <button onclick={loadPorts}>Reintentar</button>
      </div>
    {:else if !portsLoading && catalog && !pItems.length}
      <p class="results">No hay resultados.</p>
    {/if}
    {#if portsLoading && pItems.length}
      <p class="results updating"><span class="mini"></span> Actualizando catálogo…</p>
    {/if}
  {:else}
  <div class="search rise" style="--d:110ms">
    <Icon name="search" size={18} />
    <input bind:value={query} placeholder="Buscar en GameBanana…" onkeydown={(e) => e.key === "Enter" && doSearch()} />
    {#if activeQuery}
      <button class="x" onclick={clearSearch} aria-label="Quitar búsqueda"><Icon name="close" size={16} /></button>
    {/if}
  </div>
  {#if !activeQuery}
    <div class="sources rise" style="--d:150ms">
      {#each sources as s}
        <button class:on={source === s.id} onclick={() => setSource(s.id)}>{s.label}</button>
      {/each}
    </div>
    <div class="sorts">
      {#each sorts[source] as s}
        <button class:on={sort === s.id} onclick={() => setSort(s.id)}>{s.label}</button>
      {/each}
    </div>
  {:else}
    <p class="results">Resultados para «{activeQuery}»</p>
  {/if}

  <div class="grid">
    {#each items as m, i (m.id)}
      <button class="item" class:feat={i === 0 && !activeQuery} style="--d:{(i % 10) * 45}ms" onclick={() => openLayer({ layer: "gbmod", id: m.id })}>
        <div class="thumb">
          {#if m.image}<img src={i === 0 && !activeQuery ? m.big || m.image : m.image} alt="" loading="lazy" />{/if}
          <span class="likes"><Icon name="heart" size={11} /> {formatCount(m.likes)}</span>
        </div>
        <div class="meta">
          <b>{m.name}</b>
          <small>{m.author}</small>
        </div>
      </button>
    {/each}
    {#if loading}
      {#each [0, 1, 2, 3] as i}
        <div class="item skel ph" in:fade></div>
      {/each}
    {/if}
  </div>

  {#if error}
    <div class="error">
      {error}
      <button onclick={() => loadPage(!items.length)}>Reintentar</button>
    </div>
  {:else if !loading && items.length === 0}
    <p class="results">No hay resultados.</p>
  {:else if !loading && more}
    <button class="more" onclick={() => loadPage()}>Cargar más</button>
  {/if}
  {/if}
</main>

<style>
  main {
    padding: var(--top) 16px calc(var(--bottom) + 100px);
    max-width: 720px;
    margin: 0 auto;
  }

  header {
    padding: 14px 4px 14px;
  }

  h1 {
    margin: 0;
    font-size: 2.2rem;
    font-weight: 900;
    letter-spacing: -0.8px;
    background: linear-gradient(90deg, #fff, var(--accent-3));
    -webkit-background-clip: text;
    background-clip: text;
    color: transparent;
  }

  header p {
    margin: 4px 0 0;
    color: var(--muted);
    font-size: 0.86rem;
  }

  .linkbox {
    padding: 6px;
    border-radius: 20px;
    background:
      linear-gradient(#100d19, #100d19) padding-box,
      linear-gradient(120deg, var(--accent-3), var(--accent), var(--accent-2)) border-box;
    border: 1.5px solid transparent;
    box-shadow: 0 0 30px rgba(46, 230, 255, 0.12);
  }

  .link-row {
    display: flex;
    align-items: center;
    gap: 8px;
    padding-left: 10px;
    color: var(--accent-3);
  }

  input {
    flex: 1;
    min-width: 0;
    padding: 12px 4px;
    border: none;
    background: none;
    color: var(--text);
    outline: none;
  }

  .paste {
    padding: 10px 16px;
    border-radius: 14px;
    background: var(--card-strong);
    font-weight: 700;
    color: var(--text);
  }

  .go {
    padding: 10px 16px;
    border-radius: 14px;
  }

  .search {
    display: flex;
    align-items: center;
    gap: 8px;
    margin-top: 12px;
    padding: 0 6px 0 14px;
    border-radius: 16px;
    background: rgba(255, 255, 255, 0.05);
    border: 1px solid var(--line);
    color: var(--muted);
  }

  .x {
    width: 34px;
    height: 34px;
    border-radius: 10px;
    color: var(--muted);
  }

  .sources {
    display: flex;
    gap: 6px;
    margin-top: 14px;
    padding: 4px;
    border-radius: 16px;
    background: rgba(255, 255, 255, 0.04);
    border: 1px solid var(--line);
  }

  .sources button {
    flex: 1;
    padding: 10px;
    border-radius: 12px;
    font-weight: 800;
    color: var(--muted);
  }

  .sources button.on {
    color: #0b0912;
    background: linear-gradient(120deg, var(--accent-3), var(--accent));
    box-shadow: 0 0 20px rgba(46, 230, 255, 0.25);
  }

  .sorts {
    display: flex;
    gap: 8px;
    margin: 12px 0;
    overflow-x: auto;
    scrollbar-width: none;
  }

  .sorts button {
    padding: 7px 14px;
    border-radius: 99px;
    background: transparent;
    border: 1px solid var(--line);
    color: var(--muted);
    font-size: 0.82rem;
    font-weight: 700;
    white-space: nowrap;
  }

  .sorts button.on {
    color: var(--text);
    border-color: var(--accent);
    background: rgba(179, 136, 255, 0.15);
  }

  .results {
    color: var(--muted);
    font-size: 0.85rem;
    margin: 14px 4px;
  }

  .grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(150px, 1fr));
    gap: 12px;
  }

  .item {
    display: flex;
    flex-direction: column;
    border-radius: 18px;
    overflow: hidden;
    background: #110e1a;
    border: 1px solid var(--line);
    text-align: left;
    animation: rise 0.55s var(--ease) backwards;
    animation-delay: var(--d);
    box-shadow: 0 10px 26px rgba(0, 0, 0, 0.3);
  }

  .item.feat {
    grid-column: 1 / -1;
  }

  .thumb {
    position: relative;
    aspect-ratio: 16 / 10;
    background: rgba(255, 255, 255, 0.05);
  }

  .feat .thumb {
    aspect-ratio: 16 / 8;
  }

  .thumb img {
    width: 100%;
    height: 100%;
    object-fit: cover;
    display: block;
  }

  .thumb::after {
    content: "";
    position: absolute;
    inset: 50% 0 0 0;
    background: linear-gradient(transparent, rgba(17, 14, 26, 0.95));
  }

  .likes {
    position: absolute;
    top: 8px;
    right: 8px;
    z-index: 1;
    font-size: 0.7rem;
    font-weight: 800;
    padding: 3px 8px;
    border-radius: 99px;
    background: rgba(0, 0, 0, 0.55);
    color: #ffb3d9;
    backdrop-filter: blur(6px);
    -webkit-backdrop-filter: blur(6px);
  }

  .meta {
    padding: 8px 11px 12px;
    margin-top: -18px;
    position: relative;
    display: flex;
    flex-direction: column;
    gap: 2px;
    min-width: 0;
  }

  .meta b {
    font-size: 0.88rem;
    font-weight: 800;
    display: -webkit-box;
    -webkit-line-clamp: 2;
    line-clamp: 2;
    -webkit-box-orient: vertical;
    overflow: hidden;
  }

  .feat .meta b {
    font-size: 1.1rem;
  }

  .meta small {
    color: var(--muted);
    font-size: 0.72rem;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .ph {
    height: 190px;
    border: none;
  }

  .more {
    width: 100%;
    margin-top: 14px;
    padding: 14px;
    border-radius: 16px;
    background: rgba(255, 255, 255, 0.05);
    border: 1px solid var(--line);
    font-weight: 700;
  }

  .error {
    margin-top: 14px;
    padding: 14px;
    border-radius: 14px;
    background: rgba(255, 107, 122, 0.1);
    border: 1px solid rgba(255, 107, 122, 0.3);
    color: #fecaca;
    font-size: 0.88rem;
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 10px;
  }

  .error button {
    padding: 8px 12px;
    border-radius: 10px;
    background: rgba(255, 255, 255, 0.1);
    flex: none;
  }

  .hubs {
    position: relative;
    display: grid;
    grid-template-columns: 1fr 1fr;
    margin-top: 14px;
    padding: 4px;
    border-radius: 18px;
    background: rgba(255, 255, 255, 0.045);
    border: 1px solid var(--line);
  }

  .hub-ind {
    position: absolute;
    top: 4px;
    bottom: 4px;
    left: 4px;
    width: calc(50% - 4px);
    border-radius: 14px;
    background: linear-gradient(120deg, var(--accent), var(--accent-2));
    box-shadow: 0 6px 22px rgba(255, 95, 176, 0.3);
    transform: translateX(calc(var(--i) * 100%));
    transition: transform 0.45s var(--spring);
  }

  .hubs button {
    position: relative;
    z-index: 1;
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 7px;
    padding: 11px;
    font-weight: 800;
    color: var(--muted);
    transition: color 0.3s;
  }

  .hubs button.on {
    color: #fff;
  }

  .sources small {
    margin-left: 6px;
    padding: 1px 7px;
    border-radius: 99px;
    font-size: 0.7rem;
    background: rgba(0, 0, 0, 0.25);
  }

  .sep {
    width: 1px;
    flex: none;
    background: var(--line);
  }

  .note {
    display: flex;
    align-items: center;
    gap: 6px;
    color: var(--muted);
    font-size: 0.78rem;
    margin: 0 4px 10px;
  }

  .item.logo .thumb img {
    object-fit: contain;
    padding: 14px;
  }

  .likes {
    display: inline-flex;
    align-items: center;
    gap: 3px;
  }

  .eng {
    font-style: normal;
    font-weight: 800;
    color: var(--c);
  }

  .x {
    display: grid;
    place-items: center;
  }

  .updating {
    display: flex;
    align-items: center;
    gap: 8px;
  }

  .mini {
    width: 14px;
    height: 14px;
    border-radius: 50%;
    border: 2px solid rgba(255, 255, 255, 0.2);
    border-top-color: var(--accent);
    animation: spin 0.8s linear infinite;
  }

  .link-row :global(.ico) {
    color: var(--accent-3);
  }
</style>
