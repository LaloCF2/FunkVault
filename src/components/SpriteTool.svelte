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
  import { TOOLS, toolScore, toolsFor, matchSource, altName } from "../lib/spritetools.svelte.js";

  /** files: [{ path, name, ext }] (pueden ser de varias carpetas) · origin: carpeta principal. */
  let { files = [], origin = "", onClose, tool: startTool = "" } = $props();

  const exts = untrack(() => files.map((f) => f.ext));
  const score = (t) => toolScore(t, exts);
  const suggested = toolsFor(untrack(() => files))[0];

  let tool = $state(untrack(() => TOOLS.find((t) => t.id === startTool) || (files.length ? suggested : TOOLS[TOOLS.length - 1])));
  let pickOpen = $state(false);
  let frame = $state(null);
  let local = $state(true); // la página viene dentro de la app
  let loading = $state(true);
  // La página en la que está el usuario (puede cambiarla con los botones de la propia página).
  let page = $state(untrack(() => tool));
  let results = $state([]); // { name, path, size }
  let resultsOpen = $state(false);

  function close() {
    onClose?.();
  }
  $effect(() => onBack(() => (importOf ? (importOf = null) : resultsOpen ? (resultsOpen = false) : pickOpen ? (pickOpen = false) : close())));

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
    pickOpen = false;
    if (t.id === page.id) return;
    const same = t.id === tool.id; // la dirección del marco no cambia: hay que recargarlo a mano
    tool = t;
    page = t;
    loading = true;
    if (same && frame) {
      try {
        frame.contentWindow.location.replace(new URL(src, location.href).href);
      } catch {
        frame.src = src;
      }
    }
  }

  // ---------- Pasar archivos a la página ----------
  const MIME = { png: "image/png", xml: "text/xml", json: "application/json", ogg: "audio/ogg", zip: "application/zip", astc: "application/octet-stream" };

  // Pasos del trabajo, para que se vea qué está haciendo (y no parezca trabado).
  let work = $state(null); // { text, pct } mientras pasa archivos o guarda
  let failed = $state(null); // { tool, why, tips } si la página no cargó bien
  let retried = false;

  const BIG_PX = 4096 * 4096; // de aquí para arriba ya es pesada para el celular
  const HUGE_PX = 8192 * 8192; // de aquí para arriba el navegador del celular casi seguro no la dibuja

  /** Revisa el archivo leyendo solo su principio y su final (sin dibujarlo). */
  async function inspect(blob, f) {
    const head = new Uint8Array(await blob.slice(0, 64).arrayBuffer());
    const info = { ok: true, why: "", warn: "" };
    if (f.ext === "png") {
      const sig = [0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a];
      if (!sig.every((b, i) => head[i] === b)) return { ok: false, why: `${f.name} no es un PNG de verdad (puede venir dañado o ser otro formato con .png)` };
      const v = new DataView(head.buffer);
      info.w = v.getUint32(16);
      info.h = v.getUint32(20);
      const tail = new Uint8Array(await blob.slice(Math.max(0, blob.size - 12)).arrayBuffer());
      if (String.fromCharCode(...tail.slice(4, 8)) !== "IEND") return { ok: false, why: `${f.name} está incompleto (se cortó al copiarlo o descargarlo)` };
      const px = info.w * info.h;
      if (px > HUGE_PX) info.warn = `${f.name} mide ${info.w} × ${info.h}: es enorme para el celular y puede salir vacía. Si falla, pártela o bájale tamaño.`;
      else if (px > BIG_PX) info.warn = `${f.name} mide ${info.w} × ${info.h} (${formatBytes(blob.size)}): es pesada, dale unos segundos.`;
    } else if (f.ext === "xml") {
      const t = new TextDecoder().decode(head).replace(/^\uFEFF/, "").trimStart();
      if (!t.startsWith("<")) return { ok: false, why: `${f.name} no parece un XML (no empieza con <)` };
    } else if (f.ext === "json") {
      const t = new TextDecoder().decode(head).replace(/^\uFEFF/, "").trimStart();
      if (!t.startsWith("{") && !t.startsWith("[")) return { ok: false, why: `${f.name} no parece un JSON` };
    }
    return info;
  }

  /** Lee el archivo y lo deja como File de la página. Primero directo (el navegador lo lee sin
   *  pasar por JavaScript); si falla, por pedazos de 4 MB. Siempre revisa que llegó completo. */
  async function fileFor(w, f) {
    let blob = null;
    let total = f.size || 0;
    const url = api.fileUrl(f.path);
    if (url) {
      try {
        const r = await w.fetch(url);
        if (r.ok) blob = await r.blob();
        if (blob && total && blob.size !== total) {
          log("warn", `Spritesheet: ${f.name} llegó con ${blob.size} de ${total} bytes por la vía directa`);
          blob = null;
        }
      } catch (e) {
        log("warn", `Spritesheet: vía directa no disponible (${errorText(e)}), uso pedazos`);
        blob = null;
      }
    }
    if (!blob) {
      const STEP = 4 * 1048576;
      const parts = [];
      let off = 0;
      do {
        const [b64, size] = await api.fsReadB64Range(f.path, off, STEP);
        total = size;
        if (!b64) break;
        const bin = atob(b64);
        const u = new Uint8Array(bin.length);
        for (let i = 0; i < bin.length; i++) u[i] = bin.charCodeAt(i);
        parts.push(u);
        off += u.length;
        work = { text: `Pasando ${f.name}…`, pct: total ? off / total : null };
      } while (off < total);
      blob = new w.Blob(parts);
      if (blob.size !== total) throw new Error(`${f.name} no se leyó completo (${formatBytes(blob.size)} de ${formatBytes(total)})`);
    }
    const info = await inspect(blob, f);
    if (!info.ok) throw new Error(info.why);
    if (info.warn) toast(info.warn, "info");
    log("info", `Spritesheet: ${f.name} listo (${formatBytes(blob.size)}${info.w ? `, ${info.w}×${info.h}` : ""})`);
    // El File se crea con las clases de la página (si no, algunas revisiones fallan).
    return Object.assign(new w.File([blob], f.name, { type: MIME[f.ext] || "application/octet-stream" }), { __fvInfo: info });
  }

  /** Qué herramienta es la página que se acaba de abrir en el marco. */
  function pageOf(w) {
    try {
      const name = (w.location.pathname.split("/").pop() || "").replace(/\.html$/i, "");
      const id = name || "index";
      return TOOLS.find((t) => t.id === id) || { id, label: "Otra herramienta de la página", needs: [], map: {} };
    } catch {
      return null;
    }
  }

  // Cómo saber que cada herramienta ya tiene la imagen cargada (variables de la propia página).
  const READY = {
    compresor: "typeof compAnalysis!=='undefined'&&compAnalysis?(typeof compRecommended!=='undefined'&&compRecommended&&compRecommended.colors||2):0",
    optimizador: "typeof imgOriginal!=='undefined'&&imgOriginal&&imgOriginal.naturalWidth>0&&typeof spritesDetectados!=='undefined'&&spritesDetectados.length>0?2:0",
    escaner: "typeof imgOriginal!=='undefined'&&imgOriginal&&imgOriginal.naturalWidth>0?2:0",
  };
  // ¿La imagen quedó dibujada o salió vacía? (el celular sin memoria la deja transparente)
  const BLANK = "(function(){try{var i=typeof imgOriginal!=='undefined'?imgOriginal:null;if(!i||!i.naturalWidth)return 0;var c=document.createElement('canvas');c.width=48;c.height=48;var x=c.getContext('2d');x.drawImage(i,0,0,48,48);var d=x.getImageData(0,0,48,48).data;for(var k=3;k<d.length;k+=4)if(d[k]>0)return 0;return 1}catch(e){return 0}})()";

  /** Espera a que la página termine de cargar lo que se le pasó y revisa que quedó bien. */
  async function verify(w, t, big) {
    const test = READY[t.id];
    if (!test) return { ok: true };
    const limit = Date.now() + (big ? 45000 : 20000);
    let alerts = 0;
    while (Date.now() < limit) {
      await new Promise((r) => setTimeout(r, 400));
      if (w.closed || frame?.contentWindow !== w) return { ok: true }; // ya cambió de página
      if (w.__fvAlerts > alerts) return { ok: false, why: w.__fvLastAlert || "La página no pudo abrir el archivo" };
      let v = 0;
      try {
        v = w.eval(test);
      } catch {
        v = 0;
      }
      if (v === 1 && big) return { ok: false, why: "La imagen salió vacía (de 1 color): el celular no tuvo memoria para dibujarla completa" };
      if (v > 0) {
        try {
          if (w.eval(BLANK) === 1) return { ok: false, why: "La imagen salió transparente: el celular no tuvo memoria para dibujarla completa" };
        } catch {
          /* nada */
        }
        return { ok: true };
      }
      alerts = w.__fvAlerts || 0;
    }
    return { ok: false, why: "La página se tardó demasiado y no terminó de cargar la imagen" };
  }

  // Cada página que se abre (aunque sea desde los botones de la propia página) recibe los archivos.
  async function feed(w, d, t) {
    if (!files.length || w.__fvFed) return;
    w.__fvFed = true;
    // Al abrir una sesión del historial de la página no se le pasan los archivos encima.
    // (la página quita el ?loadSession= de la dirección al abrir; la de la navegación lo conserva)
    let first = w.location.href;
    try {
      first = w.performance.getEntriesByType("navigation")[0]?.name || first;
    } catch {
      /* nada */
    }
    if (/[?&]loadSession=/.test(first)) return;
    if (!Object.keys(t.map).length) return;
    failed = null;
    const used = new Set();
    let n = 0;
    let big = false;
    for (const [id, want] of Object.entries(t.map)) {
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
          work = { text: `Revisando ${f.name}…`, pct: null };
          const file = await fileFor(w, f);
          if (file.__fvInfo?.w * file.__fvInfo?.h > BIG_PX || file.size > 6 * 1048576) big = true;
          dt.items.add(file);
          used.add(f.path);
        }
        if (frame?.contentWindow !== w) return; // cambió de página mientras leía
        if (big) pauseHistory(w);
        work = { text: `Cargando en ${t.label}…`, pct: null };
        input.files = dt.files;
        input.dispatchEvent(new w.Event("change", { bubbles: true }));
        n += list.length;
        // La imagen se procesa antes que el XML (las grandes tardan más).
        await new Promise((r) => setTimeout(r, big ? 1500 : 700));
      } catch (e) {
        work = null;
        failed = { tool: t, why: errorText(e) };
        log("error", `Spritesheet: ${errorText(e)}`);
        return;
      }
    }
    if (!n) {
      work = null;
      toast("Esta herramienta no usa esos archivos: elige otra arriba", "error");
      return;
    }
    work = { text: big ? "La página está procesando la imagen (es pesada, dale tiempo)…" : "Revisando que cargó bien…", pct: null };
    const res = await verify(w, t, big);
    work = null;
    if (res.ok) {
      retried = false;
      toast(`${n} archivo(s) cargados bien en ${t.label}`);
      return;
    }
    log("error", `Spritesheet (${t.label}): ${res.why}`);
    // Un reintento solo, con la página limpia (así suelta la memoria del intento anterior).
    if (!retried) {
      retried = true;
      toast("No cargó bien a la primera: lo intento otra vez con la página limpia…", "info");
      reloadPage();
      return;
    }
    failed = { tool: t, why: res.why };
  }

  /** Con imágenes pesadas, el historial de la página (que decodifica la imagen completa para su
   *  miniatura y guarda una copia) se pausa en esta pestaña: así no se dobla la memoria al cargar. */
  function pauseHistory(w) {
    try {
      w.eval("typeof HistoryDB!=='undefined'&&!HistoryDB.__fv&&(Object.defineProperty(HistoryDB,'db',{get:function(){return null},set:function(){},configurable:true}),HistoryDB.__fv=1)");
      log("info", "Spritesheet: imagen pesada, historial de la página en pausa en esta pestaña");
    } catch {
      /* nada */
    }
  }

  function reloadPage() {
    loading = true;
    try {
      frame.contentWindow.location.reload();
    } catch {
      frame.src = src;
    }
  }

  function retryFeed() {
    failed = null;
    retried = true;
    reloadPage();
  }

  // ---------- Atrapar lo que la página descarga ----------
  async function capture(w, href, name, blob) {
    try {
      const b = blob || (await (await w.fetch(href)).blob());
      const clean = String(name || "resultado").replace(/[\\/:*?"<>|]/g, "_");
      const path = `${dirs().toEdit}/Resultados/${clean}`;
      work = { text: `Guardando ${clean}…`, pct: 0 };
      await api.fsWriteBlob(path, b, (pct) => (work = { text: `Guardando ${clean}…`, pct }));
      work = null;
      const r = { name: clean, path, size: b.size, zip: /\.zip$/i.test(clean), done: false };
      results = [r, ...results.filter((x) => x.path !== path)];
      haptic("confirm");
      // Si vino de archivos del explorador, se ofrece ponerlo de una vez donde estaban.
      if (files.length) openImport(r);
      else toast(`Guardado: ${clean}`, "ok", { label: "Ver", run: () => (resultsOpen = true) });
    } catch (e) {
      work = null;
      log("error", `Spritesheet: no se guardó ${name}: ${errorText(e)}`);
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
    // Lo que la página suelta también se suelta aquí (si no, cada imagen se queda en memoria).
    const revoke = w.URL.revokeObjectURL.bind(w.URL);
    w.URL.revokeObjectURL = (u) => {
      blobs.delete(u);
      return revoke(u);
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
    w.__fvAlerts = 0;
    w.alert = (m) => {
      w.__fvAlerts++;
      w.__fvLastAlert = String(m ?? "").replace(/^[\s\S]{0,4}?(✅|❌|⚠️)\s*/u, "").slice(0, 260);
      log(/❌/.test(String(m)) ? "error" : "info", `Spritesheet (página): ${w.__fvLastAlert}`);
      return showAlert(m);
    };
    const showAlert = (m) => toast(String(m ?? "").replace(/^[\s\S]{0,4}?(✅|❌|⚠️)\s*/u, "").slice(0, 260), /❌/.test(String(m)) ? "error" : "ok");
    // Que no se registre el service worker dentro de la app.
    try {
      if (w.navigator.serviceWorker) w.navigator.serviceWorker.register = () => Promise.resolve();
    } catch {
      /* nada */
    }
    const now = pageOf(w);
    if (now) page = now;
    const t = page;
    setTimeout(() => feed(w, d, t), 400);
  }

  // ---------- Importar: reemplazar el original o guardar al lado con otro nombre ----------
  let importOf = $state(null); // { result, rows: [{ entry, name, ext, src, mode, newName, folder }] }
  let importing = $state(false);
  const folderOf = (p) => p.split("/").slice(0, -1).join("/");
  const shortFolder = (p) => p.split("/").slice(-2).join("/");

  async function openImport(r) {
    let items = [{ name: r.name, entry: "" }];
    if (r.zip) {
      try {
        items = (await api.fsZipList(r.path))
          .filter((i) => !/informe_optimizacion\.txt$/i.test(i.name) && !/\.(txt|md)$/i.test(i.name))
          .map((i) => ({ name: i.name.split("/").pop(), entry: i.name }));
      } catch (e) {
        toast(errorText(e), "error");
        return;
      }
    }
    const used = new Set();
    const rows = items.map((it) => {
      const src = matchSource(it.name, files.filter((f) => !used.has(f.path)));
      if (src) used.add(src.path);
      const ext = (it.name.split(".").pop() || "").toLowerCase();
      const folder = src ? folderOf(src.path) : origin || (files[0] ? folderOf(files[0].path) : "");
      return { ...it, ext, src, mode: src ? "replace" : folder ? "rename" : "skip", newName: src ? altName(src.name) : it.name, folder };
    });
    importOf = { result: r, rows };
  }

  async function doImport() {
    const imp = importOf;
    if (!imp) return;
    importing = true;
    const stamp = new Date().toISOString().slice(0, 19).replace(/[:T]/g, "-");
    const backup = `${dirs().backups}/Spritesheets/${stamp}`;
    let ok = 0;
    for (const row of imp.rows) {
      if (row.mode === "skip") continue;
      const name = row.newName.trim().replace(/[\\/:*?"<>|]/g, "_");
      const dest = row.mode === "replace" && row.src ? row.src.path : `${row.folder}/${name}`;
      if (!name && row.mode !== "replace") continue;
      try {
        await api.fsPlace(imp.result.path, row.entry, dest, backup);
        ok++;
      } catch (e) {
        toast(`${row.name}: ${errorText(e)}`, "error");
      }
    }
    importing = false;
    if (ok) {
      imp.result.done = true;
      results = [...results];
      haptic("confirm");
      const replaced = imp.rows.some((r) => r.mode === "replace");
      toast(`${ok} archivo(s) importados${replaced ? " (los originales en Respaldos/Spritesheets)" : ""}`);
    }
    importOf = null;
  }

  // ---------- Resultados ----------
</script>

<div class="st" in:fly={{ y: 40, duration: motion(280) }}>
  <header>
    <button class="round" onclick={close} aria-label="Cerrar"><Icon name="back" size={22} stroke={2.2} /></button>
    <button class="tool" onclick={() => (pickOpen = true)}>
      <span class="t-ico"><Icon name="wand" size={17} /></span>
      <span class="t-txt"><b>{page.label}</b><small>Spritesheet Generator · toca para cambiar</small></span>
      <Icon name="down" size={16} />
    </button>
    <button class="round res" onclick={() => (resultsOpen = true)} aria-label="Resultados">
      <Icon name="folderOpen" size={19} />
      {#if results.length}<i>{results.length}</i>{/if}
    </button>
  </header>

  {#if files.length}
    <div class="chips no-ptr">
      {#each files as f}<span class="chip" title={f.path}>{f.name}</span>{/each}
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
    {#if work && !loading}
      <div class="work" transition:fly={{ y: 16, duration: motion(220) }}>
        <Loader size={6} />
        <span>{work.text}</span>
        {#if work.pct != null}<i class="bar"><b style="width:{Math.round(work.pct * 100)}%"></b></i>{/if}
      </div>
    {/if}
  </div>
</div>

<Sheet open={Boolean(failed)} onClose={() => (failed = null)} title="No se cargó bien">
  {#if failed}
    <p class="why"><Icon name="alert" size={16} /> {failed.why}</p>
    <ul class="tips">
      <li>Cierra otras apps pesadas y vuelve a intentar: la página necesita memoria para dibujar la imagen.</li>
      <li>Si la imagen pasa de 4096 × 4096, pártela en dos spritesheets o bájale tamaño en <b>Redimensionar</b>.</li>
      <li>Si dice que está dañada o incompleta, vuelve a sacarla del mod original.</li>
    </ul>
    <div class="fail-row">
      <button class="ghost" onclick={() => (failed = null)}>Cerrar</button>
      <button class="go" onclick={retryFeed}><Icon name="refresh" size={16} /> Reintentar</button>
    </div>
  {/if}
</Sheet>

<Sheet open={pickOpen} onClose={() => (pickOpen = false)} title="Herramientas de la página" subtitle={files.length ? `Para: ${files.map((f) => f.name).join(", ")}` : ""}>
  <div class="tools">
    {#each TOOLS as t}
      {@const s = score(t)}
      <button class="tl" class:on={page.id === t.id} class:fit={files.length && s >= 10} onclick={() => pickTool(t)}>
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
      {#if files.length || origin}
        <button class="mini" class:btn-main={!r.done} onclick={() => { resultsOpen = false; openImport(r); }}>{r.done ? "Importado" : "Importar"}</button>
      {/if}
    </div>
  {:else}
    <p class="empty">Cuando la página descargue algo (el .zip optimizado, un XML, un GIF…), aparece aquí.</p>
  {/each}
  {#if (files.length || origin) && results.length}
    <p class="empty">«Importar» pone cada archivo donde estaba el original (o al lado con otro nombre). Lo que se reemplaza se guarda en Respaldos/Spritesheets.</p>
  {/if}
</Sheet>

<Sheet open={Boolean(importOf)} onClose={() => !importing && (importOf = null)} title="Importar resultado" subtitle={importOf ? `${importOf.result.name} · elige qué hacer con cada archivo` : ""}>
  {#if importOf}
    <div class="imp">
      {#each importOf.rows as row, i (row.entry + row.name + i)}
        <div class="imp-row" class:off={row.mode === "skip"} in:fly={{ y: 10, duration: motion(220), delay: motion(i * 40) }}>
          <div class="imp-top">
            <span class="ext e-{row.ext}">{row.ext.toUpperCase()}</span>
            <span class="imp-n"><b>{row.name}</b><small>{row.src ? `Original: ${row.src.name} · ${shortFolder(row.folder)}` : row.folder ? `Sin original · ${shortFolder(row.folder)}` : "No sé dónde va"}</small></span>
          </div>
          <div class="imp-seg">
            {#if row.src}<button class:on={row.mode === "replace"} onclick={() => { haptic(); row.mode = "replace"; }}>Reemplazar</button>{/if}
            {#if row.folder}<button class:on={row.mode === "rename"} onclick={() => { haptic(); row.mode = "rename"; }}>{row.src ? "Con otro nombre" : "Guardar ahí"}</button>{/if}
            <button class:on={row.mode === "skip"} onclick={() => { haptic(); row.mode = "skip"; }}>No</button>
          </div>
          {#if row.mode === "rename"}
            <input class="field small-field" bind:value={row.newName} transition:slide={{ duration: motion(180) }} />
          {/if}
        </div>
      {/each}
    </div>
    <button class="btn-main imp-go" onclick={doImport} disabled={importing || importOf.rows.every((r) => r.mode === "skip")}>
      {#if importing}<Loader size={5} color="#fff" />{:else}<Icon name="download" size={17} /> Importar {importOf.rows.filter((r) => r.mode !== "skip").length}{/if}
    </button>
    <p class="empty">También queda una copia en FunkVault/Para editar/Resultados.</p>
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

  /* Aviso de lo que está haciendo (encima de la página, abajo) */
  .work {
    position: absolute;
    left: 12px;
    right: 12px;
    bottom: 12px;
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 10px;
    padding: 12px 14px;
    border-radius: 16px;
    background: color-mix(in srgb, var(--panel) 92%, transparent);
    border: 1px solid var(--line);
    box-shadow: 0 12px 30px rgba(0, 0, 0, 0.45);
    font-size: 0.86rem;
    font-weight: 600;
  }

  .work span {
    flex: 1;
    min-width: 0;
  }

  .work .bar {
    flex-basis: 100%;
    height: 5px;
    border-radius: 9px;
    background: var(--card-strong);
    overflow: hidden;
  }

  .work .bar b {
    display: block;
    height: 100%;
    border-radius: 9px;
    background: linear-gradient(90deg, var(--accent), var(--accent-3));
    transition: width 0.25s ease;
  }

  .why {
    display: flex;
    gap: 8px;
    align-items: flex-start;
    padding: 12px;
    border-radius: 14px;
    color: #ffb3c0;
    background: rgba(255, 107, 129, 0.1);
    font-size: 0.9rem;
    line-height: 1.45;
  }

  .tips {
    margin: 12px 0;
    padding-left: 18px;
    color: var(--muted);
    font-size: 0.84rem;
    line-height: 1.5;
  }

  .fail-row {
    display: flex;
    gap: 8px;
  }

  .fail-row button {
    flex: 1;
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 6px;
    padding: 12px;
    border-radius: 14px;
    font-weight: 700;
  }

  .fail-row .ghost {
    background: var(--card);
    color: var(--text);
    border: 1px solid var(--line);
  }

  .fail-row .go {
    color: #0b0912;
    background: linear-gradient(120deg, var(--accent), var(--accent-3));
    border: 0;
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

  .imp {
    display: grid;
    gap: 10px;
    margin-bottom: 12px;
  }

  .imp-row {
    padding: 11px;
    border-radius: 16px;
    background: rgba(255, 255, 255, 0.045);
    border: 1px solid var(--line);
    transition: opacity 0.25s;
  }

  .imp-row.off {
    opacity: 0.5;
  }

  .imp-top {
    display: flex;
    align-items: center;
    gap: 10px;
  }

  .ext {
    flex: none;
    min-width: 44px;
    padding: 5px 6px;
    border-radius: 9px;
    text-align: center;
    font-size: 0.68rem;
    font-weight: 900;
    color: #0b0912;
    background: #a49dbf;
  }

  .e-png {
    background: #ff5fb0;
  }

  .e-xml {
    background: #2ee6ff;
  }

  .e-json {
    background: #facc15;
  }

  .e-ogg {
    background: #4ade80;
  }

  .imp-n {
    min-width: 0;
    display: grid;
  }

  .imp-n b,
  .imp-n small {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .imp-n small {
    color: var(--muted);
    font-size: 0.72rem;
  }

  .imp-seg {
    display: flex;
    gap: 4px;
    margin-top: 9px;
    padding: 3px;
    border-radius: 12px;
    background: rgba(255, 255, 255, 0.06);
  }

  .imp-seg button {
    flex: 1;
    padding: 8px 4px;
    border-radius: 9px;
    font-size: 0.76rem;
    font-weight: 800;
    color: var(--muted);
    transition:
      background 0.25s,
      color 0.25s;
  }

  .imp-seg button.on {
    color: #0b0912;
    background: var(--accent-3);
  }

  .imp-go {
    width: 100%;
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 8px;
    padding: 14px;
    border-radius: 16px;
    font-weight: 800;
  }

  .small-field {
    width: 100%;
    box-sizing: border-box;
    margin-top: 8px;
    padding: 10px 12px;
    font-size: 0.86rem;
  }
</style>
