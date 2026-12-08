<script>
  // Editor de código sencillo y rápido: números de línea, buscar/reemplazar, ir a línea,
  // teclas que faltan en el teclado del celular y revisión de JSON antes de guardar.
  import { onMount, tick } from "svelte";
  import { fly, slide } from "svelte/transition";
  import { onBack } from "../lib/back.js";
  import { api, errorText } from "../lib/api.js";
  import { dirs, toast, motion } from "../lib/store.svelte.js";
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
        onclick={updateCursor}
        onkeyup={updateCursor}
        oninput={syncScroll}
      ></textarea>
      </div>
    </div>
    <div class="keys no-ptr">
      {#each KEYS as k}<button onpointerdown={(e) => { e.preventDefault(); insert(k); }}>{k}</button>{/each}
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
