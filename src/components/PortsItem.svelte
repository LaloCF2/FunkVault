<script>
  import { untrack } from "svelte";
  import { replaceState } from "$app/navigation";
  import Panel from "./Panel.svelte";
  import Icon from "./Icon.svelte";
  import { api, errorText, engineStyle, formatCount } from "../lib/api.js";
  import { toast } from "../lib/store.svelte.js";
  import { findItem, loadCatalog, linkAction, hostLabel, shareId, countDownload, KINDS, GAMA, LANGS } from "../lib/lalocf.js";
  import { downloadLink, jobFor } from "../lib/downloads.svelte.js";
  import { isFav, toggleFav } from "../lib/favorites.svelte.js";
  import Loader from "./Loader.svelte";
  import DownloadAnim from "./DownloadAnim.svelte";
  import { WEB } from "../lib/config.js";
  import { thumb, fallback } from "../lib/img.js";

  let { id, onClose } = $props();

  let item = $state(null);
  let error = $state("");
  let expanded = $state(false);
  let busy = $state({});

  async function load(want = id) {
    error = "";
    const found = findItem(want);
    if (found) {
      if (want === id) item = found;
      return;
    }
    try {
      await loadCatalog();
      const again = findItem(want);
      if (want !== id) return; // ya se abrió otra ficha
      item = again;
      if (!again) error = "No encontré ese contenido. Puede que sea secreto o lo hayan quitado.";
    } catch (e) {
      error = errorText(e);
    }
  }

  // Solo depende de `id`. (Antes también leía `item` y se volvía a ejecutar sin parar,
  // lo que congelaba la ficha y no dejaba salir.)
  $effect(() => {
    const want = id;
    if (!want) return;
    // Al cambiar de ficha se limpia (si no, se quedaban las capturas de la anterior).
    untrack(() => {
      if (item && item.id !== want) item = null;
      expanded = false;
      busy = {};
      load(want);
    });
  });

  let style = $derived(item ? engineStyle[item.engineKind] || engineStyle.other : engineStyle.other);

  async function get(d, i) {
    const action = linkAction(d.link);
    if (action === "item") {
      const other = shareId(d.link);
      if (other) replaceState("", { layer: "ports", id: other });
      return;
    }
    // Igual que en la página: tocar descargar cuenta una descarga.
    countDownload(item);
    if (action === "github") {
      downloadLink(d.link, item.title);
      return;
    }
    if (action === "browser") {
      api.openUrl(d.link).catch((e) => toast(errorText(e), "error"));
      return;
    }
    busy[i] = "busy";
    const ok = await downloadLink(d.link, item.title, { type: "ports", id: item.id, title: item.title, stamp: portsStamp(item) });
    busy[i] = ok ? "ok" : "";
  }

  async function copyLink() {
    const url = `${WEB.ports}/?share=${id}`;
    try {
      await navigator.clipboard.writeText(url);
      toast("Enlace copiado");
    } catch {
      toast(url);
    }
  }

  /** Huella de la versión de la ficha (cambia cuando LaloCF la actualiza). */
  function portsStamp(it) {
    return [it.version, it.updated || 0, it.downloads.map((d) => d.link).join(",")].join("|");
  }

  const actionIcon = { download: "download", browser: "external", item: "chevron", github: "chevron" };
</script>

