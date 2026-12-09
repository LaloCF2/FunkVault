<script>
  // Editor de código sencillo y rápido: números de línea, buscar/reemplazar, ir a línea,
  // teclas que faltan en el teclado del celular y revisión de JSON antes de guardar.
  import { onMount, tick } from "svelte";
  import { fly, slide } from "svelte/transition";
  import { onBack } from "../lib/back.js";
  import { api, errorText } from "../lib/api.js";
  import { dirs, toast, motion, app, engineInfo } from "../lib/store.svelte.js";
  import { suggest, checkScript, applyFixes, scriptLang } from "../lib/codeintel.js";
  import { templatesFor } from "../lib/templates.js";
  import { buildScript, EXAMPLES } from "../lib/assistant.js";
  import LuaPreview from "./LuaPreview.svelte";
  import { haptic } from "../lib/haptics.js";
  import Icon from "./Icon.svelte";
  import Loader from "./Loader.svelte";
  import Sheet from "./Sheet.svelte";
  import { highlight, langOf } from "../lib/highlight.js";
  import { load as loadKey, save as saveKey } from "../lib/api.js";

  let { path, onClose } = $props();

  let name = $derived(path.split("/").pop());
  let ext = $derived((name.split(".").pop() || "").toLowerCase());
  let text = $state("");
  let original = $state("");
  let loading = $state(true);
  let saving = $state(false);
  let ta = $state(null);
  let gutter = $state(null);
  let font = $state(13);
  let wrap = $state(false);
  let askLeave = $state(false);
  let dirty = $derived(text !== original);
  let lines = $derived(text.split("\n").length);
  let cursorLine = $state(1);

  // ---------- Colores ----------
  let colors = $state(loadKey("edColors", true));
  let hlEl = $state(null);
  let lang = $derived(langOf(ext));
  let html = $state("");
  let stale = $state(false); // mientras escribes en archivos grandes, el texto se ve normal
  let hlTimer;
  const HL_MAX = 400_000;
  let hlOn = $derived(colors && Boolean(lang) && text.length <= HL_MAX);

  $effect(() => {
    const t = text;
    if (!hlOn) return;
    clearTimeout(hlTimer);
    if (t.length < 40_000) {
      html = highlight(t, lang) || "";
      stale = false;
    } else {
      stale = true;
      hlTimer = setTimeout(() => {
        html = highlight(t, lang) || "";
        stale = false;
        syncScroll();
      }, 220);
    }
  });

  function toggleColors() {
    haptic();
    colors = !colors;
    saveKey("edColors", colors);
  }

  function close() {
    if (dirty) {
      askLeave = true;
      return;
    }
    onClose?.();
  }
  $effect(() => onBack(close));

  onMount(async () => {
    try {
      text = await api.fsReadText(path);
      original = text;
    } catch (e) {
      toast(errorText(e), "error");
      onClose?.();
    }
    loading = false;
  });

  function syncScroll() {
    if (gutter && ta) gutter.scrollTop = ta.scrollTop;
    if (hlEl && ta) {
      hlEl.scrollTop = ta.scrollTop;
      hlEl.scrollLeft = ta.scrollLeft;
    }
  }

  function updateCursor() {
    if (!ta) return;
    cursorLine = text.slice(0, ta.selectionStart).split("\n").length;
  }

  /** Revisa JSON antes de guardar (los demás formatos se guardan tal cual). */
  function jsonProblem() {
    if (ext !== "json") return "";
    try {
      JSON.parse(text);
      return "";
    } catch (e) {
      const m = String(e.message).match(/position (\d+)/);
      const line = m ? text.slice(0, Number(m[1])).split("\n").length : 0;
      return line ? `El JSON tiene un error cerca de la línea ${line}` : "El JSON tiene un error";
    }
  }

  async function save(force = false) {
    const problem = jsonProblem();
    if (problem && !force) {
      toast(problem + ". Toca de nuevo «Guardar» para guardarlo así.", "error");
      forceNext = true;
      return;
    }
    saving = true;
    try {
      await api.fsWriteText(path, text, `${dirs().backups}/Editados`);
      original = text;
      forceNext = false;
      haptic("confirm");
      toast("Guardado (el anterior quedó en Respaldos/Editados)");
    } catch (e) {
      toast(errorText(e), "error");
    }
    saving = false;
  }
  let forceNext = false;

  // ---------- Teclas rápidas ----------
  const KEYS = ["⇥", "(", ")", "{", "}", "[", "]", "'", '"', "=", ";", ":", ",", ".", "--", "//", "<", ">"];

  async function insert(k) {
    if (!ta) return;
    haptic();
    const s = ta.selectionStart;
    const e = ta.selectionEnd;
    const ins = k === "⇥" ? "\t" : k;
    text = text.slice(0, s) + ins + text.slice(e);
    await tick();
    ta.focus();
    ta.selectionStart = ta.selectionEnd = s + ins.length;
    updateCursor();
  }

  // ---------- Atajos de línea ----------
  function lineRange() {
    const s0 = ta.selectionStart;
    const e0 = ta.selectionEnd;
    const start = text.lastIndexOf("\n", s0 - 1) + 1;
    let end = text.indexOf("\n", e0 > s0 && text[e0 - 1] === "\n" ? e0 - 1 : e0);
    if (end < 0) end = text.length;
    return [start, end];
  }

  const COMMENT = { lua: "--", hx: "//", glsl: "//" };

  async function toggleComment() {
    if (!ta || !COMMENT[lang]) return;
    haptic();
    const c = COMMENT[lang];
    const [a, b] = lineRange();
    const block = text.slice(a, b).split("\n");
    const all = block.every((l) => !l.trim() || l.trimStart().startsWith(c));
    const out = block.map((l) => {
      if (!l.trim()) return l;
      if (all) return l.replace(new RegExp(`^(\\s*)${c.replace(/[/-]/g, "\\$&")} ?`), "$1");
      const ind = l.match(/^\s*/)[0];
      return `${ind}${c} ${l.slice(ind.length)}`;
    });
    const joined = out.join("\n");
    text = text.slice(0, a) + joined + text.slice(b);
    await tick();
    ta.focus();
    ta.selectionStart = a;
    ta.selectionEnd = a + joined.length;
  }

  async function duplicateLine() {
    if (!ta) return;
    haptic();
    const [a, b] = lineRange();
    const chunk = text.slice(a, b);
    text = text.slice(0, b) + "\n" + chunk + text.slice(b);
    await tick();
    ta.focus();
    ta.selectionStart = ta.selectionEnd = b + 1 + chunk.length;
    updateCursor();
  }

  function formatJson() {
    try {
      const indent = /^\t/m.test(text) ? "\t" : 2;
      text = JSON.stringify(JSON.parse(text), null, indent) + (text.endsWith("\n") ? "\n" : "");
      haptic("confirm");
      toast("JSON acomodado");
    } catch (e) {
      toast(`El JSON tiene un error: ${errorText(e)}`, "error");
    }
  }

  // ---------- Buscar / reemplazar ----------
  let findOn = $state(false);
  let find = $state("");
  let repl = $state("");
  let matchCase = $state(false);
  let count = $derived.by(() => {
    if (!find) return 0;
    const h = matchCase ? text : text.toLowerCase();
    const n = matchCase ? find : find.toLowerCase();
    let c = 0;
    let i = h.indexOf(n);
    while (i >= 0 && c < 9999) {
      c++;
      i = h.indexOf(n, i + n.length);
    }
    return c;
  });

  function findNext() {
    if (!find || !ta) return;
    const h = matchCase ? text : text.toLowerCase();
    const n = matchCase ? find : find.toLowerCase();
    let i = h.indexOf(n, ta.selectionEnd);
    if (i < 0) i = h.indexOf(n);
    if (i < 0) return toast("No se encontró");
    ta.focus();
    ta.setSelectionRange(i, i + find.length);
    scrollToPos(i);
    updateCursor();
  }

  function replaceOne() {
    if (!ta || !find) return;
    const sel = text.slice(ta.selectionStart, ta.selectionEnd);
    const same = matchCase ? sel === find : sel.toLowerCase() === find.toLowerCase();
    if (same) {
      const s = ta.selectionStart;
      text = text.slice(0, s) + repl + text.slice(ta.selectionEnd);
      tick().then(() => {
        ta.setSelectionRange(s + repl.length, s + repl.length);
        findNext();
      });
    } else findNext();
  }

  function replaceAll() {
    if (!find) return;
    const n = count;
    const re = new RegExp(find.replace(/[.*+?^${}()|[\]\\]/g, "\\$&"), matchCase ? "g" : "gi");
    text = text.replace(re, () => repl);
    toast(`${n} reemplazo(s)`);
  }

  // ---------- Ir a línea ----------
  let gotoOpen = $state(false);
  let gotoLine = $state("");
  function doGoto() {
    const n = Math.max(1, Math.min(lines, Number(gotoLine) || 1));
    const pos = text.split("\n").slice(0, n - 1).reduce((a, l) => a + l.length + 1, 0);
    gotoOpen = false;
    tick().then(() => {
      ta.focus();
      ta.setSelectionRange(pos, pos);
      scrollToPos(pos);
      updateCursor();
    });
  }

  function scrollToPos(pos) {
    const line = text.slice(0, pos).split("\n").length;
    const lh = font * 1.55;
    ta.scrollTop = Math.max(0, (line - 4) * lh);
    syncScroll();
  }

  // ---------- Autocompletar ----------
  let sug = $state({ word: "", items: [] });
  let slang = $derived(scriptLang(path));
  let sugOn = $state(loadKey("edSuggest", true));

  function refreshSuggest() {
    if (!ta || !sugOn || !slang) return (sug = { word: "", items: [] });
    const pos = ta.selectionStart;
    if (pos !== ta.selectionEnd) return (sug = { word: "", items: [] });
    const lineStart = text.lastIndexOf("\n", pos - 1) + 1;
    sug = suggest(slang, path, text.slice(lineStart, pos), text);
  }

  async function pickSuggestion(it) {
    if (!ta) return;
    haptic();
    const pos = ta.selectionStart;
    const lineStart = text.lastIndexOf("\n", pos - 1) + 1;
    const indent = text.slice(lineStart, pos).match(/^\s*/)[0];
    const start = pos - sug.word.length;
    let ins = it.insert.replace(/\n/g, "\n" + indent);
    // En JSON: "clave": y nos saltamos la comilla de cierre si ya estaba
    if (sug.quoted) ins = it.insert + (text[pos] === '"' ? "" : '"') + ": ";
    const end = sug.quoted && text[pos] === '"' ? pos + 1 : pos;
    text = text.slice(0, start) + ins + text.slice(end);
    sug = { word: "", items: [] };
    await tick();
    ta.focus();
    // Cursor dentro del primer '…' o al final
    const q = ins.indexOf("'");
    const q2 = q >= 0 ? ins.indexOf("'", q + 1) : -1;
    if (!sug.quoted && q >= 0 && q2 > q) ta.setSelectionRange(start + q + 1, start + q2);
    else ta.selectionStart = ta.selectionEnd = start + ins.length;
    updateCursor();
  }

  function toggleSuggest() {
    sugOn = !sugOn;
    saveKey("edSuggest", sugOn);
    refreshSuggest();
  }

  // ---------- Plantillas ----------
  let tplOpen = $state(false);
  let tpls = $derived(templatesFor(ext));

  async function useTemplate(t, mode) {
    tplOpen = false;
    haptic("confirm");
    if (mode === "replace" || !text.trim()) text = t.code;
    else text = text.replace(/\s*$/, "") + "\n\n" + t.code;
    await tick();
    syncScroll();
    toast(`Plantilla «${t.title}» lista: revisa los nombres marcados en los comentarios`);
  }

  // ---------- Asistente ----------
  let aiOpen = $state(false);
  let aiAsk = $state("");
  let aiOut = $state(null);
  let aiImages = $state([]);

  async function openAssistant() {
    aiOpen = true;
    aiOut = null;
    if (aiImages.length) return;
    // Imágenes del mod (para reconocer sus nombres en lo que escribes)
    const m = path.match(/^(.*\/mods\/[^/]+)\//) || path.match(/^(.*?)\/(?:stages|scripts|data|custom_events|custom_notetypes)\//);
    if (!m) return;
    try {
      const found = [];
      const walk = async (dir, rel, depth) => {
        const list = await api.fsList(dir);
        for (const e of list) {
          if (e.dir && depth < 3) await walk(e.path, rel + e.name + "/", depth + 1);
          else if (/\.png$/i.test(e.name)) found.push(rel + e.name.replace(/\.png$/i, ""));
          if (found.length > 400) return;
        }
      };
      await walk(`${m[1]}/images`, "", 0);
      aiImages = found;
    } catch {
      aiImages = [];
    }
  }

  function runAssistant() {
    if (!aiAsk.trim()) return;
    haptic();
    aiOut = buildScript(aiAsk, aiImages);
  }

  async function useAssistant(mode) {
    if (!aiOut) return;
    if (mode === "replace" || !text.trim()) text = aiOut.code;
    else text = text.replace(/\s*$/, "") + "\n\n" + aiOut.code;
    aiOpen = false;
    haptic("confirm");
    await tick();
    syncScroll();
  }

  // ---------- Revisar compatibilidad ----------
  let chkOpen = $state(false);
  let chkEngine = $state(null);
  let chkOut = $state([]);
  let engines = $derived(
    app.engines.map((e) => ({ path: e.path, name: engineInfo(e).fullName || e.name, kind: e.kind, baseVersion: engineInfo(e).baseVersion }))
  );

  function openCheck() {
    if (!chkEngine) chkEngine = engines.find((e) => path.startsWith(e.path + "/")) || engines[0] || { name: "Psych 1.0", kind: "psych", baseVersion: "1.0.4" };
    runCheck();
    chkOpen = true;
  }

  function runCheck() {
    chkOut = checkScript(slang || lang, text, chkEngine || {});
  }

  function fixAll() {
    const n = chkOut.filter((i) => i.fix).length;
    text = applyFixes(text, chkOut);
    haptic("confirm");
    toast(`${n} arreglo(s) aplicados (revisa y guarda)`);
    runCheck();
  }

  async function goLine(n) {
    if (!n) return;
    chkOpen = false;
    gotoLine = String(n);
    doGoto();
  }

  // ---------- Vista previa ----------
  let previewOn = $state(false);

  const lineNumbers = $derived(Array.from({ length: Math.min(lines, 60000) }, (_, i) => i + 1).join("\n"));
</script>

<div class="ed" in:fly={{ y: 40, duration: motion(260) }}>
  <header>
    <button class="round" onclick={close} aria-label="Cerrar"><Icon name="back" size={22} stroke={2.2} /></button>
    <div class="t">
      <b>{name}{dirty ? " •" : ""}</b>
      <small>Línea {cursorLine} de {lines} · {ext.toUpperCase()}</small>
    </div>
    <button class="round" class:on={findOn} onclick={() => (findOn = !findOn)} aria-label="Buscar"><Icon name="search" size={19} /></button>
    <button class="save btn-main" onclick={() => save(forceNext)} disabled={saving || !dirty}>{#if saving}<Loader size={5} color="#fff" />{:else}<Icon name="save" size={17} /> Guardar{/if}</button>
  </header>

  {#if findOn}
    <div class="find" transition:slide={{ duration: motion(200) }}>
      <div class="frow">
        <input bind:value={find} placeholder="Buscar" onkeydown={(e) => e.key === "Enter" && findNext()} />
        <span class="cnt">{count}</span>
        <button onclick={findNext} aria-label="Siguiente"><Icon name="down" size={17} /></button>
        <button class:on={matchCase} onclick={() => (matchCase = !matchCase)} aria-label="Distinguir mayúsculas">Aa</button>
      </div>
      <div class="frow">
        <input bind:value={repl} placeholder="Reemplazar con" />
        <button onclick={replaceOne}>Uno</button>
        <button onclick={replaceAll} disabled={!count}>Todos</button>
      </div>
    </div>
  {/if}

  {#if loading}
    <div class="center"><Loader label="Abriendo…" /></div>
  {:else}
    <div class="code" style="--fs:{font}px">
      <pre class="gutter" bind:this={gutter} aria-hidden="true">{lineNumbers}</pre>
      <div class="area">
      {#if hlOn}
        <pre class="hl" class:wrap class:stale bind:this={hlEl} aria-hidden="true">{@html html}</pre>
      {/if}
      <textarea
        bind:this={ta}
        bind:value={text}
        class:wrap
        class:colored={hlOn && !stale}
        spellcheck="false"
        autocapitalize="off"
        autocomplete="off"
        onscroll={syncScroll}
        onclick={() => { updateCursor(); refreshSuggest(); }}
        onkeyup={() => { updateCursor(); refreshSuggest(); }}
        oninput={() => { syncScroll(); refreshSuggest(); }}
      ></textarea>
      </div>
    </div>
    {#if sug.items.length}
      <div class="sug no-ptr" transition:slide={{ duration: motion(140) }}>
        {#each sug.items as it (it.name)}
          <button class={it.kind} onpointerdown={(e) => { e.preventDefault(); pickSuggestion(it); }}>
            <b>{it.name}</b><small>{it.desc}</small>
          </button>
        {/each}
      </div>
    {/if}
    <div class="keys no-ptr">
      {#each KEYS as k}<button onpointerdown={(e) => { e.preventDefault(); insert(k); }}>{k}</button>{/each}
    </div>
    <div class="tools smart">
      <button onclick={() => (tplOpen = true)}><Icon name="file" size={16} /> Plantillas</button>
      {#if slang === "lua" || !text.trim()}<button onclick={openAssistant}><Icon name="sparkle" size={16} /> Asistente</button>{/if}
      {#if slang}<button onclick={openCheck}><Icon name="shield" size={16} /> Revisar</button>{/if}
      {#if slang === "lua"}<button class="hot" onclick={() => (previewOn = true)}><Icon name="play" size={16} /> Vista previa</button>{/if}
      {#if slang}<button class:on={sugOn} onclick={toggleSuggest}><Icon name="wand" size={16} /> Autocompletar</button>{/if}
    </div>
    <div class="tools">
      <button onclick={() => { gotoOpen = true; gotoLine = String(cursorLine); }}><Icon name="list" size={16} /> Ir a línea</button>
      <button onclick={() => (font = Math.max(10, font - 1))} aria-label="Letra más chica">A−</button>
      <button onclick={() => (font = Math.min(22, font + 1))} aria-label="Letra más grande">A+</button>
      <button class:on={wrap} onclick={() => (wrap = !wrap)}><Icon name="tune" size={16} /> Ajustar</button>
      {#if lang}<button class:on={colors} onclick={toggleColors}><Icon name="palette" size={16} /> Colores</button>{/if}
      {#if COMMENT[lang]}<button onpointerdown={(e) => { e.preventDefault(); toggleComment(); }}><Icon name="code" size={16} /> Comentar</button>{/if}
      <button onpointerdown={(e) => { e.preventDefault(); duplicateLine(); }}><Icon name="dupe" size={16} /> Duplicar línea</button>
      {#if lang === "json"}<button onclick={formatJson}><Icon name="list" size={16} /> Acomodar</button>{/if}
      <button onclick={() => { text = original; toast("Cambios descartados"); }} disabled={!dirty}><Icon name="undo" size={16} /> Descartar</button>
    </div>
  {/if}
</div>

<Sheet open={tplOpen} onClose={() => (tplOpen = false)} title="Plantillas" subtitle="Archivos completos que ya funcionan; solo cambia los nombres">
  <div class="tpl-list">
    {#each tpls as t (t.id)}
      <div class="tpl">
        <div class="tpl-t"><b>{t.title}</b><small>{t.desc}</small><code>{t.folder ? t.folder + "/" : ""}{t.name}</code></div>
        <div class="tpl-b">
          {#if text.trim()}<button onclick={() => useTemplate(t, "append")}>Agregar</button>{/if}
          <button class="go" onclick={() => useTemplate(t, "replace")}>{text.trim() ? "Reemplazar" : "Usar"}</button>
        </div>
      </div>
    {/each}
  </div>
</Sheet>

<Sheet open={aiOpen} onClose={() => (aiOpen = false)} title="Asistente" subtitle="Dime qué quieres que haga y te armo el .lua">
  <textarea class="field area ai-in" bind:value={aiAsk} rows="4" placeholder="Ej. pon un fondo 'stageback' detrás que se mueva lento y que la pantalla parpadee rojo en cada beat"></textarea>
  <div class="ex">
    {#each EXAMPLES as e}<button onclick={() => (aiAsk = aiAsk.trim() ? aiAsk.trim() + ". " + e : e)}>{e}</button>{/each}
  </div>
  <button class="btn btn-main full" onclick={runAssistant} disabled={!aiAsk.trim()}><Icon name="sparkle" size={17} /> Armar el código</button>
  {#if aiImages.length}<p class="sheet-hint">Conozco {aiImages.length} imágenes de este mod: escribe su nombre y la uso.</p>{/if}
  {#if aiOut}
    <div class="ai-res" transition:slide={{ duration: motion(200) }}>
      {#each aiOut.understood as u}<p class="ok"><Icon name="check" size={14} /> {u}</p>{/each}
      {#each aiOut.unknown as u}<p class="warn"><Icon name="alert" size={14} /> No entendí: «{u}»</p>{/each}
      {#each aiOut.notes as n}<p class="muted">{n}</p>{/each}
      {#if aiOut.understood.length}
        <pre class="ai-code">{aiOut.code}</pre>
        <div class="row2">
          {#if text.trim()}<button class="btn ghost" onclick={() => useAssistant("append")}>Agregar al final</button>{/if}
          <button class="btn btn-main" onclick={() => useAssistant("replace")}>{text.trim() ? "Reemplazar todo" : "Usar"}</button>
        </div>
      {/if}
    </div>
  {/if}
  <p class="sheet-hint">Funciona sin internet: no es una IA, entiende frases comunes de mods (fondos, destellos, zoom, textos, flechas, vida, sonidos, cámara) y cuándo pasan (al empezar, en cada beat, en el paso 128…).</p>
</Sheet>

<Sheet open={chkOpen} onClose={() => (chkOpen = false)} title="¿Jala en mi base?">
  {#if engines.length}
    <div class="eng-chips">
      {#each engines as e (e.path)}
        <button class:on={chkEngine?.path === e.path} onclick={() => { chkEngine = e; runCheck(); }}>{e.name}{e.baseVersion ? " " + e.baseVersion : ""}</button>
      {/each}
    </div>
  {/if}
  <div class="chk">
    {#each chkOut as i}
      <button class="ci {i.level}" onclick={() => goLine(i.line)} disabled={!i.line}>
        <Icon name={i.level === "ok" ? "check" : "alert"} size={15} />
        <span>{i.text}{i.line ? ` · línea ${i.line}` : ""}</span>
      </button>
    {/each}
  </div>
  {#if chkOut.some((i) => i.fix)}
    <button class="btn btn-main full" onclick={fixAll}><Icon name="wand" size={17} /> Arreglar lo que se puede solo ({chkOut.filter((i) => i.fix).length})</button>
  {/if}
  <p class="sheet-hint">Revisa funciones viejas, clases que cambiaron en Psych 1.0, funciones que tu versión no tiene, bloques sin cerrar y si esa base lee este tipo de archivo.</p>
</Sheet>

{#if previewOn}
  <LuaPreview code={text} {path} onClose={() => (previewOn = false)} />
{/if}

<Sheet open={gotoOpen} onClose={() => (gotoOpen = false)} title="Ir a la línea">
  <input class="field" type="number" min="1" max={lines} bind:value={gotoLine} onkeydown={(e) => e.key === "Enter" && doGoto()} />
  <button class="btn btn-main full" onclick={doGoto}>Ir</button>
</Sheet>

<Sheet open={askLeave} onClose={() => (askLeave = false)} title="¿Salir sin guardar?">
  <p class="sub">Tienes cambios en {name} que no se han guardado.</p>
  <div class="row2">
    <button class="btn ghost" onclick={() => { askLeave = false; onClose?.(); }}>Salir sin guardar</button>
    <button class="btn btn-main" onclick={async () => { askLeave = false; await save(true); onClose?.(); }}>Guardar y salir</button>
  </div>
</Sheet>

<style>
  .sug {
    display: flex;
    gap: 6px;
    padding: 6px 10px;
    overflow-x: auto;
    background: color-mix(in srgb, var(--accent) 7%, var(--panel));
    border-top: 1px solid var(--line);
    scrollbar-width: none;
  }

  .sug button {
    flex: none;
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    max-width: 220px;
    padding: 6px 10px;
    border-radius: 11px;
    text-align: left;
    color: var(--text);
    background: var(--card);
    border: 1px solid var(--line);
    animation: sugIn 0.18s ease;
  }

  @keyframes sugIn {
    from {
      opacity: 0;
      transform: translateY(4px);
    }
  }

  .sug b {
    font-family: ui-monospace, monospace;
    font-size: 0.8rem;
  }

  .sug small {
    max-width: 200px;
    overflow: hidden;
    white-space: nowrap;
    text-overflow: ellipsis;
    color: var(--muted);
    font-size: 0.68rem;
  }

  .sug .cb b {
    color: #ffd166;
  }

  .sug .var b {
    color: #8be9fd;
  }

  .sug .key b {
    color: #b9f18d;
  }

  .tools.smart button {
    border-color: color-mix(in srgb, var(--accent) 35%, var(--line));
  }

  .tools.smart .hot {
    color: #0b0912;
    background: linear-gradient(120deg, var(--accent), var(--accent-3));
    border: 0;
  }

  .tpl-list {
    display: grid;
    gap: 8px;
  }

  .tpl {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 12px;
    border-radius: 15px;
    background: var(--card);
  }

  .tpl-t {
    flex: 1;
    min-width: 0;
  }

  .tpl-t b {
    display: block;
  }

  .tpl-t small {
    display: block;
    color: var(--muted);
    font-size: 0.8rem;
    line-height: 1.35;
  }

  .tpl-t code {
    font-size: 0.72rem;
    color: var(--accent-3);
  }

  .tpl-b {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }

  .tpl-b button {
    padding: 8px 12px;
    border-radius: 11px;
    font-weight: 700;
    font-size: 0.8rem;
    color: var(--text);
    background: var(--card-strong);
  }

  .tpl-b .go {
    color: #0b0912;
    background: linear-gradient(120deg, var(--accent), var(--accent-3));
  }

  .ai-in {
    margin-bottom: 8px;
  }

  .ex {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
    margin-bottom: 10px;
  }

  .ex button {
    padding: 6px 10px;
    border-radius: 999px;
    font-size: 0.74rem;
    color: var(--text);
    background: var(--card);
    border: 1px solid var(--line);
  }

  .ai-res {
    margin-top: 12px;
  }

  .ai-res p {
    display: flex;
    gap: 6px;
    align-items: flex-start;
    margin: 0 0 6px;
    font-size: 0.85rem;
  }

  .ai-res .ok {
    color: #7ef0b0;
  }

  .ai-res .warn {
    color: #ffd166;
  }

  .ai-res .muted,
  .sheet-hint {
    color: var(--muted);
    font-size: 0.78rem;
    line-height: 1.45;
  }

  .ai-code {
    max-height: 260px;
    overflow: auto;
    margin: 8px 0 10px;
    padding: 10px;
    border-radius: 12px;
    background: #0d0b14;
    font-size: 0.72rem;
    white-space: pre;
  }

  .eng-chips {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
    margin-bottom: 10px;
  }

  .eng-chips button {
    padding: 7px 12px;
    border-radius: 999px;
    font-size: 0.8rem;
    font-weight: 700;
    color: var(--muted);
    background: var(--card);
    border: 1px solid var(--line);
  }

  .eng-chips button.on {
    color: #0b0912;
    background: var(--accent);
    border-color: var(--accent);
  }

  .chk {
    display: grid;
    gap: 6px;
    margin-bottom: 10px;
  }

  .ci {
    display: flex;
    gap: 8px;
    align-items: flex-start;
    padding: 10px 12px;
    border-radius: 13px;
    text-align: left;
    font-size: 0.85rem;
    line-height: 1.4;
    color: var(--text);
    background: var(--card);
  }

  .ci.ok {
    color: #7ef0b0;
  }

  .ci.warn {
    color: #ffd166;
  }

  .ci.bad {
    color: #ff8fa3;
  }

  .ci:disabled {
    opacity: 1;
  }

  .ed {
    position: fixed;
    inset: 0;
    z-index: 20;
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

  .t {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
  }

  .t b {
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .t small {
    color: var(--muted);
    font-size: 0.72rem;
  }

  .round {
    width: 40px;
    height: 40px;
    flex: none;
    border-radius: 13px;
    display: grid;
    place-items: center;
    background: var(--card);
    border: 1px solid var(--line);
  }

  .round.on {
    color: var(--accent-3);
  }

  .save {
    display: flex;
    align-items: center;
    gap: 6px;
    padding: 10px 13px;
    border-radius: 13px;
  }

  .save:disabled {
    opacity: 0.5;
  }

  .find {
    padding: 0 12px 8px;
    display: grid;
    gap: 6px;
  }

  .frow {
    display: flex;
    gap: 6px;
    align-items: center;
  }

  .frow input,
  .field {
    flex: 1;
    min-width: 0;
    padding: 10px 12px;
    border-radius: 12px;
    border: 1px solid var(--line);
    background: var(--card);
    color: var(--text);
    outline: none;
  }

  .frow button {
    padding: 9px 11px;
    border-radius: 11px;
    background: var(--card-strong);
    font-weight: 800;
    font-size: 0.8rem;
  }

  .frow button.on {
    color: #0b0912;
    background: var(--accent-3);
  }

  .cnt {
    min-width: 26px;
    text-align: center;
    color: var(--muted);
    font-size: 0.78rem;
  }

  .code {
    flex: 1;
    min-height: 0;
    display: flex;
    margin: 0 8px;
    border-radius: 14px;
    overflow: hidden;
    background: #0b0a12;
    border: 1px solid var(--line);
    font-family: ui-monospace, "JetBrains Mono", "Roboto Mono", monospace;
    font-size: var(--fs);
    line-height: 1.55;
  }

  .gutter {
    margin: 0;
    padding: 10px 8px 40vh 10px;
    text-align: right;
    color: rgba(255, 255, 255, 0.28);
    background: rgba(255, 255, 255, 0.03);
    overflow: hidden;
    user-select: none;
    font: inherit;
    min-width: 42px;
  }

  .area {
    position: relative;
    flex: 1;
    min-width: 0;
    display: flex;
  }

  .hl {
    position: absolute;
    inset: 0;
    margin: 0;
    padding: 10px 10px 40vh;
    overflow: hidden;
    pointer-events: none;
    font: inherit;
    tab-size: 4;
    white-space: pre;
    color: #e9e4ff;
  }

  .hl.wrap {
    white-space: pre-wrap;
    word-break: normal;
    overflow-wrap: break-word;
  }

  .hl.stale {
    visibility: hidden;
  }

  textarea.colored {
    color: transparent;
    -webkit-text-fill-color: transparent;
  }

  textarea.colored::selection {
    background: rgba(46, 230, 255, 0.3);
    -webkit-text-fill-color: transparent;
  }

  .hl :global(.t-kw) {
    color: #ff7ac6;
    font-weight: 600;
  }

  .hl :global(.t-fn) {
    color: #7dd3fc;
  }

  .hl :global(.t-type) {
    color: #fbbf24;
  }

  .hl :global(.t-str) {
    color: #a3e635;
  }

  .hl :global(.t-num) {
    color: #fb923c;
  }

  .hl :global(.t-com) {
    color: #6b6489;
    font-style: italic;
  }

  .hl :global(.t-key) {
    color: #c4b5fd;
  }

  .hl :global(.t-tag) {
    color: #ff7ac6;
  }

  .hl :global(.t-attr) {
    color: #7dd3fc;
  }

  .hl :global(.t-meta) {
    color: #fbbf24;
  }

  .hl :global(.t-pun) {
    color: #9b93c4;
  }

  textarea {
    position: relative;
    z-index: 1;
    flex: 1;
    min-width: 0;
    margin: 0;
    padding: 10px 10px 40vh;
    border: none;
    outline: none;
    resize: none;
    background: transparent;
    color: #e9e4ff;
    font: inherit;
    tab-size: 4;
    white-space: pre;
    overflow: auto;
    caret-color: var(--accent-3);
  }

  textarea.wrap {
    white-space: pre-wrap;
  }

  .keys {
    display: flex;
    gap: 5px;
    padding: 7px 8px 4px;
    overflow-x: auto;
    scrollbar-width: none;
    flex: none;
  }

  .keys button {
    min-width: 38px;
    padding: 9px 8px;
    border-radius: 10px;
    background: var(--card-strong);
    font-family: ui-monospace, monospace;
    font-weight: 800;
  }

  .tools {
    display: flex;
    gap: 6px;
    padding: 4px 8px calc(var(--bottom) + 4px);
    overflow-x: auto;
    scrollbar-width: none;
    flex: none;
  }

  .tools button {
    display: flex;
    align-items: center;
    gap: 5px;
    padding: 8px 11px;
    border-radius: 11px;
    font-size: 0.78rem;
    font-weight: 700;
    color: var(--muted);
    white-space: nowrap;
  }

  .tools button.on {
    color: var(--accent-3);
  }

  .center {
    flex: 1;
    display: grid;
    place-items: center;
  }

  .sub {
    color: var(--muted);
    font-size: 0.85rem;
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
    margin-top: 10px;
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
</style>
