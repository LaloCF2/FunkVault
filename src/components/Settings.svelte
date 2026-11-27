<script>
  import { slide } from "svelte/transition";
  import Panel from "./Panel.svelte";
  import Toggle from "./Toggle.svelte";
  import Icon from "./Icon.svelte";
  import { api, errorText, save } from "../lib/api.js";
  import { app, setSetting, ACCENTS, toast, motion, SETTINGS_DEFAULTS, saveSettings } from "../lib/store.svelte.js";
  import { updates } from "../lib/updates.svelte.js";
  import { checkUpdate } from "../lib/update.js";
  import { enqueue } from "../lib/downloads.svelte.js";

  let { onClose, onSuggest } = $props();

  const s = $derived(app.settings);
  let creatorName = $state(app.settings.creatorName || "");

  async function checkNow() {
    updates.checking = true;
    try {
      const info = await checkUpdate(updates.current);
      updates.info = info;
      if (info.none) toast("Todavía no hay versiones publicadas");
      else if (!info.newer) toast(`Tienes la última versión (v${updates.current})`);
    } catch (e) {
      toast("No se pudo revisar: " + errorText(e), "error");
    }
    updates.checking = false;
  }

  async function getUpdate() {
    const info = updates.info;
    if (!info) return;
    if (info.apk) {
      await enqueue(info.apk, `FunkVault v${info.version}`, info.apkName);
    } else {
      api.openUrl(info.url);
    }
  }

  async function native(cmd, ok) {
    try {
      await api.native(cmd);
      if (ok) toast(ok);
    } catch (e) {
      toast(errorText(e), "error");
    }
  }

  function saveName() {
    setSetting("creatorName", creatorName.trim());
    toast("Nombre guardado");
  }

  function resetAll() {
    app.settings = { ...SETTINGS_DEFAULTS };
    creatorName = "";
    saveSettings();
    toast("Ajustes restablecidos");
  }

  function clearCatalog() {
    save("portsCatalog", null);
    toast("Caché del catálogo borrada");
  }

  const accentNames = { morado: "Morado", rosa: "Rosa", cian: "Cian", verde: "Verde", rojo: "Rojo", naranja: "Naranja" };
</script>

