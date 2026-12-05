<script>
  // Spritesheet Generator de LaloCF dentro de FunkVault.
  // La página viene incluida en la app (/sprites/…): se le pasan los archivos elegidos
  // y lo que "descarga" se guarda en FunkVault/Para editar/Resultados (y se puede aplicar al mod).
  import { onMount, untrack } from "svelte";
  import { fly, slide } from "svelte/transition";
  import { onBack } from "../lib/back.js";
  import { api, errorText, formatBytes, log } from "../lib/api.js";
  import { dirs, toast, motion } from "../lib/store.svelte.js";
  import { WEB } from "../lib/config.js";
  import { haptic } from "../lib/haptics.js";
  import Icon from "./Icon.svelte";
  import Loader from "./Loader.svelte";
  import Sheet from "./Sheet.svelte";

  /** files: [{ path, name, ext }] · origin: carpeta de donde salieron (para aplicar el resultado). */
  let { files = [], origin = "", onClose, tool: startTool = "" } = $props();

  const TOOLS = [
    { id: "optimizador", label: "Optimizador PNG + XML", hint: "Quita frames repetidos, reacomoda y achica", needs: ["png", "xml"], map: { modImage: "png", modXML: "xml", jsonUpdateUpload: "json" } },
    { id: "escaner", label: "Escáner de frames", hint: "Detecta los frames de un PNG sin XML", needs: ["png"], map: { imageInputScan: "png", jsonUpdateUpload: "json" } },
    { id: "compresor", label: "Compresor de imágenes", hint: "Baja el peso del PNG", needs: ["png"], map: { imgCompresorUpload: "png" } },
    { id: "atlas", label: "Animate Atlas → Sparrow", hint: "Animation.json + spritemaps (o .zip)", needs: ["json", "zip"], map: { atlasAllUpload: "*" } },
    { id: "gif_xml", label: "GIF desde PNG + XML", hint: "Para enseñar la animación", needs: ["png", "xml"], map: { gifPngUpload: "png", gifXmlUpload: "xml" } },
    { id: "audio", label: "Compresor de audio OGG", hint: "Canciones más ligeras (con BPM)", needs: ["ogg"], map: { audioUpload: "ogg*" } },
    { id: "astc_xml", label: "Optimizador ASTC + XML", hint: "Texturas ASTC para móviles", needs: ["astc", "xml"], map: { modAstc: "astc", modXML: "xml" } },
    { id: "png_to_astc", label: "PNG → ASTC", hint: "Convierte para gama baja", needs: ["png"], map: { pngFileInput: "png", xmlFileInput: "xml", jsonFileInput: "json" } },
    { id: "index", label: "Inicio de la página", hint: "Todas las herramientas", needs: [], map: {} },
  ];

  const exts = untrack(() => files.map((f) => f.ext));
  function score(t) {
    if (!t.needs.length) return 0;
    const hit = t.needs.filter((n) => exts.includes(n)).length;
    return hit === t.needs.length ? 10 + hit : hit;
  }
  const suggested = [...TOOLS].sort((a, b) => score(b) - score(a))[0];

  let tool = $state(untrack(() => TOOLS.find((t) => t.id === startTool) || (files.length ? suggested : TOOLS[TOOLS.length - 1])));
  let pickOpen = $state(false);
  let frame = $state(null);
  let local = $state(true); // la página viene dentro de la app
  let loading = $state(true);
  let fed = $state(false);
  let results = $state([]); // { name, path, size }
  let resultsOpen = $state(false);
  let applying = $state("");

  function close() {
    onClose?.();
  }
  $effect(() => onBack(() => (resultsOpen ? (resultsOpen = false) : pickOpen ? (pickOpen = false) : close())));

  let src = $derived(local ? `/sprites/${tool.id}.html` : `${WEB.spritesheet}${tool.id === "index" ? "" : tool.id + ".html"}`);

  onMount(async () => {
    try {
      const r = await fetch("/sprites/index.html", { method: "GET", cache: "no-store" });
      local = r.ok && (await r.text()).includes("<html");
    } catch {
      local = false;
    }
    if (!local) log("info", "Spritesheet Generator no viene en este APK; se abre la página en línea");
  });

  function pickTool(t) {
    haptic();
    tool = t;
    pickOpen = false;
    loading = true;
    fed = false;
  }

  // ---------- Pasar archivos a la página ----------
  const MIME = { png: "image/png", xml: "text/xml", json: "application/json", ogg: "audio/ogg", zip: "application/zip", astc: "application/octet-stream" };

  async function fileFor(w, f) {
    const b64 = await api.fsReadB64(f.path, 60_000_000);
    const bin = atob(b64);
    const bytes = new Uint8Array(bin.length);
    for (let i = 0; i < bin.length; i++) bytes[i] = bin.charCodeAt(i);
    // El File se crea con las clases de la página (si no, algunas revisiones fallan).
    return new w.File([bytes], f.name, { type: MIME[f.ext] || "application/octet-stream" });
  }

  async function feed(w, d) {
    if (!files.length || fed) return;
    fed = true;
    const used = new Set();
    let n = 0;
    for (const [id, want] of Object.entries(tool.map)) {
      const input = d.getElementById(id);
      if (!input) continue;
      let list;
      if (want === "*") list = files.filter((f) => ["json", "png", "zip"].includes(f.ext));
      else if (want.endsWith("*")) list = files.filter((f) => f.ext === want.slice(0, -1));
      else {
        const one = files.find((f) => f.ext === want && !used.has(f.path));
        list = one ? [one] : [];
      }
      if (!list.length) continue;
      try {
        const dt = new w.DataTransfer();
        for (const f of list) {
          dt.items.add(await fileFor(w, f));
          used.add(f.path);
        }
        input.files = dt.files;
        input.dispatchEvent(new w.Event("change", { bubbles: true }));
        n += list.length;
        // La imagen se procesa antes que el XML.
        await new Promise((r) => setTimeout(r, 700));
      } catch (e) {
        toast(`No pude pasar ${list[0].name}: ${errorText(e)}`, "error");
      }
    }
    if (n) toast(`${n} archivo(s) cargados en ${tool.label}`);
    else if (files.length) toast("Esta herramienta no usa esos archivos: elige otra arriba", "error");
  }

  // ---------- Atrapar lo que la página descarga ----------
  function toB64(buf) {
    const bytes = new Uint8Array(buf);
    let s = "";
    const step = 0x8000;
    for (let i = 0; i < bytes.length; i += step) s += String.fromCharCode.apply(null, bytes.subarray(i, i + step));
    return btoa(s);
  }

  async function capture(w, href, name, blob) {
    try {
      const b = blob || (await (await w.fetch(href)).blob());
      const buf = await b.arrayBuffer();
      const clean = String(name || "resultado").replace(/[\\/:*?"<>|]/g, "_");
      const path = `${dirs().toEdit}/Resultados/${clean}`;
      await api.fsWriteB64(path, toB64(buf));
      results = [{ name: clean, path, size: buf.byteLength, zip: /\.zip$/i.test(clean) }, ...results.filter((r) => r.path !== path)];
      haptic("confirm");
      toast(`Guardado: ${clean}`, "ok", { label: "Ver", run: () => (resultsOpen = true) });
    } catch (e) {
      toast("No se pudo guardar el resultado: " + errorText(e), "error");
    }
  }

  function hook() {
    loading = false;
    if (!local || !frame) return;
    let w;
    let d;
    try {
      w = frame.contentWindow;
      d = frame.contentDocument;
      if (!w || !d) return;
    } catch {
      return; // otra página (sin acceso)
    }
    const blobs = new Map();
    const create = w.URL.createObjectURL.bind(w.URL);
    w.URL.createObjectURL = (obj) => {
      const u = create(obj);
      if (obj && typeof obj.size === "number") blobs.set(u, obj);
      return u;
    };
    const click = w.HTMLAnchorElement.prototype.click;
    w.HTMLAnchorElement.prototype.click = function () {
      if (this.download && /^(blob:|data:)/.test(this.href)) {
        capture(w, this.href, this.download, blobs.get(this.href));
        return;
      }
      return click.call(this);
    };
    d.addEventListener(
      "click",
      (e) => {
        const a = e.target?.closest?.("a[download]");
        if (a && /^(blob:|data:)/.test(a.href)) {
          e.preventDefault();
          capture(w, a.href, a.download, blobs.get(a.href));
        }
      },
      true
    );
    // Los avisos de la página salen como avisos de FunkVault.
    w.alert = (m) => toast(String(m ?? "").replace(/^[\s\S]{0,4}?(✅|❌|⚠️)\s*/u, "").slice(0, 260), /❌/.test(String(m)) ? "error" : "ok");
    // Que no se registre el service worker dentro de la app.
    try {
      if (w.navigator.serviceWorker) w.navigator.serviceWorker.register = () => Promise.resolve();
    } catch {
      /* nada */
    }
    setTimeout(() => feed(w, d), 400);
  }

  // ---------- Resultados ----------
  async function applyZip(r) {
    if (!origin) return;
    applying = r.path;
    try {
      const stamp = new Date().toISOString().slice(0, 19).replace(/[:T]/g, "-");
      const done = await api.fsApplyZip(r.path, origin, `${dirs().backups}/Spritesheets/${stamp}`);
      haptic("confirm");
      toast(`${done.length} archivo(s) puestos en la carpeta (los anteriores en Respaldos/Spritesheets)`);
    } catch (e) {
      toast(errorText(e), "error");
    }
    applying = "";
  }

  async function copyTo(r) {
    if (!origin) return;
    applying = r.path;
    try {
      await api.fsTransfer([r.path], origin, true);
      toast(`Copiado a ${origin.split("/").pop()}`);
    } catch (e) {
      toast(errorText(e), "error");
    }
    applying = "";
  }
</script>

<div class="st" in:fly={{ y: 40, duration: motion(280) }}>
  <header>
    <button class="round" onclick={close} aria-label="Cerrar"><Icon name="back" size={22} stroke={2.2} /></button>
    <button class="tool" onclick={() => (pickOpen = true)}>
      <span class="t-ico"><Icon name="wand" size={17} /></span>
      <span class="t-txt"><b>{tool.label}</b><small>Spritesheet Generator · toca para cambiar</small></span>
      <Icon name="down" size={16} />
    </button>
    <button class="round res" onclick={() => (resultsOpen = true)} aria-label="Resultados">
      <Icon name="folderOpen" size={19} />
      {#if results.length}<i>{results.length}</i>{/if}
    </button>
  </header>

  {#if files.length}
    <div class="chips no-ptr">
      {#each files as f}<span class="chip">{f.name}</span>{/each}
    </div>
  {/if}

  {#if !local}
    <p class="warn"><Icon name="info" size={14} /> Esta versión abre la página en línea: ahí elige los archivos tú (están en su carpeta) y lo que bajes queda en Descargas del celular.</p>
  {/if}

  <div class="frame-box">
    {#key src}
      <iframe bind:this={frame} {src} title="Spritesheet Generator" onload={hook} allow="clipboard-read; clipboard-write"></iframe>
    {/key}
    {#if loading}<div class="loading"><Loader label="Abriendo la página…" /></div>{/if}
  </div>
</div>

<Sheet open={pickOpen} onClose={() => (pickOpen = false)} title="Herramientas de la página" subtitle={files.length ? `Para: ${files.map((f) => f.name).join(", ")}` : ""}>
  <div class="tools">
    {#each TOOLS as t}
      {@const s = score(t)}
      <button class="tl" class:on={tool.id === t.id} class:fit={files.length && s >= 10} onclick={() => pickTool(t)}>
        <b>{t.label}</b>
        <small>{t.hint}{files.length && s >= 10 ? " · sirve con tus archivos" : ""}</small>
      </button>
    {/each}
  </div>
</Sheet>

<Sheet open={resultsOpen} onClose={() => (resultsOpen = false)} title="Lo que guardó la página" subtitle="En FunkVault/Para editar/Resultados">
  {#each results as r (r.path)}
    <div class="res-row" transition:slide={{ duration: motion(200) }}>
      <Icon name={r.zip ? "archive" : "file"} size={19} />
      <span class="rr"><b>{r.name}</b><small>{formatBytes(r.size)}</small></span>
      {#if origin && r.zip}
        <button class="mini btn-main" onclick={() => applyZip(r)} disabled={applying === r.path}>{applying === r.path ? "…" : "Aplicar al mod"}</button>
      {:else if origin}
        <button class="mini" onclick={() => copyTo(r)} disabled={applying === r.path}>Copiar a la carpeta</button>
      {/if}
    </div>
  {:else}
    <p class="empty">Cuando la página descargue algo (el .zip optimizado, un XML, un GIF…), aparece aquí.</p>
  {/each}
  {#if origin && results.some((r) => r.zip)}
    <p class="empty">«Aplicar al mod» pone el PNG y el XML del .zip en {origin.split("/").pop()}; los que había se guardan en Respaldos/Spritesheets.</p>
  {/if}
</Sheet>

<style>
  .st {
    position: fixed;
    inset: 0;
    z-index: 22;
    display: flex;
    flex-direction: column;
    background: var(--panel);
    padding-top: var(--top);
  }

  header {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 6px 12px 8px;
  }

  .round {
    position: relative;
    width: 42px;
    height: 42px;
    flex: none;
    border-radius: 14px;
    display: grid;
    place-items: center;
    background: var(--card);
    border: 1px solid var(--line);
  }

  .res i {
    position: absolute;
    top: -4px;
    right: -4px;
    min-width: 18px;
    height: 18px;
    border-radius: 9px;
    font-style: normal;
    font-size: 0.66rem;
    font-weight: 900;
    display: grid;
    place-items: center;
    color: #0b0912;
    background: var(--accent-3);
  }

  .tool {
    flex: 1;
    min-width: 0;
    display: flex;
    align-items: center;
    gap: 9px;
    padding: 6px 10px 6px 6px;
    border-radius: 15px;
    text-align: left;
    background: linear-gradient(120deg, color-mix(in srgb, var(--accent-3) 18%, transparent), var(--card));
    border: 1px solid color-mix(in srgb, var(--accent-3) 35%, transparent);
  }

  .t-ico {
    width: 32px;
    height: 32px;
    flex: none;
    border-radius: 10px;
    display: grid;
    place-items: center;
    color: #0b0912;
    background: var(--accent-3);
  }

  .t-txt {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
  }

  .t-txt b {
    font-size: 0.88rem;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .t-txt small {
    font-size: 0.68rem;
    color: var(--muted);
  }

  .chips {
    display: flex;
    gap: 6px;
    padding: 0 12px 8px;
    overflow-x: auto;
    scrollbar-width: none;
    flex: none;
  }

  .chip {
    padding: 4px 10px;
    border-radius: 99px;
    font-size: 0.72rem;
    font-weight: 700;
    white-space: nowrap;
    background: var(--card-strong);
    color: var(--muted);
  }

  .warn {
    display: flex;
    gap: 6px;
    margin: 0 12px 8px;
    font-size: 0.76rem;
    color: #fde68a;
  }

  .frame-box {
    position: relative;
    flex: 1;
    min-height: 0;
    margin: 0 8px calc(var(--bottom) + 4px);
    border-radius: 16px;
    overflow: hidden;
    border: 1px solid var(--line);
    background: #0b0a12;
  }

  iframe {
    width: 100%;
    height: 100%;
    border: none;
    display: block;
    background: #0b0a12;
  }

  .loading {
    position: absolute;
    inset: 0;
    display: grid;
    place-items: center;
    background: var(--panel);
  }

  .tools {
    display: grid;
    gap: 7px;
  }

  .tl {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: 2px;
    padding: 12px 14px;
    border-radius: 15px;
    text-align: left;
    background: var(--card);
    border: 1px solid transparent;
  }

  .tl small {
    color: var(--muted);
    font-size: 0.76rem;
  }

  .tl.fit {
    border-color: color-mix(in srgb, var(--accent-3) 45%, transparent);
  }

  .tl.on {
    background: color-mix(in srgb, var(--accent-3) 16%, transparent);
    border-color: var(--accent-3);
  }

  .res-row {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 10px 4px;
    border-bottom: 1px solid var(--line);
  }

  .rr {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
  }

  .rr b {
    font-size: 0.86rem;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .rr small,
  .empty {
    color: var(--muted);
    font-size: 0.78rem;
  }

  .mini {
    padding: 8px 11px;
    border-radius: 11px;
    font-size: 0.76rem;
    font-weight: 800;
    background: var(--card-strong);
    white-space: nowrap;
  }
</style>
