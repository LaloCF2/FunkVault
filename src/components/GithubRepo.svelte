<script>
  import { untrack } from "svelte";
  import { slide } from "svelte/transition";
  import Panel from "./Panel.svelte";
  import Icon from "./Icon.svelte";
  import { api, errorText, formatBytes, formatCount, log } from "../lib/api.js";
  import { toast, motion } from "../lib/store.svelte.js";
  import { loadRepo, looksFnf, platformOf, sourceZip } from "../lib/github.js";
  import { enqueue } from "../lib/downloads.svelte.js";

  let { owner, repo, tag = "", onClose } = $props();

  let data = $state(null);
  let error = $state("");
  let accepted = $state(false);
  let open = $state(0);
  let queued = $state({});
  let showAll = $state(false);

  async function load(o, r, t) {
    data = null;
    error = "";
    try {
      const res = await loadRepo(o, r, t);
      data = res;
      accepted = looksFnf(res.info, res.releases);
      if (!accepted) log("info", `GitHub ${o}/${r}: no parece de FNF, se pide confirmación`);
    } catch (e) {
      error = errorText(e);
      log("error", `GitHub ${o}/${r}: ${error}`);
    }
  }

  $effect(() => {
    const [o, r, t] = [owner, repo, tag];
    untrack(() => load(o, r, t));
  });

  function sorted(assets) {
    return [...(assets || [])].map((a) => ({ ...a, p: platformOf(a.name) })).sort((a, b) => a.p.rank - b.p.rank);
  }

  async function get(asset, release) {
    queued[asset.id] = "busy";
    const id = await enqueue(asset.browser_download_url, `${data.info.name} ${release.tag_name}`, asset.name);
    queued[asset.id] = id ? "ok" : "";
  }

  async function getSource() {
    const z = sourceZip(data.info);
    queued.source = "busy";
    const id = await enqueue(z.url, `${data.info.name} (código)`, z.name);
    queued.source = id ? "ok" : "";
  }

  function date(s) {
    try {
      return new Date(s).toLocaleDateString("es-MX", { day: "numeric", month: "short", year: "numeric" });
    } catch {
      return "";
    }
  }
</script>

