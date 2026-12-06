<script>
  import { onMount, untrack } from "svelte";
  import { fade } from "svelte/transition";
  import { feed, search, category, BASES, modFolderSubcats, looksLike, MOD_FOLDERS_CAT } from "../lib/gamebanana.js";
  import { errorText, formatCount, log, engineStyle } from "../lib/api.js";
  import { downloadLink } from "../lib/downloads.svelte.js";
  import { openLayer } from "../lib/nav.js";
  import { app } from "../lib/store.svelte.js";
  import { cachedCatalog, loadCatalog, KINDS, GAMA } from "../lib/lalocf.js";
  import Icon from "./Icon.svelte";
  import Empty from "./Empty.svelte";
  import Loader from "./Loader.svelte";
  import { favs, isFav, toggleFav } from "../lib/favorites.svelte.js";
  import { jobFor } from "../lib/downloads.svelte.js";
  import { pullRefresh } from "../lib/gestures.js";
  import { haptic } from "../lib/haptics.js";
  import { thumb, fallback } from "../lib/img.js";
  import { listMods as swaggyList, whereToGet, SWAGGY } from "../lib/swaggy.js";
  import { linkAction } from "../lib/lalocf.js";
  import { api } from "../lib/api.js";
  import { setSetting, toast } from "../lib/store.svelte.js";
  import SourceLogo from "./SourceLogo.svelte";
  import Sheet from "./Sheet.svelte";

  let { visible = true, jump = null } = $props();

  // ---------- Fuente: LaloCF Ports o GameBanana ----------
  let hub = $state(app.settings.showPorts ? "ports" : "gb");
  let hubs = $derived(
    [
      app.settings.showPorts && { id: "ports", label: "LaloCF" },
      app.settings.showGameBanana && { id: "gb", label: "GameBanana" },
      app.settings.showSwaggy !== false && { id: "swaggy", label: "Swaggy" },
      { id: "fav", label: "Favoritos" },
    ].filter(Boolean)
  );
  $effect(() => {
    // Si apagan una fuente en Ajustes, cambiamos a la otra.
    if (hubs.length && !hubs.some((h) => h.id === hub)) untrack(() => setHub(hubs[0].id));
  });
  $effect(() => {
    if (jump?.source) untrack(() => setHub(jump.source === "ports" ? "ports" : "gb"));
  });

  function setHub(h, warned = false) {
    // SwaggyMods es de otra persona: avisamos antes de entrar.
    if (h === "swaggy" && hub !== "swaggy" && !warned && !app.settings.swaggyNoWarn) {
      haptic();
      swWarn = true;
      return;
    }
    if (h !== hub) haptic();
    hub = h;
    if (h === "ports" && !catalog) loadPorts();
    if (h === "gb" && !items.length) loadPage(true);
    if (h === "swaggy" && !sw.items.length) loadSwaggy(true);
  }

  // ---------- SwaggyMods ----------
  let swWarn = $state(false);
  let swNoWarn = $state(false);
  let sw = $state({ items: [], page: 1, pages: 1, loading: false, error: "", query: "", active: "", mobile: false, order: "" });
  let swOpening = $state("");

  function enterSwaggy() {
    if (swNoWarn) setSetting("swaggyNoWarn", true);
    swWarn = false;
    setHub("swaggy", true);
  }

  async function loadSwaggy(reset = false) {
    if (sw.loading) return;
    sw.loading = true;
    sw.error = "";
    if (reset) {
      sw.page = 1;
      sw.items = [];
      sw.pages = 1;
    }
    try {
      const res = await swaggyList({ page: sw.page, q: sw.active, mobile: sw.mobile, order: sw.order });
      const seen = new Set(sw.items.map((i) => i.id));
      sw.items = [...sw.items, ...res.items.filter((r) => !seen.has(r.id))];
      sw.pages = Math.max(sw.pages, res.pages);
      if (!res.items.length) sw.pages = sw.page - 1;
      sw.page += 1;
    } catch (e) {
      sw.error = errorText(e);
      log("error", "SwaggyMods: " + sw.error);
    }
    sw.loading = false;
  }

  function swSet(patch) {
    haptic();
    Object.assign(sw, patch);
    loadSwaggy(true);
  }

  /** Abre un mod de SwaggyMods: si está en GameBanana se abre su ficha (con descarga). */
  async function openSwaggy(m) {
    if (swOpening) return;
    swOpening = m.slug || m.id;
    try {
      const where = await whereToGet(m.slug || m.id);
      if (where.gbId) openLayer({ layer: "gbmod", id: Number(where.gbId) });
      else if (where.link && linkAction(where.link) === "download") await downloadLink(where.link, m.title);
      else {
        toast("Este mod no se puede bajar desde la app. Se abre su página.");
        await api.openUrl(where.link || where.page || `${SWAGGY}/mods/${m.slug || m.id}`);
      }
    } catch (e) {
      toast(`No se pudo abrir: ${errorText(e)}`, "error");
    }
    swOpening = "";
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
  // Subopción de base en Mod Folders: all | psych | vslice | codename | other
  let base = $state("all");
  let subcats = $state(null);
  let filterLocal = $state(false); // GameBanana no dio subcategorías: se filtra por nombre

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
      else if (source === "folders") {
        let cat = MOD_FOLDERS_CAT;
        filterLocal = false;
        if (base !== "all") {
          if (!subcats) subcats = await modFolderSubcats().catch(() => ({}));
          if (subcats[base]) cat = subcats[base];
          else filterLocal = true;
        }
        res = await category(page, sort, cat);
        if (filterLocal) res = res.filter((r) => looksLike(base, r));
      }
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

  function setBase(b) {
    if (b === base) return;
    haptic();
    base = b;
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

  async function refresh() {
    if (hub === "ports") await loadPorts();
    else if (hub === "gb") await loadPage(true);
    else if (hub === "swaggy") await loadSwaggy(true);
  }

  function favCard(source, m) {
    if (source === "ports") return { source, id: m.id, title: m.title, img: m.img, sub: m.engine || KINDS[m.kind]?.label };
    if (source === "swaggy") return { source, id: m.id, slug: m.slug, title: m.title, img: m.image, sub: m.author };
    return { source, id: m.id, title: m.name, img: m.image, sub: m.author };
  }

  const SOURCE_NAME = { ports: "LaloCF Ports", gb: "GameBanana", swaggy: "SwaggyMods" };

  function heart(e, source, m) {
    e.stopPropagation();
    toggleFav(favCard(source, m));
  }

  function openFav(f) {
    if (f.source === "swaggy") return openSwaggy(f);
    openLayer(f.source === "ports" ? { layer: "ports", id: f.id } : { layer: "gbmod", id: f.id });
  }

  const keyOpen = (fn) => (e) => (e.key === "Enter" || e.key === " ") && fn();

  // Solo se animan las tarjetas nuevas (las de la página que acaba de llegar).
  let animFrom = $state(0);
  let lastLen = 0;
  $effect(() => {
    const n = items.length;
    untrack(() => {
      animFrom = n > lastLen ? lastLen : 0;
      lastLen = n;
    });
  });

  /** La imagen aparece suave cuando termina de cargar. */
  function imgLoaded(e) {
    e.currentTarget.classList.add("ok");
  }

  /** Carga más mods solo cuando llegas cerca del final (sin tocar "Cargar más"). */
  function nearEnd(node, fn) {
    let cb = fn;
    const io = new IntersectionObserver((entries) => entries[0]?.isIntersecting && cb?.(), { rootMargin: "900px 0px" });
    io.observe(node);
    return {
      update(f) {
        cb = f;
      },
      destroy() {
        io.disconnect();
      },
    };
  }

  onMount(() => {
    // El catálogo guardado se muestra al instante y se actualiza por detrás.
    if (hub === "ports") loadPorts();
    else if (hub === "gb" && !items.length) loadPage(true);
  });
</script>

<main use:pullRefresh={{ onRefresh: refresh }}>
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
    <div class="hubs rise" style="--d:90ms; --n:{hubs.length}" style:--i={hubs.findIndex((h) => h.id === hub)}>
      <span class="hub-ind"></span>
      {#each hubs as h}
        <button class:on={hub === h.id} onclick={() => setHub(h.id)}>
          <SourceLogo id={h.id} active={hub === h.id} />
          <span class="hub-name">{h.label}{#if h.id === "fav" && favs.list.length}<small class="fav-n">{favs.list.length}</small>{/if}</span>
        </button>
      {/each}
    </div>
  {/if}

  {#if hub === "fav"}
    {#if !favs.list.length}
      <Empty icon="heart" title="Aún no tienes favoritos" text="Toca el corazón en un mod de LaloCF Ports, GameBanana o SwaggyMods para guardarlo aquí y bajarlo después." />
    {:else}
      <div class="grid">
        {#each favs.list as f, i (f.key)}
          {@const jb = jobFor(f.title)}
          <div class="item" class:anim={i < 12} role="button" tabindex="0" style="--d:{(i % 10) * 45}ms" onclick={() => openFav(f)} onkeydown={keyOpen(() => openFav(f))}>
            <div class="thumb">
              {#if f.img}<img src={thumb(f.img)} data-orig={f.img} alt="" loading="lazy" decoding="async" onload={imgLoaded} onerror={fallback} />{/if}
              <span class="likes">{SOURCE_NAME[f.source] || "GameBanana"}</span>
              <button class="heart on" onclick={(e) => { e.stopPropagation(); toggleFav(f); }} aria-label="Quitar de favoritos"><Icon name="heartFill" size={17} /></button>
              {#if jb}<span class="cardbar"><i style="width:{jb.total ? (jb.done / jb.total) * 100 : 8}%"></i></span>{/if}
            </div>
            <div class="meta">
              <b>{f.title}</b>
              <small>{f.sub || ""}</small>
            </div>
          </div>
        {/each}
      </div>
    {/if}
  {:else if !hubs.length}
    <p class="results">Activa LaloCF Ports, GameBanana o SwaggyMods en Ajustes para explorar mods.</p>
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
        {@const jb = jobFor(m.title)}
        {@const fav = isFav("ports", m.id)}
        <div class="item" role="button" tabindex="0" class:feat={i === 0 && pKind === "mod" && !pQuery} class:logo={m.kind === "apk"} class:anim={i < 12} style="--d:{(i % 10) * 45}ms" onclick={() => openLayer({ layer: "ports", id: m.id })} onkeydown={keyOpen(() => openLayer({ layer: "ports", id: m.id }))}>
          <div class="thumb">
            {#if m.img}<img src={thumb(m.img, i === 0 && pKind === "mod" && !pQuery ? 900 : 480)} data-orig={m.img} alt="" loading={i < 6 ? "eager" : "lazy"} decoding="async" fetchpriority={i < 4 ? "high" : "auto"} onload={imgLoaded} onerror={fallback} />{/if}
            <span class="likes">
              {#if m.pinned}<Icon name="star" size={11} />{/if}
              {#if m.isNew}Nuevo{:else if m.downloadsCount}<Icon name="download" size={11} /> {formatCount(m.downloadsCount)}{:else if m.version}{m.version.slice(0, 18)}{/if}
            </span>
            <button class="heart" class:on={fav} onclick={(e) => heart(e, "ports", m)} aria-label={fav ? "Quitar de favoritos" : "Guardar en favoritos"}><Icon name={fav ? "heartFill" : "heart"} size={17} /></button>
            {#if jb}<span class="cardbar"><i style="width:{jb.total ? (jb.done / jb.total) * 100 : 8}%"></i></span>{/if}
          </div>
          <div class="meta">
            <b>{m.title}</b>
            <small>
              {#if m.kind === "mod"}<i class="eng" style="--c:{st.color}">{m.engine || "Mod"}</i>{m.gama ? ` · ${GAMA[m.gama] || m.gama}` : ""}
              {:else}{m.version || KINDS[m.kind].label}{/if}
            </small>
          </div>
        </div>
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
      <Empty compact icon="search" title="Sin resultados" text={pQuery ? `Nada con «${pQuery}».` : "No hay nada en esta sección."} />
    {/if}
    {#if portsLoading && pItems.length}
      <p class="results updating"><Loader size={5} /> Actualizando catálogo…</p>
    {/if}
  {:else if hub === "swaggy"}
    <div class="search rise" style="--d:110ms">
      <Icon name="search" size={18} />
      <input bind:value={sw.query} placeholder="Buscar en SwaggyMods…" onkeydown={(e) => e.key === "Enter" && swSet({ active: sw.query.trim() })} />
      {#if sw.active}
        <button class="x" onclick={() => swSet({ query: "", active: "" })} aria-label="Quitar búsqueda"><Icon name="close" size={16} /></button>
      {/if}
    </div>
    <div class="sorts">
      <button class:on={!sw.order} onclick={() => swSet({ order: "" })}>Nuevos</button>
      <button class:on={sw.order === "descargas"} onclick={() => swSet({ order: "descargas" })}>Más descargados</button>
      <span class="sep"></span>
      <button class="with-ic" class:on={sw.mobile} onclick={() => swSet({ mobile: !sw.mobile })}><Icon name="phone" size={14} /> Jugables en móvil</button>
    </div>
    {#if sw.active}<p class="results">Resultados para «{sw.active}»</p>{/if}

    <div class="grid">
      {#each sw.items as m, i (m.id)}
        {@const jb = jobFor(m.title)}
        {@const fav = isFav("swaggy", m.id)}
        <div class="item" role="button" tabindex="0" class:opening={swOpening === m.slug} class:anim={i < 12} style="--d:{(i % 10) * 40}ms" onclick={() => openSwaggy(m)} onkeydown={keyOpen(() => openSwaggy(m))}>
          <div class="thumb">
            {#if m.image}<img src={m.image} data-orig={m.imageFull} alt="" loading={i < 6 ? "eager" : "lazy"} decoding="async" fetchpriority={i < 4 ? "high" : "auto"} onload={imgLoaded} onerror={fallback} />{/if}
            <span class="likes">{#if m.rating}<Icon name="star" size={11} /> {m.rating.toFixed(1)}{:else if m.num}#{m.num}{:else}Swaggy{/if}</span>
            <button class="heart" class:on={fav} onclick={(e) => heart(e, "swaggy", m)} aria-label={fav ? "Quitar de favoritos" : "Guardar en favoritos"}><Icon name={fav ? "heartFill" : "heart"} size={17} /></button>
            {#if swOpening === m.slug}<span class="opening-veil" in:fade={{ duration: 150 }}><Loader size={6} /></span>{/if}
            {#if jb}<span class="cardbar"><i style="width:{jb.total ? (jb.done / jb.total) * 100 : 8}%"></i></span>{/if}
          </div>
          <div class="meta">
            <b>{m.title}</b>
            <small>{#if m.tags[0]}<i class="eng" style="--c:{m.tags[0].match(/slice/i) ? '#12fa05' : m.tags[0].match(/psych/i) ? '#c084fc' : m.tags[0].match(/codename/i) ? '#ff9f43' : 'var(--accent-3)'}">{m.tags[0]}</i>{/if}{m.author ? (m.tags[0] ? " · " : "") + m.author : ""}</small>
          </div>
        </div>
      {/each}
      {#if sw.loading}
        {#each [0, 1, 2, 3] as i}
          <div class="item skel ph" in:fade></div>
        {/each}
      {/if}
    </div>

    {#if sw.error}
      <div class="error">
        {sw.error}
        <button onclick={() => loadSwaggy(!sw.items.length)}>Reintentar</button>
      </div>
    {:else if !sw.loading && !sw.items.length}
      <Empty compact icon="search" title="Sin resultados" text="Prueba con otra palabra." />
    {/if}
    {#if sw.page <= sw.pages && sw.items.length && !sw.error}<div class="sentinel" use:nearEnd={() => !sw.loading && visible && loadSwaggy()}></div>{/if}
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
    {#if source === "folders"}
      <div class="chips-row bases">
        {#each BASES as b}
          <button class="chip" class:on={base === b.id} style={b.id === "vslice" ? "--chip:#12fa05" : b.id === "psych" ? "--chip:#c084fc" : b.id === "codename" ? "--chip:#ff9f43" : ""} onclick={() => setBase(b.id)}>{b.label}</button>
        {/each}
      </div>
      {#if base === "vslice"}
        <p class="note"><Icon name="info" size={15} /> Mods para el FNF oficial (V-Slice). Se instalan en su carpeta de Android/obb.</p>
      {/if}
    {/if}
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
      {@const jb = jobFor(m.name)}
      {@const fav = isFav("gb", m.id)}
      <div class="item" role="button" tabindex="0" class:feat={i === 0 && !activeQuery} class:anim={i >= animFrom} style="--d:{((i - animFrom) % 10) * 40}ms" onclick={() => openLayer({ layer: "gbmod", id: m.id })} onkeydown={keyOpen(() => openLayer({ layer: "gbmod", id: m.id }))}>
        <div class="thumb">
          {#if m.image}<img src={i === 0 && !activeQuery ? m.big || m.image : m.image} alt="" loading={i < 6 ? "eager" : "lazy"} decoding="async" fetchpriority={i < 4 ? "high" : "auto"} onload={imgLoaded} />{/if}
          <span class="likes"><Icon name="heart" size={11} /> {formatCount(m.likes)}</span>
          <button class="heart" class:on={fav} onclick={(e) => heart(e, "gb", m)} aria-label={fav ? "Quitar de favoritos" : "Guardar en favoritos"}><Icon name={fav ? "heartFill" : "heart"} size={17} /></button>
          {#if jb}<span class="cardbar"><i style="width:{jb.total ? (jb.done / jb.total) * 100 : 8}%"></i></span>{/if}
        </div>
        <div class="meta">
          <b>{m.name}</b>
          <small>{m.author}</small>
        </div>
      </div>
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
    <Empty compact icon="search" title="Sin resultados" text="Prueba con otra palabra o cambia de sección." />
  {:else if !loading && more}
    <button class="more" onclick={() => loadPage()}>Cargar más</button>
  {/if}
  {#if more && items.length && !error}<div class="sentinel" use:nearEnd={() => !loading && visible && loadPage()}></div>{/if}
  {/if}
</main>

<Sheet open={swWarn} onClose={() => (swWarn = false)} title="Antes de entrar a SwaggyMods" expandable={false}>
  <div class="sw-warn">
    <span class="sw-logo"><SourceLogo id="swaggy" size={46} /></span>
    <p><b>SwaggyMods es una página de otra persona.</b> FunkVault lee su lista y baja cada mod desde donde está subido (casi siempre GameBanana).</p>
    <p class="muted-line"><Icon name="alert" size={15} /> Tal vez varios mods no se puedan descargar desde la app. En esos casos se abre su página.</p>
    <label class="sw-check"><input type="checkbox" bind:checked={swNoWarn} /> No volver a avisar</label>
    <div class="sw-row">
      <button class="btn-ghost" onclick={() => (swWarn = false)}>Cancelar</button>
      <button class="btn-main" onclick={enterSwaggy}>Entrar de todos modos</button>
    </div>
  </div>
</Sheet>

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

  @media (min-width: 760px) {
    main {
      max-width: 1100px;
      padding-left: 28px;
      padding-right: 28px;
    }

    .grid {
      grid-template-columns: repeat(auto-fill, minmax(200px, 1fr));
      gap: 16px;
    }

    .item.feat {
      grid-column: span 2;
    }
  }

  .item {
    display: flex;
    flex-direction: column;
    border-radius: 18px;
    overflow: hidden;
    background: var(--surface-2);
    border: 1px solid var(--line);
    text-align: left;
    /* Las tarjetas fuera de pantalla no se dibujan: el scroll va más ligero. */
    content-visibility: auto;
    contain-intrinsic-size: auto 210px;
    contain: layout paint;
  }

  .item.anim {
    animation: rise 0.45s var(--ease) backwards;
    animation-delay: var(--d);
  }

  .item.feat {
    contain-intrinsic-size: auto 320px;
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
    opacity: 0;
    transition: opacity 0.35s ease;
  }

  .thumb img:global(.ok) {
    opacity: 1;
  }

  .thumb {
    background: linear-gradient(110deg, rgba(255, 255, 255, 0.04) 30%, rgba(255, 255, 255, 0.09) 50%, rgba(255, 255, 255, 0.04) 70%);
    background-size: 200% 100%;
  }

  .sentinel {
    height: 1px;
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
    background: rgba(0, 0, 0, 0.62);
    color: #ffb3d9;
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
    grid-template-columns: repeat(var(--n, 2), 1fr);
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
    width: calc((100% - 8px) / var(--n, 2));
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

  .hubs button {
    flex-direction: column;
    gap: 5px;
  }

  .hub-name {
    display: flex;
    align-items: center;
    gap: 4px;
    font-size: 0.74rem;
    line-height: 1;
    white-space: nowrap;
  }

  .sorts .with-ic {
    display: inline-flex;
    align-items: center;
    gap: 5px;
  }

  .opening-veil {
    position: absolute;
    inset: 0;
    display: grid;
    place-items: center;
    background: rgba(8, 6, 14, 0.55);
    z-index: 3;
  }

  .item.opening {
    transform: scale(0.97);
  }

  .sw-warn {
    display: grid;
    gap: 10px;
    padding-bottom: 6px;
  }

  .sw-logo {
    justify-self: center;
    animation: swPop 0.5s var(--spring, ease) both;
  }

  @keyframes swPop {
    from {
      transform: scale(0.5) rotate(-20deg);
      opacity: 0;
    }
  }

  .sw-warn p {
    margin: 0;
    line-height: 1.45;
    font-size: 0.92rem;
  }

  .muted-line {
    display: flex;
    gap: 8px;
    align-items: flex-start;
    padding: 10px 12px;
    border-radius: 14px;
    background: rgba(255, 196, 0, 0.09);
    color: #ffd76b;
  }

  .sw-check {
    display: flex;
    align-items: center;
    gap: 8px;
    color: var(--muted);
    font-size: 0.86rem;
  }

  .sw-check input {
    flex: none;
    padding: 0;
    margin: 0;
    width: 18px;
    height: 18px;
    accent-color: var(--accent);
  }

  .sw-row {
    display: grid;
    grid-template-columns: 1fr 1.6fr;
    gap: 10px;
    margin-top: 4px;
  }

  .sw-row button {
    padding: 13px 10px;
    border-radius: 15px;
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


  .item {
    cursor: pointer;
    transition: transform 0.2s var(--spring);
  }

  .item:active {
    transform: scale(0.97);
  }

  .heart {
    position: absolute;
    top: 6px;
    left: 6px;
    z-index: 2;
    width: 34px;
    height: 34px;
    border-radius: 50%;
    display: grid;
    place-items: center;
    color: #fff;
    background: rgba(0, 0, 0, 0.5);
  }

  .heart.on {
    color: var(--accent-2);
    animation: beat 0.45s var(--spring);
  }

  @keyframes beat {
    40% {
      transform: scale(1.3);
    }
  }

  .cardbar {
    position: absolute;
    left: 8px;
    right: 8px;
    bottom: 8px;
    z-index: 2;
    height: 5px;
    border-radius: 99px;
    overflow: hidden;
    background: rgba(0, 0, 0, 0.55);
  }

  .cardbar i {
    display: block;
    height: 100%;
    border-radius: 99px;
    background: linear-gradient(90deg, var(--accent-3), var(--accent));
    transition: width 0.5s var(--ease);
  }

  .bases {
    margin: 2px 0 8px;
  }

  .fav-n {
    padding: 1px 7px;
    border-radius: 99px;
    font-size: 0.7rem;
    background: rgba(0, 0, 0, 0.25);
  }

  .hubs button {
    font-size: 0.86rem;
    padding: 9px 2px 8px !important;
  }

  .link-row :global(.ico) {
    color: var(--accent-3);
  }
</style>