<Panel {onClose} title="Ajustes" subtitle="FunkVault v{updates.current}">
  {#if updates.info?.newer}
    <div class="update rise">
      <div class="up-ico"><Icon name="sparkle" size={22} /></div>
      <div class="up-txt">
        <b>Nueva versión: v{updates.info.version}</b>
        <small>Tienes la v{updates.current}. Se descarga y te pide instalarla.</small>
      </div>
      <button class="btn-main up-btn" onclick={getUpdate}>Actualizar</button>
    </div>
  {/if}

  <h3>Instalación</h3>
  <div class="group">
    <Toggle icon="trash" label="Borrar el archivo después de instalar" hint="Libera espacio en FunkVault/Descargas" checked={s.deleteAfterInstall} onChange={(v) => setSetting("deleteAfterInstall", v)} />
    <Toggle icon="play" label="Abrir el juego al terminar" hint="Para probar el mod en cuanto se instala (si el motor tiene su app vinculada)" checked={s.openAfterInstall} onChange={(v) => setSetting("openAfterInstall", v)} />
    <Toggle icon="alert" label="Confirmar antes de borrar mods" checked={s.confirmDelete} onChange={(v) => setSetting("confirmDelete", v)} />
    <Toggle icon="shield" label="Revisar el mod al instalar" hint="Busca archivos dañados y errores simples en JSON y scripts; te deja arreglarlos" checked={s.checkAfterInstall} onChange={(v) => setSetting("checkAfterInstall", v)} />
    <Toggle icon="puzzle" label="Bloquear motores no compatibles" hint="Si el porter marcó para qué motores es el mod, no deja activarlo ni moverlo a otro (siempre queda en el Registro)" checked={s.blockIncompatible} onChange={(v) => setSetting("blockIncompatible", v)} />
  </div>

  <h3>Explorar</h3>
  <div class="group">
    <Toggle icon="globe" label="Catálogo de LaloCF Ports" hint="Bases, mods y scripts de la página de LaloCF" checked={s.showPorts} onChange={(v) => setSetting("showPorts", v)} />
    <Toggle icon="grid" label="GameBanana" hint="Mod Folders y todo FNF" checked={s.showGameBanana} onChange={(v) => setSetting("showGameBanana", v)} />
  </div>

  <h3>Apariencia</h3>
  <div class="group pad">
    <p class="label"><Icon name="palette" size={16} /> Color de acento</p>
    <div class="swatches">
      {#each Object.entries(ACCENTS) as [key, c]}
        <button class="swatch" class:on={s.accent === key} style="--a:{c[0]}; --b:{c[1]}" onclick={() => setSetting("accent", key)} aria-label={accentNames[key]}>
          {#if s.accent === key}<Icon name="check" size={16} stroke={3} />{/if}
        </button>
      {/each}
    </div>
  </div>
  <div class="group">
    <Toggle icon="bolt" label="Animaciones" hint="Apágalas si tu móvil va lento" checked={s.animations} onChange={(v) => setSetting("animations", v)} />
    <Toggle icon="image" label="Fondo con flechas" checked={s.background} onChange={(v) => setSetting("background", v)} />
  </div>

  <h3>Modo creador</h3>
  <div class="group">
    <Toggle icon="wand" label="Herramientas para porters" hint="Revisar optimización de un mod (imágenes, audio, shaders) y ficha al exportar" checked={s.creatorMode} onChange={(v) => setSetting("creatorMode", v)} />
    {#if s.creatorMode}
      <div transition:slide={{ duration: motion(240) }}>
        <Toggle icon="fileText" label="Ficha al exportar" hint="Al exportar un mod se crea un .txt con nombre, motor, versión y peso, listo para Telegram o YouTube" checked={s.exportSheet} onChange={(v) => setSetting("exportSheet", v)} />
        <div class="name-row">
          <input bind:value={creatorName} placeholder="Tu nombre de porter (sale en la ficha)" onkeydown={(e) => e.key === "Enter" && saveName()} />
          <button class="btn-main small" onclick={saveName}>Guardar</button>
        </div>
      </div>
    {/if}
  </div>

  <h3>Permisos</h3>
  <div class="group">
    <button class="link-row" onclick={() => native("requestNotifications", "Listo")}>
      <span class="ic"><Icon name="bell" size={19} /></span>
      <span class="txt"><b>Notificaciones</b><small>Para ver el progreso de las descargas fuera de la app</small></span>
      <Icon name="chevron" size={18} />
    </button>
    <button class="link-row" onclick={() => native("openInstallSettings")}>
      <span class="ic"><Icon name="android" size={19} /></span>
      <span class="txt"><b>Instalar APKs</b><small>Para instalar juegos y actualizaciones desde la app</small></span>
      <Icon name="chevron" size={18} />
    </button>
  </div>

  <h3>App</h3>
  <div class="group">
    <Toggle icon="refresh" label="Buscar actualizaciones al abrir" checked={s.checkUpdates} onChange={(v) => setSetting("checkUpdates", v)} />
    <button class="link-row" onclick={checkNow} disabled={updates.checking}>
      <span class="ic"><Icon name="download" size={19} /></span>
      <span class="txt"><b>{updates.checking ? "Buscando…" : "Buscar actualización ahora"}</b><small>Versión instalada: v{updates.current}</small></span>
      <Icon name="chevron" size={18} />
    </button>
    <div class="link-row static">
      <span class="ic"><Icon name="archive" size={19} /></span>
      <span class="txt"><b>Formatos que extrae</b><small>.zip, .7z{app.rar ? " y .rar" : " (los .rar todavía no en esta versión)"}</small></span>
    </div>
    <button class="link-row" onclick={() => onSuggest?.()}>
      <span class="ic"><Icon name="sparkle" size={19} /></span>
      <span class="txt"><b>Sugerencias de LaloCF</b><small>Página de ports y herramienta de spritesheets</small></span>
      <Icon name="chevron" size={18} />
    </button>
    <button class="link-row" onclick={clearCatalog}>
      <span class="ic"><Icon name="trash" size={19} /></span>
      <span class="txt"><b>Borrar caché del catálogo</b><small>Si LaloCF Ports muestra datos viejos</small></span>
    </button>
    <button class="link-row" onclick={resetAll}>
      <span class="ic"><Icon name="restore" size={19} /></span>
      <span class="txt"><b>Restablecer ajustes</b></span>
    </button>
  </div>

  <footer>
    <b class="brand">FunkVault</b>
    <span>Por LaloCF</span>
    <small>Basado en Solar Launcher de Team Solar Engine (MIT)</small>
    <small class="ver">v{updates.current}</small>
  </footer>
</Panel>

<style>
  h3 {
    margin: 22px 6px 8px;
    font-size: 0.75rem;
    font-weight: 800;
    color: var(--muted);
    text-transform: uppercase;
    letter-spacing: 1px;
  }

  .group {
    border-radius: 20px;
    background: rgba(255, 255, 255, 0.035);
    border: 1px solid var(--line);
    overflow: hidden;
  }

  .group + .group {
    margin-top: 10px;
  }

  .group > :global(* + *) {
    border-top: 1px solid rgba(255, 255, 255, 0.05);
  }

  .pad {
    padding: 14px;
  }

  .label {
    display: flex;
    align-items: center;
    gap: 6px;
    margin: 0 0 12px;
    font-size: 0.85rem;
    font-weight: 700;
    color: var(--muted);
  }

  .swatches {
    display: flex;
    gap: 10px;
    flex-wrap: wrap;
  }

  .swatch {
    width: 42px;
    height: 42px;
    border-radius: 50%;
    display: grid;
    place-items: center;
    color: #fff;
    background: linear-gradient(135deg, var(--a), var(--b));
    border: 3px solid transparent;
  }

  .swatch.on {
    border-color: #fff;
    box-shadow: 0 0 18px var(--a);
  }

  .name-row {
    display: flex;
    gap: 8px;
    padding: 4px 14px 14px;
  }

  .name-row input {
    flex: 1;
    min-width: 0;
    padding: 12px;
    border-radius: 12px;
    border: 1px solid var(--line);
    background: rgba(255, 255, 255, 0.04);
    color: var(--text);
    outline: none;
  }

  .small {
    padding: 0 14px;
    border-radius: 12px;
  }

  .link-row {
    width: 100%;
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 13px 14px;
    text-align: left;
    color: var(--text);
  }

  .link-row:active {
    transform: none;
    background: rgba(255, 255, 255, 0.04);
  }

  .link-row :global(.ico:last-child) {
    color: var(--muted);
  }

  .ic {
    width: 36px;
    height: 36px;
    flex: none;
    border-radius: 11px;
    display: grid;
    place-items: center;
    color: var(--accent);
    background: rgba(255, 255, 255, 0.05);
  }

  .ic :global(.ico) {
    color: var(--accent) !important;
  }

  .txt {
    flex: 1;
    min-width: 0;
  }

  .txt b {
    display: block;
    font-size: 0.93rem;
  }

  .txt small {
    display: block;
    margin-top: 2px;
    color: var(--muted);
    font-size: 0.76rem;
  }

  .update {
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 14px;
    margin-top: 6px;
    border-radius: 20px;
    background:
      linear-gradient(#15101f, #15101f) padding-box,
      linear-gradient(120deg, var(--accent), var(--accent-2)) border-box;
    border: 1.5px solid transparent;
  }

  .up-ico {
    width: 40px;
    height: 40px;
    flex: none;
    border-radius: 13px;
    display: grid;
    place-items: center;
    background: linear-gradient(135deg, var(--accent), var(--accent-2));
  }

  .up-txt {
    flex: 1;
    min-width: 0;
  }

  .up-txt b {
    display: block;
  }

  .up-txt small {
    color: var(--muted);
    font-size: 0.76rem;
  }

  .up-btn {
    padding: 10px 14px;
    border-radius: 12px;
  }

  footer {
    margin-top: 28px;
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 3px;
    text-align: center;
  }

  .brand {
    font-size: 1.1rem;
    font-weight: 900;
    background: linear-gradient(90deg, var(--accent), var(--accent-2));
    -webkit-background-clip: text;
    background-clip: text;
    color: transparent;
  }

  footer span {
    font-size: 0.85rem;
    font-weight: 700;
  }

  footer small {
    font-size: 0.72rem;
    color: rgba(164, 157, 191, 0.7);
  }

  .ver {
    margin-top: 2px;
    padding: 2px 10px;
    border-radius: 99px;
    background: rgba(255, 255, 255, 0.05);
  }
</style>
