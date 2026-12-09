<script>
  import { untrack } from "svelte";
  import { onBack } from "../lib/back.js";
  import { panelIn, panelOut } from "../lib/anim.js";
  import Icon from "./Icon.svelte";
  import { profile } from "../lib/gamebanana.js";
  import { errorText, formatBytes, formatCount, log } from "../lib/api.js";
  import { downloadFile, jobFor } from "../lib/downloads.svelte.js";
  import { isFav, toggleFav } from "../lib/favorites.svelte.js";
  import Loader from "./Loader.svelte";
  import DownloadAnim from "./DownloadAnim.svelte";

  let { id, onClose } = $props();

  let closing = false;
  function close() {
    if (closing) return;
    closing = true;
    // Si por algo no se cerró, se puede volver a intentar.
    setTimeout(() => (closing = false), 700);
    onClose?.();
  }
  $effect(() => onBack(close));

  let mod = $state(null);
  let error = $state("");
  let expanded = $state(false);

  async function load() {
    const want = id;
    error = "";
    try {
      const m = await profile(want);
      if (want === id) mod = m; // si ya abriste otro mod, esta respuesta se ignora
    } catch (e) {
      if (want !== id) return;
      error = errorText(e);
      log("error", `GameBanana mod ${want}: ${error}`);
    }
  }

  $effect(() => {
    const want = id;
    if (!want) return;
    // Al cambiar de mod se limpia todo (si no, se quedaban las capturas del anterior).
    untrack(() => {
      mod = null;
      expanded = false;
      queued = {};
      load();
    });
  });

  let queued = $state({});

  async function get(file) {
    queued[file.id] = "busy";
    const ok = await downloadFile(file, mod.name, { type: "gb", id: mod.id, title: mod.name, stamp: mod.updated || 0 });
    queued[file.id] = ok ? "ok" : "";
  }
</script>

