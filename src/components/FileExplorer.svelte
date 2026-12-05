<script>
  // Explorador de archivos del Modo creador: solo las carpetas de las bases (y FunkVault).
  // Editar código, ver imágenes/audios, mover, copiar, renombrar, mayúsculas, papelera y buscar.
  import { untrack } from "svelte";
  import { fly, slide, fade } from "svelte/transition";
  import { onBack } from "../lib/back.js";
  import { panelIn, panelOut } from "../lib/anim.js";
  import { api, errorText, formatBytes, timeAgo } from "../lib/api.js";
  import { app, engineInfo, dirs, toast, undoToast, motion } from "../lib/store.svelte.js";
  import { restore } from "../lib/trash.js";
  import { longPress } from "../lib/gestures.js";
  import { haptic } from "../lib/haptics.js";
  import Icon from "./Icon.svelte";
  import Loader from "./Loader.svelte";
  import Sheet from "./Sheet.svelte";
  import Empty from "./Empty.svelte";
  import Toggle from "./Toggle.svelte";
  import CodeEditor from "./CodeEditor.svelte";
  import SpriteTool from "./SpriteTool.svelte";

  /** start: { path, root, label } para abrir directo en una carpeta (por ejemplo, un mod). */
  let { onClose, start = null } = $props();

  let closing = false;
  function close() {
    if (closing) return;
    closing = true;
    setTimeout(() => (closing = false), 700);
    onClose?.();
  }

  // ---------- Raíces: las bases y FunkVault ----------
  let roots = $derived([
    ...app.engines
      .filter((e) => !e.locked)
      .map((e) => {
        const i = engineInfo(e);
        return { path: e.path, label: i.fullName, sub: e.id, icon: i.icon, color: i.style.color, letter: i.style.label };
      }),
    { path: dirs().base, label: "FunkVault", sub: "Descargas, respaldos y resultados", icon: "/logo.png", color: "var(--accent)" },
  ]);

  let root = $state(untrack(() => start?.root || null)); // { path, label }
  let cwd = $state(untrack(() => start?.path || null));
  let entries = $state([]);
  let loading = $state(false);
  let error = $state("");

  // Atrás: primero cierra lo abierto, luego sube de carpeta, luego sale.
  $effect(() =>
    onBack(() => {
      if (selecting) return exitSelect();
      if (searchOn) return closeSearch();
      if (cwd && root && cwd !== root.path) return up();
      if (cwd && !start) {
        cwd = null;
        root = null;
        return;
      }
      close();
    })
  );

  async function load() {
    if (!cwd) return;
    loading = true;
    error = "";
    try {
      entries = await api.fsList(cwd);
    } catch (e) {
      error = errorText(e);
      entries = [];
    }
    loading = false;
  }

  $effect(() => {
    if (cwd) untrack(() => load());
  });

  function openRoot(r) {
    haptic();
    root = { path: r.path, label: r.label };
    cwd = r.path;
  }

  function go(path) {
    exitSelect();
    cwd = path;
  }

  function up() {
    if (!cwd || !root) return;
    if (cwd === root.path) {
      if (start) return close();
      cwd = null;
      root = null;
      return;
    }
    cwd = cwd.split("/").slice(0, -1).join("/");
  }

  let crumbs = $derived.by(() => {
    if (!cwd || !root) return [];
    const rel = cwd.slice(root.path.length).split("/").filter(Boolean);
    const out = [{ label: root.label, path: root.path }];
    let acc = root.path;
    for (const r of rel) {
      acc += "/" + r;
      out.push({ label: r, path: acc });
    }
    return out;
  });

  // ---------- Tipos ----------
  const CODE = ["lua", "hx", "hxs", "hxc", "hscript", "json", "xml", "txt", "frag", "vert", "glsl", "ini", "cfg", "md", "yaml", "yml", "csv"];
  const IMG = ["png", "jpg", "jpeg", "webp", "gif", "bmp"];
  const AUDIO = ["ogg", "mp3", "wav", "m4a"];
  const VIDEO = ["mp4", "webm"];

  function kindOf(e) {
    if (e.dir) return "dir";
    if (CODE.includes(e.ext)) return "code";
    if (IMG.includes(e.ext)) return "img";
    if (AUDIO.includes(e.ext)) return "audio";
    if (VIDEO.includes(e.ext)) return "video";
    if (["zip", "7z", "rar"].includes(e.ext)) return "zip";
    return "file";
  }

  const kindIcon = { dir: "folder", code: "code", img: "image", audio: "music", video: "video", zip: "archive", file: "file" };
  const kindColor = { dir: "#facc15", code: "#2ee6ff", img: "#ff5fb0", audio: "#4ade80", video: "#ff9f43", zip: "#b388ff", file: "#a49dbf" };

  // ---------- Abrir ----------
  let editing = $state(null); // ruta del archivo de código
  let preview = $state(null); // { entry, url, w, h, xml }
  let audioUrl = $state("");
  let sprite = $state(null); // { files: [{path,name}], origin }

  async function open(e) {
    if (selecting) return toggle(e);
    const k = kindOf(e);
    if (k === "dir") return go(e.path);
    if (k === "code") {
      editing = e.path;
      return;
    }
    if (k === "img" || k === "audio" || k === "video") {
      if (e.size > 40e6) return toast("Muy pesado para verlo aquí (más de 40 MB)", "error");
      try {
        const b64 = await api.fsReadB64(e.path);
        const mime = k === "img" ? `image/${e.ext === "jpg" ? "jpeg" : e.ext}` : k === "audio" ? `audio/${e.ext === "mp3" ? "mpeg" : e.ext}` : `video/${e.ext}`;
        const url = `data:${mime};base64,${b64}`;
        const base = e.name.replace(/\.[^.]+$/, "");
        const xml = entries.find((x) => !x.dir && x.ext === "xml" && x.name.replace(/\.[^.]+$/, "").toLowerCase() === base.toLowerCase());
        preview = { entry: e, url, kind: k, xml: xml || null, w: 0, h: 0 };
        if (k === "img") {
          const im = new Image();
          im.onload = () => preview && (preview = { ...preview, w: im.naturalWidth, h: im.naturalHeight });
          im.src = url;
        }
      } catch (err) {
        toast(errorText(err), "error");
      }
      return;
    }
    if (k === "zip") {
      toast("Para instalar un mod, usa «Instalar desde archivo» en Descargas", "ok");
      return;
    }
    toast("No sé abrir ese tipo de archivo");
  }

  // ---------- Selección ----------
  let selecting = $state(false);
  let picked = $state([]); // rutas
  let pickedEntries = $derived(entries.filter((e) => picked.includes(e.path)));

  function startSelect(e) {
    selecting = true;
    picked = [e.path];
  }
  function exitSelect() {
    selecting = false;
    picked = [];
  }
  function toggle(e) {
    haptic();
    picked = picked.includes(e.path) ? picked.filter((p) => p !== e.path) : [...picked, e.path];
    if (!picked.length) exitSelect();
  }
  function selectAll() {
    haptic();
    picked = picked.length === entries.length ? [] : entries.map((e) => e.path);
    if (!picked.length) exitSelect();
  }

  // ---------- Copiar / mover / pegar ----------
  let clip = $state(null); // { paths, copy }
  function toClip(copy) {
    clip = { paths: [...picked], copy };
    toast(`${picked.length} listo(s) para ${copy ? "copiar" : "mover"}: ve a la carpeta y toca «Pegar aquí»`);
    exitSelect();
  }
  async function paste() {
    if (!clip || !cwd) return;
    busy = true;
    try {
      const n = await api.fsTransfer(clip.paths, cwd, clip.copy);
      haptic("confirm");
      toast(`${n} ${clip.copy ? "copiado(s)" : "movido(s)"} aquí`);
      clip = null;
      await load();
    } catch (e) {
      toast(errorText(e), "error");
    }
    busy = false;
  }

  let busy = $state(false);

  // ---------- Renombrar ----------
  let renameOf = $state(null);
  let renameValue = $state("");
  function askRename() {
    const e = pickedEntries[0];
    if (!e) return;
    renameOf = e;
    renameValue = e.name;
  }
  async function doRename() {
    const e = renameOf;
    const name = renameValue.trim();
    if (!e || !name || name === e.name) return (renameOf = null);
    try {
      await api.fsRename(e.path, name);
      toast(`Renombrado a «${name}»`);
      renameOf = null;
      exitSelect();
      load();
    } catch (err) {
      toast(errorText(err), "error");
    }
  }

  // ---------- Mayúsculas / minúsculas ----------
  let caseOpen = $state(false);
  let caseRecursive = $state(false);
  const CASES = [
    { id: "lower", label: "todo en minúsculas", sample: "boyfriend_idle.png" },
    { id: "upper", label: "TODO EN MAYÚSCULAS", sample: "BOYFRIEND_IDLE.png" },
    { id: "title", label: "Cada Palabra Con Mayúscula", sample: "Boyfriend_Idle.png" },
    { id: "first", label: "Solo la primera letra", sample: "Boyfriend_idle.png" },
  ];
  async function applyCase(mode) {
    busy = true;
    try {
      const r = await api.fsCase(picked, mode, caseRecursive);
      haptic("confirm");
      toast(r.length ? `${r.length} nombre(s) cambiados` : "Ya estaban así");
      caseOpen = false;
      exitSelect();
      load();
    } catch (e) {
      toast(errorText(e), "error");
    }
    busy = false;
  }

  // ---------- Borrar (papelera) ----------
  async function trashPicked() {
    const list = [...picked];
    busy = true;
    try {
      const done = await api.fsTrash(list, dirs().trash);
      exitSelect();
      load();
      undoToast(`${done.length} a la papelera`, async () => {
        for (const e of [...done].reverse()) await restore(e, true);
        toast("Regresado");
        load();
      });
    } catch (e) {
      toast(errorText(e), "error");
    }
    busy = false;
  }

  // ---------- Nueva carpeta ----------
  let mkOpen = $state(false);
  let mkName = $state("");
  async function doMkdir() {
    const n = mkName.trim();
    if (!n) return;
    try {
      await api.fsMkdir(`${cwd}/${n}`);
      mkOpen = false;
      mkName = "";
      load();
    } catch (e) {
      toast(errorText(e), "error");
    }
  }

  // ---------- Buscar ----------
  let searchOn = $state(false);
  let query = $state("");
  let results = $state(null);
  let searching = $state(false);
  let searchTimer;
  function closeSearch() {
    searchOn = false;
    query = "";
    results = null;
  }
  function onQuery() {
    clearTimeout(searchTimer);
    if (!query.trim()) return (results = null);
    searchTimer = setTimeout(async () => {
      searching = true;
      try {
        results = await api.fsSearch(cwd, query.trim(), 200);
      } catch (e) {
        toast(errorText(e), "error");
      }
      searching = false;
    }, 350);
  }

  // ---------- Spritesheet Generator ----------
  function toSprite(list) {
    const files = list.filter((e) => !e.dir).map((e) => ({ path: e.path, name: e.name, ext: e.ext }));
    if (!files.length) return toast("Elige imágenes, XML o audios", "error");
    sprite = { files, origin: cwd };
    exitSelect();
  }

  function shownList() {
    return results ?? entries;
  }

  let spriteable = $derived(pickedEntries.some((e) => ["png", "xml", "json", "ogg", "astc", "zip"].includes(e.ext)));

  function fileSub(e) {
    if (e.dir) return `${e.count ?? 0} elemento(s)`;
    return `${formatBytes(e.size)} · ${timeAgo(e.modified)}`;
  }