<Panel {onClose} title={data?.info.name || repo} subtitle="GitHub · {owner}">
  {#if error}
    <div class="error">{error} <button onclick={() => load(owner, repo, tag)}>Reintentar</button></div>
  {:else if !data}
    <div class="skel big"></div>
    <div class="skel"></div>
    <div class="skel short"></div>
  {:else}
    <section class="head rise">
      {#if data.info.owner?.avatar_url}<img src={data.info.owner.avatar_url} alt="" />{/if}
      <div>
        <b>{data.info.full_name}</b>
        {#if data.info.description}<p>{data.info.description}</p>{/if}
        <div class="stats">
          <span><Icon name="star" size={14} /> {formatCount(data.info.stargazers_count)}</span>
          {#if data.releases.length}<span><Icon name="tag" size={14} /> {data.releases.length} versión(es)</span>{/if}
          {#if data.info.license?.spdx_id}<span>{data.info.license.spdx_id}</span>{/if}
        </div>
      </div>
    </section>

    {#if !accepted}
      <div class="notfnf rise" style="--d:60ms">
        <Icon name="alert" size={22} />
        <div>
          <b>Esto no parece de Friday Night Funkin'</b>
          <p>No encontré nada de FNF en el nombre, la descripción ni los archivos. ¿Quieres verlo de todos modos?</p>
          <div class="row">
            <button class="ghost" onclick={onClose}>Cancelar</button>
            <button class="btn-main" onclick={() => (accepted = true)}>Ver de todos modos</button>
          </div>
        </div>
      </div>
    {:else}
      {#if data.releases.length}
        <h3>Versiones</h3>
        {#each data.releases as r, i (r.id)}
          {@const assets = sorted(r.assets)}
          {@const visible = showAll ? assets : assets.filter((a) => a.p.ok)}
          <div class="release" class:open={open === i}>
            <button class="rel-head" onclick={() => (open = open === i ? -1 : i)}>
              <span class="tagname">{r.tag_name}</span>
              <span class="rel-info">
                <b>{r.name || r.tag_name}</b>
                <small>{date(r.published_at)}{r.prerelease ? " · prueba" : ""}{i === 0 && !tag ? " · la más nueva" : ""}</small>
              </span>
              <Icon name={open === i ? "up" : "down"} size={18} />
            </button>
            {#if open === i}
              <div class="assets" transition:slide={{ duration: motion(220) }}>
                {#each visible as a (a.id)}
                  <div class="asset">
                    <span class="plat" class:android={a.p.label === "Android"}><Icon name={a.p.icon} size={16} /> {a.p.label}</span>
                    <span class="a-info">
                      <b>{a.name}</b>
                      <small>{formatBytes(a.size)} · {formatCount(a.download_count)} descargas</small>
                    </span>
                    <button class="dl" class:ok={queued[a.id] === "ok"} onclick={() => get(a, r)} disabled={queued[a.id] === "busy"} aria-label="Descargar">
                      {#if queued[a.id] === "busy"}<span class="mini-spin"></span>{:else if queued[a.id] === "ok"}<Icon name="check" size={18} stroke={3} />{:else}<Icon name="download" size={18} stroke={2.4} />{/if}
                    </button>
                  </div>
                {:else}
                  <p class="muted">Esta versión no trae archivos para Android.</p>
                {/each}
                {#if assets.some((a) => !a.p.ok)}
                  <button class="link" onclick={() => (showAll = !showAll)}>{showAll ? "Ocultar los de PC e iOS" : `Ver también los de PC e iOS (${assets.filter((a) => !a.p.ok).length})`}</button>
                {/if}
                {#if r.body}
                  <details>
                    <summary>Notas de la versión</summary>
                    <div class="notes">{r.body}</div>
                  </details>
                {/if}
              </div>
            {/if}
          </div>
        {/each}
      {:else}
        <p class="muted">Este repositorio no tiene versiones publicadas.</p>
      {/if}

      <h3>Código</h3>
      <button class="source" onclick={getSource} disabled={queued.source === "busy"}>
        <span class="s-ico"><Icon name="code" size={20} /></span>
        <span class="a-info">
          <b>Descargar el código (.zip)</b>
          <small>Rama {data.info.default_branch}. Útil para scripts y mods que se suben como código.</small>
        </span>
        {#if queued.source === "ok"}<Icon name="check" size={18} />{:else}<Icon name="download" size={18} />{/if}
      </button>
    {/if}

    <button class="open-web" onclick={() => api.openUrl(data.info.html_url).catch((e) => toast(errorText(e), "error"))}>
      <Icon name="external" size={17} /> Abrir en GitHub
    </button>
  {/if}
</Panel>

<style>
  .head {
    display: flex;
    gap: 14px;
    align-items: flex-start;
  }

  .head img {
    width: 54px;
    height: 54px;
    border-radius: 16px;
    flex: none;
  }

  .head b {
    font-size: 1.05rem;
    word-break: break-word;
  }

  .head p {
    margin: 4px 0 0;
    color: #d6d0ea;
    font-size: 0.86rem;
    line-height: 1.45;
  }

  .stats {
    display: flex;
    flex-wrap: wrap;
    gap: 6px 12px;
    margin-top: 8px;
    color: var(--muted);
    font-size: 0.78rem;
  }

  .stats span {
    display: inline-flex;
    align-items: center;
    gap: 4px;
  }

  .notfnf {
    display: flex;
    gap: 12px;
    margin-top: 16px;
    padding: 14px;
    border-radius: 18px;
    color: var(--warn);
    background: rgba(250, 204, 21, 0.08);
    border: 1px solid rgba(250, 204, 21, 0.3);
  }

  .notfnf b {
    color: var(--text);
  }

  .notfnf p {
    margin: 4px 0 12px;
    color: var(--muted);
    font-size: 0.84rem;
  }

  .row {
    display: flex;
    gap: 8px;
  }

  .row button {
    flex: 1;
    padding: 11px;
    border-radius: 13px;
    font-weight: 800;
  }

  .ghost {
    background: rgba(255, 255, 255, 0.07);
    color: var(--text);
  }

  h3 {
    margin: 20px 4px 10px;
    font-size: 0.75rem;
    text-transform: uppercase;
    letter-spacing: 1px;
    color: var(--muted);
  }

  .release {
    margin-bottom: 8px;
    border-radius: 16px;
    background: var(--card);
    border: 1px solid var(--line);
    overflow: hidden;
  }

  .release.open {
    border-color: rgba(179, 136, 255, 0.4);
  }

  .rel-head {
    width: 100%;
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 12px;
    text-align: left;
  }

  .rel-head:active {
    transform: none;
  }

  .tagname {
    flex: none;
    max-width: 90px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    padding: 5px 9px;
    border-radius: 9px;
    font-size: 0.72rem;
    font-weight: 900;
    color: var(--accent);
    background: rgba(179, 136, 255, 0.14);
  }

  .rel-info,
  .a-info {
    flex: 1;
    min-width: 0;
  }

  .rel-info b,
  .a-info b {
    display: block;
    font-size: 0.88rem;
    word-break: break-word;
  }

  .rel-info small,
  .a-info small {
    color: var(--muted);
    font-size: 0.74rem;
  }

  .assets {
    padding: 0 12px 12px;
    display: flex;
    flex-direction: column;
    gap: 8px;
  }

  .asset,
  .source {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 10px;
    border-radius: 13px;
    background: rgba(255, 255, 255, 0.04);
    text-align: left;
    width: 100%;
  }

  .plat {
    flex: none;
    display: inline-flex;
    align-items: center;
    gap: 4px;
    padding: 4px 8px;
    border-radius: 9px;
    font-size: 0.7rem;
    font-weight: 800;
    color: var(--muted);
    background: rgba(255, 255, 255, 0.06);
  }

  .plat.android {
    color: var(--ok);
    background: rgba(74, 222, 128, 0.12);
  }

  .dl {
    width: 42px;
    height: 42px;
    flex: none;
    border-radius: 12px;
    display: grid;
    place-items: center;
    color: #0b0912;
    background: linear-gradient(135deg, var(--accent-3), var(--accent));
  }

  .dl.ok {
    background: var(--ok);
  }

  .s-ico {
    width: 40px;
    height: 40px;
    flex: none;
    border-radius: 12px;
    display: grid;
    place-items: center;
    color: var(--accent-3);
    background: rgba(46, 230, 255, 0.1);
  }

  .link {
    align-self: flex-start;
    color: var(--accent);
    font-weight: 700;
    font-size: 0.8rem;
    padding: 4px 0;
  }

  details {
    font-size: 0.82rem;
    color: var(--muted);
  }

  summary {
    cursor: pointer;
    font-weight: 700;
    padding: 4px 0;
  }

  .notes {
    white-space: pre-wrap;
    max-height: 260px;
    overflow-y: auto;
    margin-top: 6px;
    line-height: 1.5;
    user-select: text;
    -webkit-user-select: text;
  }

  .open-web {
    width: 100%;
    margin-top: 18px;
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 8px;
    padding: 12px;
    border-radius: 14px;
    font-weight: 700;
    background: rgba(255, 255, 255, 0.06);
    border: 1px solid var(--line);
  }

  .muted {
    color: var(--muted);
    font-size: 0.85rem;
  }

  .mini-spin {
    width: 16px;
    height: 16px;
    border-radius: 50%;
    border: 3px solid rgba(0, 0, 0, 0.2);
    border-top-color: #0b0912;
    animation: spin 0.8s linear infinite;
  }

  .skel {
    height: 22px;
    margin-bottom: 12px;
    border-radius: 12px;
    background: var(--card);
  }

  .skel.big {
    height: 70px;
  }

  .skel.short {
    width: 50%;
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
