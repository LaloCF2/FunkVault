<script>
  import { slide } from "svelte/transition";
  import Panel from "./Panel.svelte";
  import Toggle from "./Toggle.svelte";
  import Icon from "./Icon.svelte";
  import { api, errorText, save } from "../lib/api.js";
  import { app, setSetting, ACCENTS, THEMES, toast, motion, SETTINGS_DEFAULTS, saveSettings } from "../lib/store.svelte.js";
  import { updates } from "../lib/updates.svelte.js";
  import { checkUpdate } from "../lib/update.js";
  import { enqueue } from "../lib/downloads.svelte.js";
  import { creator, unlock, lock } from "../lib/creator.svelte.js";
  import { replaceState } from "$app/navigation";
  import { haptic } from "../lib/haptics.js";
  import Sheet from "./Sheet.svelte";
  import Loader from "./Loader.svelte";
  import { relocate, busyDownloads, STORAGE_LOCS, storageBase } from "../lib/relocate.js";

  let { onClose, onSuggest } = $props();

  const s = $derived(app.settings);
  let creatorName = $state(app.settings.creatorName || "");

  // ---------- Carpeta de FunkVault ----------
  let moveTo = $state(null);
  let moving = $state(null); // { done, total }
  let moveErr = $state("");

  async function doMove() {
    const loc = moveTo;
    moveErr = "";
    moving = { done: 0, total: 0 };
    try {
      await relocate(loc.id, (done, total) => (moving = { done, total }));
      haptic("confirm");
      toast(`Listo: FunkVault ahora vive en ${loc.label}. Reiniciando…`);
      moveTo = null;
      setTimeout(() => location.reload(), 900);
    } catch (e) {
      moveErr = errorText(e);
    }
    moving = null;
  }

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

  // Modo creador: 7 toques en la versión abren la clave (solo LaloCF la sabe).
  let taps = 0;
  let tapTimer;
  let askKey = $state(false);
  let key = $state("");
  let keyBusy = $state(false);
  let keyBad = $state(false);

  function tapVersion() {
    clearTimeout(tapTimer);
    tapTimer = setTimeout(() => (taps = 0), 1500);
    taps++;
    if (creator.unlocked) {
      if (taps >= 7) toast("El Modo creador ya está desbloqueado");
      return;
    }
    if (taps >= 4 && taps < 7) haptic();
    if (taps >= 7) {
      taps = 0;
      if (!creator.available) {
        toast("Este APK no trae Modo creador", "error");
        return;
      }
      askKey = true;
      key = "";
      keyBad = false;
    }
  }

  function tryKey() {
    if (!key.trim() || keyBusy) return;
    keyBusy = true;
    // Deja que se pinte el "Revisando…" antes de hacer la cuenta.
    setTimeout(() => {
      const ok = unlock(key);
      keyBusy = false;
      if (ok) {
        askKey = false;
        key = "";
        setSetting("creatorMode", true);
        haptic("confirm");
        toast("Modo creador desbloqueado");
      } else {
        keyBad = true;
        haptic("heavy");
      }
    }, 30);
  }

  function lockCreator() {
    lock();
    toast("Modo creador bloqueado");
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
    <Toggle icon="trash" label="Usar papelera" hint="Lo que borras se puede deshacer o regresar desde la Papelera; se vacía sola" checked={s.useTrash} onChange={(v) => setSetting("useTrash", v)} />
    {#if s.useTrash}
      <div class="days" transition:slide={{ duration: motion(220) }}>
        <span>Vaciar después de</span>
        {#each [3, 7, 15, 30] as d}
          <button class:on={s.trashDays === d} onclick={() => setSetting("trashDays", d)}>{d} días</button>
        {/each}
      </div>
    {/if}
    <Toggle icon="alert" label="Confirmar antes de borrar" hint={s.useTrash ? "Con papelera no hace falta: tienes «Deshacer»" : "Pregunta antes de borrar para siempre"} checked={s.confirmDelete} onChange={(v) => setSetting("confirmDelete", v)} />
    <Toggle icon="download" label="Preguntar dónde instalar al terminar una descarga" hint="Cuando se acaba de bajar un mod, te pregunta en qué base extraerlo (o «Ahora no»)" checked={s.askInstall} onChange={(v) => setSetting("askInstall", v)} />
    <Toggle icon="shield" label="Revisar el mod al instalar" hint="Busca archivos dañados y errores simples en JSON y scripts; te deja arreglarlos" checked={s.checkAfterInstall} onChange={(v) => setSetting("checkAfterInstall", v)} />
    <Toggle icon="puzzle" label="Bloquear motores no compatibles" hint="Si el porter marcó para qué motores es el mod, no deja activarlo ni moverlo a otro (siempre queda en el Registro)" checked={s.blockIncompatible} onChange={(v) => setSetting("blockIncompatible", v)} />
  </div>

  <h3>Explorar y descargas</h3>
  <div class="group">
    <Toggle icon="globe" label="Avisar si bajo con datos móviles" hint="Con Wi-Fi no pregunta nada; con datos te deja bajar ya o esperar al Wi-Fi" checked={s.dataWarn} onChange={(v) => setSetting("dataWarn", v)} />
    <Toggle icon="globe" label="Catálogo de LaloCF Ports" hint="Bases, mods y scripts de la página de LaloCF" checked={s.showPorts} onChange={(v) => setSetting("showPorts", v)} />
    <Toggle icon="grid" label="GameBanana" hint="Mod Folders y todo FNF" checked={s.showGameBanana} onChange={(v) => setSetting("showGameBanana", v)} />
    <Toggle icon="star" label="SwaggyMods" hint="Catálogo de swaggymods.com (se baja desde GameBanana)" checked={s.showSwaggy} onChange={(v) => setSetting("showSwaggy", v)} />
    {#if s.showSwaggy}
      <Toggle icon="alert" label="Avisar al entrar a SwaggyMods" hint="Recuerda que algunos de sus mods no se pueden bajar" checked={!s.swaggyNoWarn} onChange={(v) => setSetting("swaggyNoWarn", !v)} />
    {/if}
  </div>

  <h3>Carpeta de FunkVault</h3>
  <div class="group locs">
    <p class="loc-intro">Aquí van descargas, papelera, respaldos, resultados y todo lo de FunkVault. Al cambiarla se muda todo.</p>
    {#each STORAGE_LOCS as loc (loc.id)}
      {@const on = (s.storageLoc || "visible") === loc.id}
      <button class="loc" class:on onclick={() => !on && ((moveTo = loc), (moveErr = ""))}>
        <span class="dot">{#if on}<Icon name="check" size={13} stroke={3.2} />{/if}</span>
        <span class="lt"><b>{loc.label}{loc.id === "visible" ? " · predeterminada" : ""}</b><small>{loc.hint}</small><code>{storageBase(loc.id).replace(app.root, "") || "/"}</code></span>
      </button>
    {/each}
  </div>

  <h3>Apariencia</h3>
  <div class="group pad">
    <p class="label"><Icon name="moon" size={16} /> Tema</p>
    <div class="themes">
      {#each Object.entries(THEMES) as [key, t]}
        <button class="theme" class:on={s.theme === key} style="--tb:{t.bg}; --ts:{t.surface}; --tc:{t.cardSolid}" onclick={() => { haptic(); setSetting("theme", key); }}>
          <span class="t-prev"><i></i><i></i><i></i></span>
          <b>{t.label}</b>
          <small>{t.hint}</small>
        </button>
      {/each}
    </div>
    <p class="label"><Icon name="palette" size={16} /> Color de acento</p>
    <div class="swatches">
      {#each Object.entries(ACCENTS) as [key, c]}
        <button class="swatch" class:on={s.accent === key} style="--a:{c[0]}; --b:{c[1]}" onclick={() => setSetting("accent", key)} aria-label={accentNames[key]}>
          {#if s.accent === key}<Icon name="check" size={16} stroke={3} />{/if}
        </button>
      {/each}
      <label class="swatch custom" class:on={s.accent === "propio"} style="--a:{s.accentCustom}; --b:{s.accentCustom}" aria-label="Color propio">
        {#if s.accent === "propio"}<Icon name="check" size={16} stroke={3} />{:else}<Icon name="plus" size={16} stroke={3} />{/if}
        <input type="color" value={s.accentCustom} oninput={(e) => { app.settings.accentCustom = e.currentTarget.value; setSetting("accent", "propio"); }} />
      </label>
    </div>
  </div>
  <div class="group">
    <Toggle icon="bolt" label="Animaciones" hint="Apágalas si tu móvil va lento" checked={s.animations} onChange={(v) => setSetting("animations", v)} />
    <Toggle icon="image" label="Fondo con flechas" checked={s.background} onChange={(v) => setSetting("background", v)} />
    <Toggle icon="hand" label="Vibración al tocar" hint="Vibra cortito al deslizar, cambiar de pestaña o confirmar" checked={s.haptics} onChange={(v) => setSetting("haptics", v)} />
  </div>

  {#if creator.unlocked}
    <h3>Modo creador</h3>
    <div class="group">
      <Toggle icon="wand" label="Herramientas para porters" hint="Revisar optimización, editor de pack.json, comparar versiones, comprimir y ficha al exportar" checked={s.creatorMode} onChange={(v) => setSetting("creatorMode", v)} />
      {#if s.creatorMode}
        <div transition:slide={{ duration: motion(240) }}>
          <Toggle icon="fileText" label="Ficha al exportar" hint="Al exportar un mod se crea un .txt con nombre, motor, versión y peso, listo para Telegram o YouTube" checked={s.exportSheet} onChange={(v) => setSetting("exportSheet", v)} />
          <div class="name-row">
            <input bind:value={creatorName} placeholder="Tu nombre de porter (sale en la ficha)" onkeydown={(e) => e.key === "Enter" && saveName()} />
            <button class="btn-main small" onclick={saveName}>Guardar</button>
          </div>
        </div>
      {/if}
      <button class="link-row" onclick={lockCreator}>
        <span class="ic"><Icon name="lock" size={19} /></span>
        <span class="txt"><b>Bloquear Modo creador</b><small>Para prestar el celular; se vuelve a abrir con tu clave</small></span>
      </button>
    </div>
  {/if}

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
    <Toggle icon="refresh" label="Buscar actualizaciones de FunkVault al abrir" checked={s.checkUpdates} onChange={(v) => setSetting("checkUpdates", v)} />
    <Toggle icon="sparkle" label="Avisar si un mod tiene versión nueva" hint="Para mods que bajaste de LaloCF Ports o GameBanana desde la app" checked={s.modUpdates} onChange={(v) => setSetting("modUpdates", v)} />
    <Toggle icon="bell" label="Avisar de mods nuevos en LaloCF Ports" hint="Al abrir la app, si LaloCF subió algo nuevo" checked={s.newModsAlert} onChange={(v) => setSetting("newModsAlert", v)} />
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
    <button class="link-row" onclick={() => replaceState("", { layer: "trash" })}>
      <span class="ic"><Icon name="trash" size={19} /></span>
      <span class="txt"><b>Papelera</b><small>Regresa o borra para siempre lo que borraste</small></span>
      <Icon name="chevron" size={18} />
    </button>
    <button class="link-row" onclick={() => { onClose?.(); setTimeout(() => window.dispatchEvent(new Event("fv-welcome")), 350); }}>
      <span class="ic"><Icon name="info" size={19} /></span>
      <span class="txt"><b>Ver la bienvenida otra vez</b><small>Cómo funciona FunkVault</small></span>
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
    <button class="ver" onclick={tapVersion}>v{updates.current}</button>
  </footer>
</Panel>

<Sheet open={Boolean(moveTo)} onClose={() => !moving && (moveTo = null)} title="¿Mudar la carpeta?">
  {#if moveTo}
    <p class="mv-sub">De <code>{storageBase().replace(app.root, "")}</code> a <code>{storageBase(moveTo.id).replace(app.root, "")}</code>. Se mueve todo: descargas, papelera, respaldos y resultados.</p>
    {#if moveTo.app}<p class="mv-warn"><Icon name="alert" size={15} /> Esta carpeta es de la app: si desinstalas FunkVault, Android la borra con todo adentro.</p>{/if}
    {#if busyDownloads().length}<p class="mv-warn"><Icon name="alert" size={15} /> Tienes {busyDownloads().length} descarga(s) a medias: termínalas o quítalas primero.</p>{/if}
    {#if moveErr}<p class="mv-warn">{moveErr}</p>{/if}
    {#if moving}
      <div class="mv-prog"><Loader size={6} /> {moving.total ? `Copiando ${moving.done} de ${moving.total} archivos…` : "Moviendo…"}</div>
    {:else}
      <div class="mv-row">
        <button class="mv-ghost" onclick={() => (moveTo = null)}>Cancelar</button>
        <button class="mv-go" onclick={doMove} disabled={busyDownloads().length > 0}>Mudar todo</button>
      </div>
    {/if}
  {/if}
</Sheet>

{#if askKey}
  <div class="key-back" role="presentation" onclick={() => (askKey = false)}>
    <!-- svelte-ignore a11y_click_events_have_key_events, a11y_interactive_supports_focus -->
    <div class="key-box pop" role="dialog" aria-label="Clave del Modo creador" onclick={(e) => e.stopPropagation()}>
      <div class="key-ico"><Icon name="lock" size={24} /></div>
      <b>Modo creador</b>
      <small>Escribe tu clave de porter.</small>
      <!-- svelte-ignore a11y_autofocus -->
      <input type="password" bind:value={key} class:bad={keyBad} autofocus placeholder="Clave" oninput={() => (keyBad = false)} onkeydown={(e) => e.key === "Enter" && tryKey()} />
      {#if keyBad}<p class="bad-txt">Clave incorrecta</p>{/if}
      <div class="key-btns">
        <button class="btn-ghost" onclick={() => (askKey = false)}>Cancelar</button>
        <button class="btn-main" onclick={tryKey} disabled={keyBusy || !key.trim()}>{keyBusy ? "Revisando…" : "Abrir"}</button>
      </div>
    </div>
  </div>
{/if}

<style>
  .themes {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(96px, 1fr));
    gap: 8px;
    margin-bottom: 14px;
  }

  .theme {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: 2px;
    padding: 8px 8px 10px;
    border-radius: 16px;
    background: var(--card);
    border: 1.5px solid transparent;
    text-align: left;
  }

  .theme.on {
    border-color: var(--accent);
    box-shadow: 0 0 18px color-mix(in srgb, var(--accent) 35%, transparent);
  }

  .theme b {
    font-size: 0.82rem;
    margin-top: 4px;
  }

  .theme small {
    font-size: 0.66rem;
    color: var(--muted);
    line-height: 1.2;
  }

  .t-prev {
    width: 100%;
    height: 42px;
    border-radius: 10px;
    background: var(--tb);
    border: 1px solid rgba(255, 255, 255, 0.1);
    display: flex;
    flex-direction: column;
    gap: 4px;
    padding: 6px;
  }

  .t-prev i {
    display: block;
    height: 7px;
    border-radius: 4px;
    background: var(--tc);
  }

  .t-prev i:first-child {
    width: 60%;
    background: var(--accent);
  }

  .t-prev i:last-child {
    background: var(--ts);
  }

  .swatch.custom {
    position: relative;
    overflow: hidden;
    background: conic-gradient(#ff5fb0, #facc15, #12fa05, #2ee6ff, #b388ff, #ff5fb0);
  }

  .swatch.custom.on {
    background: var(--a);
  }

  .swatch.custom input {
    position: absolute;
    inset: 0;
    opacity: 0;
    width: 100%;
    height: 100%;
  }

  .key-back {
    position: fixed;
    inset: 0;
    z-index: 120;
    display: grid;
    place-items: center;
    padding: 24px;
    background: rgba(5, 3, 10, 0.75);
    animation: fade 0.2s ease;
  }

  .key-box {
    width: min(340px, 100%);
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 6px;
    padding: 22px 18px 16px;
    border-radius: 24px;
    background: var(--surface);
    border: 1px solid var(--line);
    box-shadow: 0 30px 60px rgba(0, 0, 0, 0.5);
    text-align: center;
  }

  .key-ico {
    width: 52px;
    height: 52px;
    border-radius: 16px;
    display: grid;
    place-items: center;
    margin-bottom: 6px;
    background: linear-gradient(135deg, var(--accent), var(--accent-2));
  }

  .key-box small {
    color: var(--muted);
  }

  .key-box input {
    width: 100%;
    margin-top: 10px;
    padding: 13px;
    border-radius: 14px;
    border: 1px solid var(--line);
    background: rgba(255, 255, 255, 0.05);
    color: var(--text);
    font-size: 1rem;
    text-align: center;
    outline: none;
  }

  .key-box input.bad {
    border-color: #ff6b7a;
    animation: shake 0.35s ease;
  }

  .bad-txt {
    margin: 2px 0 0;
    color: #ff6b7a;
    font-size: 0.8rem;
    font-weight: 700;
  }

  .key-btns {
    width: 100%;
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 8px;
    margin-top: 12px;
  }

  .key-btns button {
    padding: 12px;
    border-radius: 14px;
  }

  @keyframes shake {
    20%, 60% { transform: translateX(-6px); }
    40%, 80% { transform: translateX(6px); }
  }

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

  .locs {
    padding: 6px;
  }

  .loc-intro {
    padding: 8px 10px 4px;
    color: var(--muted);
    font-size: 0.82rem;
    line-height: 1.45;
  }

  .loc {
    display: flex;
    align-items: flex-start;
    gap: 12px;
    width: 100%;
    padding: 12px 10px;
    border-radius: 14px;
    text-align: left;
    color: var(--text);
    background: transparent;
    transition: background 0.2s ease;
  }

  .loc.on {
    background: color-mix(in srgb, var(--accent) 12%, transparent);
  }

  .loc .dot {
    width: 22px;
    height: 22px;
    flex: none;
    margin-top: 1px;
    border-radius: 50%;
    display: grid;
    place-items: center;
    color: #0b0912;
    border: 2px solid var(--line);
    transition: background 0.2s ease, border-color 0.2s ease;
  }

  .loc.on .dot {
    background: var(--accent);
    border-color: var(--accent);
  }

  .lt b {
    display: block;
    font-size: 0.92rem;
  }

  .lt small {
    display: block;
    color: var(--muted);
    font-size: 0.78rem;
    line-height: 1.35;
  }

  .lt code,
  .mv-sub code {
    font-size: 0.72rem;
    color: var(--accent-3);
    word-break: break-all;
  }

  .mv-sub {
    color: var(--muted);
    font-size: 0.88rem;
    line-height: 1.5;
  }

  .mv-warn {
    display: flex;
    gap: 8px;
    margin: 10px 0;
    padding: 10px 12px;
    border-radius: 14px;
    color: #ffd8a8;
    background: rgba(255, 209, 102, 0.1);
    font-size: 0.85rem;
    line-height: 1.45;
  }

  .mv-prog {
    display: flex;
    align-items: center;
    gap: 10px;
    margin-top: 14px;
    font-weight: 600;
  }

  .mv-row {
    display: flex;
    gap: 8px;
    margin-top: 14px;
  }

  .mv-row button {
    flex: 1;
    padding: 13px;
    border-radius: 15px;
    font-weight: 800;
  }

  .mv-ghost {
    color: var(--text);
    background: var(--card);
    border: 1px solid var(--line);
  }

  .mv-go {
    color: #0b0912;
    background: linear-gradient(120deg, var(--accent), var(--accent-3));
    border: 0;
  }

  .mv-go:disabled {
    opacity: 0.4;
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

  .days {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 6px;
    padding: 2px 14px 12px 62px;
    font-size: 0.78rem;
    color: var(--muted);
  }

  .days span {
    width: 100%;
  }

  .days button {
    padding: 6px 10px;
    border-radius: 99px;
    font-weight: 700;
    background: rgba(255, 255, 255, 0.05);
    border: 1px solid var(--line);
  }

  .days button.on {
    color: #0b0912;
    background: var(--accent);
    border-color: transparent;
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
    color: rgba(164, 157, 191, 0.7);
    font-size: 0.72rem;
    margin-top: 2px;
    padding: 2px 10px;
    border-radius: 99px;
    background: rgba(255, 255, 255, 0.05);
  }
</style>
