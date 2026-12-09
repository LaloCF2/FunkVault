<script>
  import Empty from "./Empty.svelte";
  import Loader from "./Loader.svelte";
  import { pullRefresh } from "../lib/gestures.js";
  import { untrack } from "svelte";
  import { onMount } from "svelte";
  import { fade } from "svelte/transition";
  import { api, errorText } from "../lib/api.js";
  import { toast, dirs, app } from "../lib/store.svelte.js";

  let { visible = false } = $props();

  let entries = $state([]);
  let onlyErrors = $state(false);
  let loading = $state(false);
  let version = $state("");

  let shown = $derived(onlyErrors ? entries.filter((e) => e.level === "error") : entries);
  let errorCount = $derived(entries.filter((e) => e.level === "error").length);

  async function refresh() {
    loading = true;
    try {
      entries = (await api.getLogs()) || [];
    } catch (e) {
      toast(errorText(e), "error");
    }
    loading = false;
  }

  async function clearAll() {
    await api.clearLogs();
    entries = [];
    toast("Registro borrado");
  }

  function time(ts) {
    const d = new Date(ts);
    return d.toLocaleString("es-MX", { day: "2-digit", month: "2-digit", hour: "2-digit", minute: "2-digit", second: "2-digit" });
  }

  function asText() {
    return shown.map((e) => `[${time(e.ts)}] ${e.level.toUpperCase()}: ${e.msg}`).join("\n");
  }

  async function copy() {
    const text = `FunkVault ${version}\n` + asText();
    try {
      await navigator.clipboard.writeText(text);
      toast("Registro copiado");
      return;
    } catch {
      /* intentamos el método antiguo */
    }
    const ta = document.createElement("textarea");
    ta.value = text;
    document.body.appendChild(ta);
    ta.select();
    const ok = document.execCommand("copy");
    ta.remove();
    toast(ok ? "Registro copiado" : "No se pudo copiar", ok ? "ok" : "error");
  }

  // Guarda el registro en un .txt (FunkVault/Registros) y abre «Compartir» para mandarlo.
  let sharing = $state(false);
  async function share() {
    if (sharing) return;
    sharing = true;
    try {
      if (!entries.length) await refresh();
      const d = new Date();
      const pad = (n) => String(n).padStart(2, "0");
      const stamp = `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())}_${pad(d.getHours())}${pad(d.getMinutes())}`;
      const head = [
        `FunkVault ${version || ""}`.trim(),
        `Fecha: ${d.toLocaleString("es-MX")}`,
        `Pantalla: ${screen.width}×${screen.height} · ${navigator.userAgent.match(/Android [\d.]+/)?.[0] || "Android"}`,
        `Bases: ${app.engines.map((e) => `${e.name} (${e.kind})`).join(", ") || "ninguna"}`,
        `Errores: ${errorCount} de ${entries.length} líneas`,
        "",
      ].join("\n");
      const path = `${dirs().base}/Registros/registro_${stamp}.txt`;
      await api.fsWriteText(path, head + asText());
      await api.native("shareFile", { path });
      toast("Registro guardado en FunkVault/Registros");
    } catch (e) {
      toast("No se pudo compartir: " + errorText(e), "error");
    }
    sharing = false;
  }

  $effect(() => {
    if (visible) untrack(() => refresh());
  });

  onMount(async () => {
    try {
      const { getVersion } = await import("@tauri-apps/api/app");
      version = await getVersion();
    } catch {
      version = "";
    }
  });
</script>

<main use:pullRefresh={{ onRefresh: async () => refresh() }}>
  <header class="rise">
    <h1>Registro</h1>
    <p>Todo lo que pasa en la app: descargas, instalaciones y errores. Si algo falla, copia esto y mándalo.</p>
  </header>

  <div class="tools rise" style="--d:80ms">
    <button class:on={onlyErrors} onclick={() => (onlyErrors = !onlyErrors)}>
      Solo errores {errorCount ? `(${errorCount})` : ""}
    </button>
    <button onclick={refresh}>{#if loading}<Loader size={5} />{:else}Actualizar{/if}</button>
    <button onclick={copy}>Copiar</button>
    <button onclick={share}>{#if sharing}<Loader size={5} />{:else}Compartir{/if}</button>
    <button class="danger" onclick={clearAll}>Borrar</button>
  </div>

  <div class="list">
    {#each shown as e, i (e.ts + "-" + i)}
      <div class="entry {e.level}" in:fade={{ duration: 200 }}>
        <div class="top">
          <span class="lvl">{e.level === "error" ? "Error" : e.level === "warn" ? "Aviso" : "Info"}</span>
          <span class="ts">{time(e.ts)}</span>
        </div>
        <div class="msg">{e.msg}</div>
      </div>
    {:else}
      {#if loading}
        <div class="empty"><Loader label="Cargando…" /></div>
      {:else}
        <Empty compact icon="list" title={onlyErrors ? "Sin errores" : "Nada por aquí"} text={onlyErrors ? "No hay errores registrados. ¡Todo jala!" : "No hay nada registrado todavía."} />
      {/if}
    {/each}
  </div>
  {#if version}<p class="ver">FunkVault v{version}</p>{/if}
</main>

<style>
  main {
    padding: var(--top) 16px calc(var(--bottom) + 100px);
    max-width: 680px;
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
    background: linear-gradient(90deg, #fff, var(--fnf-red));
    -webkit-background-clip: text;
    background-clip: text;
    color: transparent;
  }

  header p {
    margin: 6px 0 0;
    color: var(--muted);
    font-size: 0.86rem;
    line-height: 1.45;
  }

  .tools {
    display: flex;
    gap: 8px;
    overflow-x: auto;
    padding-bottom: 6px;
  }

  .tools button {
    padding: 9px 13px;
    border-radius: 12px;
    background: var(--card);
    border: 1px solid var(--line);
    font-size: 0.85rem;
    white-space: nowrap;
  }

  .tools button.on {
    background: var(--danger);
    color: #1a0b0b;
    border-color: transparent;
    font-weight: 700;
  }

  .tools .danger {
    color: var(--danger);
  }

  .list {
    display: flex;
    flex-direction: column;
    gap: 8px;
    margin-top: 10px;
  }

  .entry {
    padding: 10px 12px;
    border-radius: 12px;
    background: var(--card);
    border-left: 3px solid #64748b;
    user-select: text;
    -webkit-user-select: text;
  }

  .entry.error {
    border-left-color: var(--danger);
    background: rgba(248, 113, 113, 0.07);
  }

  .entry.warn {
    border-left-color: #facc15;
  }

  .entry.info {
    border-left-color: var(--accent-3);
  }

  .top {
    display: flex;
    justify-content: space-between;
    font-size: 0.7rem;
    color: var(--muted);
    margin-bottom: 4px;
  }

  .lvl {
    font-weight: 700;
    text-transform: uppercase;
    letter-spacing: 0.5px;
  }

  .entry.error .lvl {
    color: var(--danger);
  }

  .msg {
    font-family: ui-monospace, "Cascadia Code", Menlo, monospace;
    font-size: 0.78rem;
    line-height: 1.45;
    word-break: break-word;
  }

  .empty {
    text-align: center;
    color: var(--muted);
    padding: 40px 0;
  }

  .ver {
    text-align: center;
    color: rgba(165, 159, 191, 0.6);
    font-size: 0.75rem;
    margin-top: 20px;
  }
</style>