<div class="panel" in:panelIn out:panelOut>
  <header>
    <button class="round" onclick={close} aria-label="Volver">
      <Icon name="back" size={24} stroke={2.2} />
    </button>
    {#if mod}
      {@const fav = isFav("gb", mod.id)}
      <button class="round fav" class:on={fav} onclick={() => toggleFav({ source: "gb", id: mod.id, title: mod.name, img: mod.images[0] || "", sub: mod.author })} aria-label={fav ? "Quitar de favoritos" : "Guardar en favoritos"}>
        <Icon name={fav ? "heartFill" : "heart"} size={21} />
      </button>
    {/if}
  </header>

  <div class="scroll">
    {#if error}
      <div class="error">{error} <button onclick={load}>Reintentar</button></div>
    {:else if !mod}
      <div class="skel hero-skel"></div>
      <div class="skel line"></div>
      <div class="skel line short"></div>
    {:else}
      {#if mod.images.length}
        {#key mod.id}
          <div class="gallery rise">
            {#each mod.images as img}
              <img src={img} alt="" loading="lazy" decoding="async" />
            {/each}
          </div>
        {/key}
      {/if}

      <h2 class="rise" style="--d:60ms">{mod.name}</h2>
      <div class="by rise" style="--d:100ms">
        {#if mod.author}<span>por <b>{mod.author}</b></span>{/if}
        {#if mod.category}<span class="chip">{mod.category}</span>{/if}
        <span class="st"><Icon name="heart" size={14} /> {formatCount(mod.likes)}</span>
        <span class="st"><Icon name="eye" size={14} /> {formatCount(mod.views)}</span>
      </div>

      <h3>Archivos <small>· se descargan en segundo plano</small></h3>
      <div class="files">
        {#each mod.files as f, i (f.id)}
          {@const running = queued[f.id] === "ok" ? jobFor(mod.name) : null}
          <div class="file rise" style="--d:{140 + i * 50}ms">
            <div class="file-info">
              <b>{f.name}</b>
              <small>
                {#if f.external}{f.description}{:else}{formatBytes(f.size)} · {formatCount(f.downloads)} descargas{/if}
              </small>
              {#if f.description && !f.external}<p>{f.description}</p>{/if}
            </div>
            <button class="dl" class:ok={queued[f.id] === "ok" && !running} class:running onclick={() => get(f)} disabled={queued[f.id] === "busy"}>
              {#if running}
                <DownloadAnim size={21} progress={running.total ? running.done / running.total : null} active={running.status === "running"} />
              {:else if queued[f.id] === "ok"}
                <Icon name="check" size={20} stroke={3} />
              {:else if queued[f.id] === "busy"}
                <Loader size={5} />
              {:else}
                <Icon name="download" size={20} stroke={2.4} />
              {/if}
            </button>
          </div>
        {:else}
          <p class="muted">Este mod no tiene archivos para descargar.</p>
        {/each}
      </div>

      {#if mod.text}
        <h3>Descripción</h3>
        <div class="desc" class:open={expanded}>{mod.text}</div>
        {#if mod.text.length > 400}
          <button class="more" onclick={() => (expanded = !expanded)}>{expanded ? "Ver menos" : "Ver más"}</button>
        {/if}
      {/if}
    {/if}
  </div>
</div>

<style>
  .panel {
    position: fixed;
    inset: 0;
    z-index: 10;
    background: var(--panel);
    display: flex;
    flex-direction: column;
    padding-top: var(--top);
    will-change: transform;
  }

  header {
    padding: 8px 16px;
  }

  .round {
    width: 44px;
    height: 44px;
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

  .gallery {
    display: flex;
    gap: 10px;
    overflow-x: auto;
    scroll-snap-type: x mandatory;
    margin: 0 -16px 14px;
    padding: 0 16px;
  }

  .gallery img {
    height: 190px;
    max-width: 88vw;
    border-radius: 16px;
    object-fit: cover;
    scroll-snap-align: center;
    flex: none;
    background: var(--card);
  }

  h2 {
    margin: 0;
    font-size: 1.4rem;
  }

  .by {
    display: flex;
    flex-wrap: wrap;
    gap: 6px 12px;
    align-items: center;
    color: var(--muted);
    font-size: 0.85rem;
    margin: 8px 0 18px;
  }

  .by b {
    color: var(--text);
  }

  .st {
    display: inline-flex;
    align-items: center;
    gap: 4px;
  }

  .chip {
    padding: 3px 9px;
    border-radius: 99px;
    background: rgba(167, 139, 250, 0.16);
    color: var(--accent);
    font-size: 0.75rem;
  }

  h3 small {
    text-transform: none;
    letter-spacing: 0;
    font-weight: 500;
  }

  h3 {
    margin: 16px 0 10px;
    font-size: 0.82rem;
    text-transform: uppercase;
    letter-spacing: 0.6px;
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
    padding: 12px 12px 12px 14px;
    border-radius: 16px;
    background: var(--card);
    border: 1px solid var(--line);
  }

  .file-info {
    flex: 1;
    min-width: 0;
  }

  .file-info b {
    display: block;
    font-size: 0.92rem;
    word-break: break-word;
  }

  .file-info small {
    color: var(--muted);
    font-size: 0.75rem;
  }

  .file-info p {
    margin: 6px 0 0;
    font-size: 0.78rem;
    color: var(--muted);
  }

  .dl {
    width: 48px;
    height: 48px;
    flex: none;
    border-radius: 14px;
    display: grid;
    place-items: center;
    color: #0b0912;
    background: linear-gradient(135deg, var(--accent-3), var(--accent));
    box-shadow: 0 8px 22px rgba(34, 211, 238, 0.25);
  }

  .dl.ok {
    background: var(--ok);
    font-weight: 900;
    font-size: 1.2rem;
  }

  .fav.on {
    color: var(--accent-2);
    border-color: color-mix(in srgb, var(--accent-2) 50%, transparent);
  }

  .dl.running {
    color: var(--accent-3);
  }


  .desc {
    white-space: pre-wrap;
    color: #d6d0ea;
    font-size: 0.88rem;
    line-height: 1.55;
    max-height: 220px;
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
    margin-top: 8px;
    color: var(--accent);
    font-weight: 600;
    padding: 6px 0;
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
    height: 190px;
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

  @media (min-width: 760px) {
    header,
    .scroll {
      padding-left: max(24px, calc((100vw - 860px) / 2));
      padding-right: max(24px, calc((100vw - 860px) / 2));
    }

    .gallery img {
      height: 260px;
    }
  }
</style>