<Panel {onClose} title={item?.title || "LaloCF Ports"} subtitle={item ? KINDS[item.kind]?.label.replace(/s$/, "") : ""}>
  {#snippet actions()}
    {#if item}
      {@const fav = isFav("ports", item.id)}
      <button class="fav-btn" class:on={fav} onclick={() => toggleFav({ source: "ports", id: item.id, title: item.title, img: item.img, sub: item.engine || KINDS[item.kind]?.label })} aria-label={fav ? "Quitar de favoritos" : "Guardar en favoritos"}>
        <Icon name={fav ? "heartFill" : "heart"} size={21} />
      </button>
    {/if}
  {/snippet}
  {#if error}
    <div class="error">{error} <button onclick={load}>Reintentar</button></div>
  {:else if !item}
    <div class="skel hero-skel"></div>
    <div class="skel line"></div>
    <div class="skel line short"></div>
  {:else}
    {#key item.id}
      <div class="gallery rise" class:logo={item.kind === "apk"}>
        {#each item.images as img, i}
          <img src={thumb(img, 1000)} data-orig={img} alt="" loading={i ? "lazy" : "eager"} decoding="async" onerror={fallback} />
        {/each}
      </div>
    {/key}

    <h2 class="rise" style="--d:40ms">{item.title}</h2>
    <div class="badges rise" style="--d:70ms">
      {#if item.pinned}<span class="b pin"><Icon name="star" size={13} /> Fijado</span>{/if}
      {#if item.isNew}<span class="b new">Nuevo</span>{/if}
      {#if item.engine}<span class="b eng" style="--c:{style.color}">{item.engine}</span>{/if}
      {#if item.gama}<span class="b"><Icon name="cpu" size={13} /> {GAMA[item.gama] || item.gama}</span>{/if}
      {#if item.ram}<span class="b">{item.ram}</span>{/if}
      {#if item.size}<span class="b"><Icon name="drive" size={13} /> {item.size}</span>{/if}
      {#if item.lang}<span class="b">{LANGS[item.lang] || item.lang}</span>{/if}
      {#if item.downloadsCount}<span class="b"><Icon name="download" size={13} /> {formatCount(item.downloadsCount)}</span>{/if}
    </div>
    {#if item.version}<p class="version rise" style="--d:90ms"><Icon name="info" size={15} /> {item.version}</p>{/if}

    {#if item.broken}
      <div class="warn"><Icon name="alert" size={18} /> Alguien reportó que un enlace no funciona. Puede que falle.</div>
    {/if}

    <h3>Descargas</h3>
    <div class="files">
      {#each item.downloads as d, i}
        {@const action = linkAction(d.link)}
        {@const running = busy[i] === "ok" ? jobFor(item.title) : null}
        <button class="file rise" style="--d:{110 + i * 45}ms" onclick={() => get(d, i)} disabled={busy[i] === "busy"}>
          <span class="host">{hostLabel(d.link)}</span>
          <span class="file-info">
            <b>{d.name}</b>
            <small>{action === "download" ? "Se descarga dentro de FunkVault" : action === "item" ? "Abrir en FunkVault" : action === "github" ? "Ver versiones de GitHub en FunkVault" : "Se abre en el navegador"}</small>
          </span>
          <span class="dl" class:ext={action !== "download" && action !== "github"} class:ok={busy[i] === "ok" && !running}>
            {#if running}<DownloadAnim size={21} progress={running.total ? running.done / running.total : null} active={running.status === "running"} />
            {:else if busy[i] === "busy"}<Loader size={5} />
            {:else if busy[i] === "ok"}<Icon name="check" size={20} stroke={3} />
            {:else}<Icon name={actionIcon[action] || "external"} size={20} stroke={2.4} />{/if}
          </span>
        </button>
      {:else}
        <p class="muted">No tiene enlaces de descarga.</p>
      {/each}
    </div>

    {#if item.desc}
      <h3>Descripción</h3>
      <div class="desc" class:open={expanded || item.desc.length < 400}>{item.desc}</div>
      {#if item.desc.length >= 400}
        <button class="more" onclick={() => (expanded = !expanded)}>{expanded ? "Ver menos" : "Ver más"}</button>
      {/if}
    {/if}

    {#if item.changelog}
      <h3>Novedades</h3>
      <div class="desc open">{item.changelog}</div>
    {/if}

    {#if item.creator}
      <h3>Créditos</h3>
      <button class="credit" onclick={() => item.creatorLink && api.openUrl(item.creatorLink)} disabled={!item.creatorLink}>
        <Icon name="user" size={18} /> Creador original: <b>{item.creator}</b>
        {#if item.creatorLink}<Icon name="external" size={15} />{/if}
      </button>
    {/if}

    <div class="foot">
      <button onclick={() => api.openUrl(`${WEB.ports}/?share=${id}`)}><Icon name="globe" size={18} /> Ver en la web</button>
      <button onclick={copyLink}><Icon name="link" size={18} /> Copiar enlace</button>
    </div>
  {/if}
</Panel>

<style>
  .gallery {
    display: flex;
    gap: 10px;
    overflow-x: auto;
    scroll-snap-type: x mandatory;
    margin: 0 -16px 14px;
    padding: 0 16px;
    scrollbar-width: none;
  }

  .gallery img {
    height: 200px;
    max-width: 88vw;
    border-radius: 18px;
    object-fit: cover;
    scroll-snap-align: center;
    flex: none;
    background: var(--card);
  }

  .gallery.logo img {
    height: 140px;
    width: 140px;
    object-fit: contain;
    padding: 12px;
    background: rgba(255, 255, 255, 0.05);
  }

  h2 {
    margin: 0;
    font-size: 1.45rem;
  }

  .badges {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
    margin: 10px 0 6px;
  }

  .b {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    padding: 4px 10px;
    border-radius: 99px;
    font-size: 0.74rem;
    font-weight: 700;
    background: rgba(255, 255, 255, 0.06);
    color: #ddd6f5;
  }

  .b.eng {
    color: var(--c);
    background: color-mix(in srgb, var(--c) 16%, transparent);
  }

  .b.pin {
    color: var(--warn);
  }

  .b.new {
    color: #0b0912;
    background: var(--ok);
  }

  .version {
    display: flex;
    gap: 6px;
    align-items: center;
    margin: 6px 0 0;
    color: var(--muted);
    font-size: 0.84rem;
  }

  .warn {
    display: flex;
    gap: 8px;
    align-items: center;
    margin-top: 12px;
    padding: 10px 12px;
    border-radius: 14px;
    font-size: 0.84rem;
    color: #fde68a;
    background: rgba(250, 204, 21, 0.1);
    border: 1px solid rgba(250, 204, 21, 0.3);
  }

  h3 {
    margin: 20px 0 10px;
    font-size: 0.78rem;
    text-transform: uppercase;
    letter-spacing: 0.8px;
    color: var(--muted);
  }

  .files {
    display: flex;
    flex-direction: column;
    gap: 10px;
  }

  .file {
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 12px;
    border-radius: 16px;
    text-align: left;
    background: var(--card);
    border: 1px solid var(--line);
  }

  .host {
    flex: none;
    min-width: 58px;
    padding: 6px 8px;
    border-radius: 10px;
    text-align: center;
    font-size: 0.68rem;
    font-weight: 900;
    color: var(--accent-3);
    background: rgba(46, 230, 255, 0.1);
  }

  .file-info {
    flex: 1;
    min-width: 0;
  }

  .file-info b {
    display: block;
    font-size: 0.9rem;
    word-break: break-word;
  }

  .file-info small {
    color: var(--muted);
    font-size: 0.74rem;
  }

  .dl {
    width: 44px;
    height: 44px;
    flex: none;
    border-radius: 13px;
    display: grid;
    place-items: center;
    color: #0b0912;
    background: linear-gradient(135deg, var(--accent-3), var(--accent));
  }

  .dl.ext {
    color: var(--text);
    background: rgba(255, 255, 255, 0.08);
  }

  .dl.ok {
    background: var(--ok);
    color: #0b0912;
  }

  .fav-btn {
    width: 44px;
    height: 44px;
    flex: none;
    border-radius: 14px;
    display: grid;
    place-items: center;
    background: var(--card);
    border: 1px solid var(--line);
  }

  .fav-btn.on {
    color: var(--accent-2);
    border-color: color-mix(in srgb, var(--accent-2) 50%, transparent);
  }


  .desc {
    white-space: pre-wrap;
    color: #d6d0ea;
    font-size: 0.88rem;
    line-height: 1.55;
    max-height: 200px;
    overflow: hidden;
    mask-image: linear-gradient(#000 70%, transparent);
    -webkit-mask-image: linear-gradient(#000 70%, transparent);
    user-select: text;
    -webkit-user-select: text;
  }

  .desc.open {
    max-height: none;
    mask-image: none;
    -webkit-mask-image: none;
  }

  .more {
    margin-top: 6px;
    color: var(--accent);
    font-weight: 700;
    padding: 6px 0;
  }

  .credit {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 12px 14px;
    border-radius: 14px;
    width: 100%;
    text-align: left;
    font-size: 0.88rem;
    background: var(--card);
    border: 1px solid var(--line);
  }

  .foot {
    display: flex;
    gap: 8px;
    margin-top: 22px;
  }

  .foot button {
    flex: 1;
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 8px;
    padding: 12px;
    border-radius: 14px;
    font-weight: 700;
    font-size: 0.86rem;
    background: rgba(255, 255, 255, 0.06);
    border: 1px solid var(--line);
  }

  .muted {
    color: var(--muted);
  }

  .skel {
    border-radius: 14px;
    background: linear-gradient(90deg, var(--card) 0%, var(--card-strong) 50%, var(--card) 100%);
    background-size: 200% 100%;
    animation: shimmer 1.3s linear infinite;
    margin-bottom: 12px;
  }

  .hero-skel {
    height: 200px;
  }

  .line {
    height: 22px;
    width: 80%;
  }

  .line.short {
    width: 45%;
  }

  @keyframes shimmer {
    from {
      background-position: 200% 0;
    }
    to {
      background-position: -200% 0;
    }
  }

  .error {
    padding: 14px;
    border-radius: 14px;
    background: rgba(248, 113, 113, 0.1);
    color: #fecaca;
  }

  .error button {
    margin-left: 8px;
    text-decoration: underline;
  }
</style>