</script>

<div class="panel" in:panelIn out:panelOut>
  <header>
    <button class="round" onclick={() => (cwd ? up() : close())} aria-label="Atrás"><Icon name="back" size={24} stroke={2.2} /></button>
    <div class="titles">
      <h2>{cwd ? crumbs[crumbs.length - 1]?.label : "Explorador"}</h2>
      <small>{cwd ? "Mantén presionado para elegir varios" : "Carpetas de tus bases"}</small>
    </div>
    {#if cwd}
      <button class="round" class:on={searchOn} onclick={() => (searchOn ? closeSearch() : (searchOn = true))} aria-label="Buscar"><Icon name="search" size={20} /></button>
      <button class="round" onclick={() => { mkOpen = true; mkName = ""; }} aria-label="Nueva carpeta"><Icon name="plus" size={20} /></button>
    {/if}
  </header>

  {#if cwd}
    <nav class="crumbs no-ptr">
      {#each crumbs as c, i}
        {#if i}<Icon name="chevron" size={13} />{/if}
        <button class:last={i === crumbs.length - 1} onclick={() => go(c.path)}>{c.label}</button>
      {/each}
    </nav>
    {#if searchOn}
      <div class="search" transition:slide={{ duration: motion(200) }}>
        <Icon name="search" size={17} />
        <!-- svelte-ignore a11y_autofocus -->
        <input bind:value={query} oninput={onQuery} placeholder="Buscar archivos aquí y en subcarpetas…" autofocus />
        {#if searching}<Loader size={5} />{/if}
      </div>
    {/if}
  {/if}

  <div class="scroll">
    {#if !cwd}
      <div class="roots">
        {#each roots as r, i (r.path)}
          <button class="root rise" style="--d:{i * 50}ms; --c:{r.color}" onclick={() => openRoot(r)}>
            {#if r.icon}<img src={r.icon} alt="" />{:else}<span class="letter">{r.letter}</span>{/if}
            <span class="rt"><b>{r.label}</b><small>{r.sub}</small></span>
            <Icon name="chevron" size={18} />
          </button>
        {/each}
        {#if app.engines.some((e) => e.locked)}
          <p class="note"><Icon name="info" size={14} /> El FNF oficial (Android/data) se maneja desde su motor: Android no deja explorar esa carpeta libremente.</p>
        {/if}
      </div>
    {:else if loading && !entries.length}
      {#each [0, 1, 2, 3, 4] as i}<div class="skel row-skel" style="animation-delay:{i * 70}ms"></div>{/each}
    {:else if error}
      <Empty compact icon="alert" title="No se pudo abrir" text={error} action={{ label: "Reintentar", run: load }} />
    {:else}
      {#if results && !results.length && !searching}
        <Empty compact icon="search" title="Nada con ese nombre" text="Prueba con otra parte del nombre." />
      {:else if !shownList().length}
        <Empty compact icon="folderOpen" title="Carpeta vacía" text={clip ? "Toca «Pegar aquí» para traer lo que elegiste." : "No hay nada aquí todavía."} />
      {/if}
      <div class="list">
        {#each shownList() as e, i (e.path)}
          {@const k = kindOf(e)}
          {@const on = picked.includes(e.path)}
          <div class="row" class:on style="--kc:{kindColor[k]}" in:fly={{ y: 8, duration: motion(220), delay: motion(Math.min(i, 12) * 18) }}>
            <button class="row-main" onclick={() => open(e)} use:longPress={() => (selecting ? toggle(e) : startSelect(e))}>
              {#if selecting}
                <span class="check" class:on>{#if on}<Icon name="check" size={14} stroke={3} />{/if}</span>
              {/if}
              <span class="ico"><Icon name={kindIcon[k]} size={20} /></span>
              <span class="nm">
                <b>{e.name}</b>
                <small>{results ? e.path.slice((cwd || "").length + 1) : fileSub(e)}</small>
              </span>
              {#if k === "dir"}<Icon name="chevron" size={16} />{/if}
            </button>
          </div>
        {/each}
      </div>
    {/if}
  </div>

  {#if clip && cwd && !selecting}
    <div class="clipbar" transition:fly={{ y: 60, duration: motion(260) }}>
      <span><Icon name={clip.copy ? "copy" : "move"} size={17} /> {clip.paths.length} para {clip.copy ? "copiar" : "mover"}</span>
      <button class="ghost" onclick={() => (clip = null)}>Cancelar</button>
      <button class="btn-main" onclick={paste} disabled={busy}>{busy ? "…" : "Pegar aquí"}</button>
    </div>
  {/if}

  {#if selecting}
    <div class="selbar" in:fly={{ y: -10, duration: motion(220) }}>
      <button onclick={exitSelect} aria-label="Salir"><Icon name="close" size={19} /></button>
      <b>{picked.length} elegido(s)</b>
      <button class="all" onclick={selectAll}><Icon name="checkAll" size={17} /> {picked.length === entries.length ? "Ninguno" : "Todos"}</button>
    </div>
    <div class="batch" in:fly={{ y: 80, duration: motion(280) }}>
      <div class="batch-scroll">
        <button onclick={() => toClip(true)}><Icon name="copy" size={19} /><span>Copiar</span></button>
        <button onclick={() => toClip(false)}><Icon name="move" size={19} /><span>Mover</span></button>
        <button onclick={askRename} disabled={picked.length !== 1}><Icon name="edit" size={19} /><span>Renombrar</span></button>
        <button onclick={() => (caseOpen = true)}><Icon name="tag" size={19} /><span>Aa / aa</span></button>
        {#if spriteable}<button class="spr" onclick={() => toSprite(pickedEntries)}><Icon name="wand" size={19} /><span>Spritesheet</span></button>{/if}
        <button class="del" onclick={trashPicked} disabled={busy}><Icon name="trash" size={19} /><span>Borrar</span></button>
      </div>
    </div>
  {/if}
</div>

<!-- Vista previa de imagen / audio / video -->
<Sheet open={Boolean(preview)} onClose={() => (preview = null)} title={preview?.entry.name}>
  {#if preview}
    {#if preview.kind === "img"}
      <div class="img-box"><img src={preview.url} alt="" /></div>
      <p class="sub">{preview.w ? `${preview.w}×${preview.h} px · ` : ""}{formatBytes(preview.entry.size)}{preview.w > 4096 || preview.h > 4096 ? " · más de 4096 px: puede fallar en gama baja" : ""}</p>
      <button class="btn btn-main full" onclick={() => { const p = preview; preview = null; toSprite(p.xml ? [p.entry, p.xml] : [p.entry]); }}>
        <Icon name="wand" size={17} /> {preview.xml ? "Abrir PNG + XML en Spritesheet Generator" : "Abrir en Spritesheet Generator"}
      </button>
    {:else if preview.kind === "audio"}
      <audio class="media" src={preview.url} controls></audio>
      <p class="sub">{formatBytes(preview.entry.size)}</p>
      {#if preview.entry.ext === "ogg"}
        <button class="btn ghost full" onclick={() => { const p = preview; preview = null; toSprite([p.entry]); }}><Icon name="compress" size={17} /> Comprimir en la página (Audio OGG)</button>
      {/if}
    {:else}
      <!-- svelte-ignore a11y_media_has_caption -->
      <video class="media" src={preview.url} controls playsinline></video>
      <p class="sub">{formatBytes(preview.entry.size)}</p>
    {/if}
  {/if}
</Sheet>

<!-- Renombrar -->
<Sheet open={Boolean(renameOf)} onClose={() => (renameOf = null)} title="Renombrar">
  <input class="field" bind:value={renameValue} onkeydown={(e) => e.key === "Enter" && doRename()} />
  <p class="sub">Si los scripts usan este nombre, cámbialo también ahí (o usa el revisor de mayúsculas del mod).</p>
  <div class="row2">
    <button class="btn ghost" onclick={() => (renameOf = null)}>Cancelar</button>
    <button class="btn btn-main" onclick={doRename}>Guardar</button>
  </div>
</Sheet>

<!-- Mayúsculas -->
<Sheet open={caseOpen} onClose={() => (caseOpen = false)} title="Mayúsculas y minúsculas" subtitle={`${picked.length} elemento(s). La extensión siempre queda en minúsculas (.png, .xml).`}>
  <div class="cases">
    {#each CASES as c}
      <button class="case" onclick={() => applyCase(c.id)} disabled={busy}>
        <b>{c.label}</b>
        <small>{c.sample}</small>
      </button>
    {/each}
  </div>
  <div class="tog">
    <Toggle icon="layers" label="También lo de adentro" hint="Si elegiste carpetas, cambia todos sus archivos y subcarpetas" checked={caseRecursive} onChange={(v) => (caseRecursive = v)} />
  </div>
</Sheet>

<!-- Nueva carpeta -->
<Sheet open={mkOpen} onClose={() => (mkOpen = false)} title="Nueva carpeta">
  <input class="field" bind:value={mkName} placeholder="Nombre" onkeydown={(e) => e.key === "Enter" && doMkdir()} />
  <button class="btn btn-main full" onclick={doMkdir} disabled={!mkName.trim()}>Crear</button>
</Sheet>

{#if editing}
  <CodeEditor path={editing} onClose={() => { editing = null; load(); }} />
{/if}

{#if sprite}
  <SpriteTool files={sprite.files} origin={sprite.origin} onClose={() => { sprite = null; load(); }} />
{/if}

<style>
  .panel {
    position: fixed;
    inset: 0;
    z-index: 12;
    background: var(--panel);
    display: flex;
    flex-direction: column;
    padding-top: var(--top);
    will-change: transform;
  }

  header {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 8px 16px 8px;
  }

  .titles {
    flex: 1;
    min-width: 0;
  }

  h2 {
    margin: 0;
    font-size: 1.3rem;
    font-weight: 900;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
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

  .round.on {
    color: var(--accent-3);
    border-color: var(--accent-3);
  }

  .crumbs {
    display: flex;
    align-items: center;
    gap: 2px;
    padding: 0 16px 8px;
    overflow-x: auto;
    scrollbar-width: none;
    color: var(--muted);
    flex: none;
  }

  .crumbs button {
    padding: 5px 9px;
    border-radius: 10px;
    font-size: 0.8rem;
    font-weight: 700;
    white-space: nowrap;
    color: var(--muted);
  }

  .crumbs button.last {
    color: var(--text);
    background: var(--card-strong);
  }

  .search {
    display: flex;
    align-items: center;
    gap: 8px;
    margin: 0 16px 8px;
    padding: 0 12px;
    border-radius: 14px;
    background: var(--card);
    border: 1px solid var(--line);
    color: var(--muted);
  }

  .search input {
    flex: 1;
    min-width: 0;
    padding: 11px 0;
    background: none;
    border: none;
    color: var(--text);
    outline: none;
  }

  .scroll {
    flex: 1;
    overflow-y: auto;
    padding: 4px 16px calc(var(--bottom) + 110px);
  }

  .roots {
    display: grid;
    gap: 10px;
  }

  .root {
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 12px;
    border-radius: 18px;
    text-align: left;
    background: linear-gradient(120deg, color-mix(in srgb, var(--c) 14%, transparent), var(--card));
    border: 1px solid color-mix(in srgb, var(--c) 30%, transparent);
  }

  .root img,
  .root .letter {
    width: 46px;
    height: 46px;
    border-radius: 14px;
    flex: none;
    object-fit: cover;
  }

  .root .letter {
    display: grid;
    place-items: center;
    font-weight: 900;
    color: #0b0912;
    background: var(--c);
  }

  .rt {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
  }

  .rt small,
  .note {
    color: var(--muted);
    font-size: 0.78rem;
  }

  .note {
    display: flex;
    gap: 6px;
    align-items: flex-start;
    margin: 4px 4px 0;
  }

  .list {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }

  .row {
    border-radius: 15px;
    background: var(--card);
    border: 1px solid transparent;
    content-visibility: auto;
    contain-intrinsic-size: auto 58px;
    transition: border-color 0.2s, background 0.2s;
  }

  .row.on {
    border-color: var(--accent);
    background: color-mix(in srgb, var(--accent) 12%, transparent);
  }

  .row-main {
    width: 100%;
    display: flex;
    align-items: center;
    gap: 11px;
    padding: 9px 12px;
    text-align: left;
    color: var(--muted);
  }

  .ico {
    width: 38px;
    height: 38px;
    flex: none;
    border-radius: 12px;
    display: grid;
    place-items: center;
    color: var(--kc);
    background: color-mix(in srgb, var(--kc) 14%, transparent);
  }

  .nm {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
  }

  .nm b {
    color: var(--text);
    font-size: 0.9rem;
    font-weight: 700;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .nm small {
    font-size: 0.72rem;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .check {
    width: 22px;
    height: 22px;
    flex: none;
    border-radius: 7px;
    border: 2px solid var(--muted);
    display: grid;
    place-items: center;
    color: #0b0912;
  }

  .check.on {
    background: var(--accent);
    border-color: var(--accent);
  }

  .row-skel {
    height: 56px;
    border-radius: 15px;
    margin-bottom: 6px;
  }

  .selbar {
    position: absolute;
    top: calc(var(--top) + 2px);
    left: 12px;
    right: 12px;
    z-index: 3;
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 8px 10px;
    border-radius: 16px;
    background: var(--surface);
    border: 1px solid var(--line);
    box-shadow: 0 10px 30px rgba(0, 0, 0, 0.4);
  }

  .selbar b {
    flex: 1;
  }

  .selbar button {
    display: flex;
    align-items: center;
    gap: 5px;
    padding: 7px 9px;
    border-radius: 11px;
    font-weight: 700;
    font-size: 0.82rem;
  }

  .selbar .all {
    background: var(--card-strong);
  }

  .batch,
  .clipbar {
    position: absolute;
    left: 12px;
    right: 12px;
    bottom: calc(var(--bottom) + 6px);
    z-index: 3;
    border-radius: 20px;
    background: var(--surface);
    border: 1px solid var(--line);
    box-shadow: 0 -10px 40px rgba(0, 0, 0, 0.45);
  }

  .batch-scroll {
    display: flex;
    gap: 4px;
    padding: 8px;
    overflow-x: auto;
    scrollbar-width: none;
  }

  .batch-scroll button {
    flex: 1 0 auto;
    min-width: 64px;
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 4px;
    padding: 9px 8px;
    border-radius: 14px;
    font-size: 0.7rem;
    font-weight: 700;
  }

  .batch-scroll button:disabled {
    opacity: 0.35;
  }

  .batch-scroll .del {
    color: var(--danger);
  }

  .batch-scroll .spr {
    color: var(--accent-3);
  }

  .clipbar {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 9px 9px 9px 14px;
  }

  .clipbar span {
    flex: 1;
    display: flex;
    align-items: center;
    gap: 7px;
    font-weight: 700;
    font-size: 0.86rem;
  }

  .clipbar button {
    padding: 10px 14px;
    border-radius: 13px;
    font-weight: 800;
  }

  .clipbar .ghost {
    color: var(--muted);
  }

  .img-box {
    border-radius: 16px;
    overflow: hidden;
    max-height: 52vh;
    display: grid;
    place-items: center;
    background:
      conic-gradient(rgba(255, 255, 255, 0.07) 25%, transparent 0 50%, rgba(255, 255, 255, 0.07) 0 75%, transparent 0) 0 0 / 18px 18px,
      #111;
  }

  .img-box img {
    max-width: 100%;
    max-height: 52vh;
    object-fit: contain;
  }

  .media {
    width: 100%;
    border-radius: 14px;
  }

  .sub {
    color: var(--muted);
    font-size: 0.8rem;
    margin: 8px 2px 12px;
  }

  .field {
    width: 100%;
    padding: 13px 14px;
    border-radius: 14px;
    border: 1px solid var(--line);
    background: var(--card);
    color: var(--text);
    outline: none;
    margin-bottom: 10px;
  }

  .btn {
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 8px;
    padding: 13px;
    border-radius: 15px;
    font-weight: 800;
  }

  .btn.full {
    width: 100%;
    margin-top: 6px;
  }

  .btn.ghost {
    background: var(--card-strong);
  }

  .row2 {
    display: flex;
    gap: 10px;
  }

  .row2 .btn {
    flex: 1;
  }

  .cases {
    display: grid;
    gap: 8px;
  }

  .case {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: 2px;
    padding: 13px 14px;
    border-radius: 15px;
    background: var(--card-strong);
    text-align: left;
  }

  .case small {
    color: var(--accent-3);
    font-family: ui-monospace, monospace;
    font-size: 0.78rem;
  }

  .tog {
    margin-top: 10px;
    border-radius: 16px;
    background: var(--card);
    overflow: hidden;
  }

  @media (min-width: 760px) {
    header,
    .crumbs,
    .scroll {
      padding-left: max(24px, calc((100vw - 900px) / 2));
      padding-right: max(24px, calc((100vw - 900px) / 2));
    }

    .batch,
    .clipbar,
    .selbar {
      left: 50%;
      right: auto;
      width: 640px;
      margin-left: -320px;
    }
  }
</style>
