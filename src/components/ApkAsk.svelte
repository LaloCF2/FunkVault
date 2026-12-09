<script>
  // Antes de instalar un APK: qué es (nombre, versión, ícono), si es un juego de FNF o una app normal
  // y si ya lo tienes. Un APK nunca se importa como mod: solo se instala.
  import Sheet from "./Sheet.svelte";
  import Icon from "./Icon.svelte";
  import Loader from "./Loader.svelte";
  import { apkAsk, confirmApk } from "../lib/importer.svelte.js";
  import { formatBytes } from "../lib/api.js";

  const ENGINE = { psych: "Psych Engine", codename: "Codename Engine", pslice: "P-Slice", nova: "NovaFlare", vslice: "FNF oficial" };

  let info = $derived(apkAsk.info);
  let kind = $derived(apkAsk.kind);
  let name = $derived(info?.label || apkAsk.path.split("/").pop());
  let same = $derived(info?.installed && info.installed === info.version);
  let older = $derived(info?.installed && info.version && info.installed !== info.version);
</script>

<Sheet open={apkAsk.open} onClose={() => (apkAsk.open = false)} title="Instalar APK" expandable={false}>
  {#if apkAsk.loading}
    <div class="center"><Loader label="Revisando el APK…" /></div>
  {:else}
    <div class="head">
      {#if info?.icon}<img src={info.icon} alt="" />{:else}<span class="ph"><Icon name="android" size={26} /></span>{/if}
      <div>
        <b>{name}</b>
        <small>{info?.package || ""}{info?.version ? ` · v${info.version}` : ""}</small>
      </div>
    </div>

    {#if apkAsk.error}
      <p class="note bad"><Icon name="alert" size={15} /> {apkAsk.error}</p>
    {:else}
      {#if kind?.game}
        <p class="note ok"><Icon name="check" size={15} /> Es un juego de FNF{kind.engine ? ` (parece ${ENGINE[kind.engine] || kind.engine})` : ""}. Ábrelo una vez después de instalarlo y su carpeta aparece sola en Motores.</p>
      {:else if kind}
        <p class="note"><Icon name="info" size={15} /> Es una app normal, no una base de FNF. Solo se instala.</p>
      {/if}
      {#if same}
        <p class="note"><Icon name="info" size={15} /> Ya tienes esta misma versión instalada.</p>
      {:else if older}
        <p class="note"><Icon name="refresh" size={15} /> Tienes la v{info.installed}: se actualiza a la v{info.version} (tus mods y partidas se quedan).</p>
      {/if}
    {/if}

    <div class="row">
      <button class="ghost" onclick={() => (apkAsk.open = false)}>Cancelar</button>
      <button class="go" onclick={confirmApk} disabled={Boolean(apkAsk.error)}><Icon name="android" size={17} /> {older ? "Actualizar" : same ? "Reinstalar" : "Instalar"}</button>
    </div>
    <p class="hint">Un APK no se importa como mod: es el juego o app en sí.</p>
  {/if}
</Sheet>

<style>
  .center {
    display: grid;
    place-items: center;
    padding: 30px 0;
  }

  .head {
    display: flex;
    gap: 14px;
    align-items: center;
    margin-bottom: 12px;
  }

  .head img,
  .ph {
    width: 58px;
    height: 58px;
    flex: none;
    border-radius: 16px;
    animation: pop 0.45s cubic-bezier(0.2, 1.4, 0.4, 1);
  }

  .ph {
    display: grid;
    place-items: center;
    color: #0b0912;
    background: var(--accent-3);
  }

  @keyframes pop {
    from {
      transform: scale(0.6);
      opacity: 0;
    }
  }

  .head b {
    display: block;
    font-size: 1.05rem;
  }

  .head small {
    color: var(--muted);
    font-size: 0.8rem;
    word-break: break-all;
  }

  .note {
    display: flex;
    gap: 8px;
    align-items: flex-start;
    margin: 8px 0;
    padding: 10px 12px;
    border-radius: 14px;
    background: var(--card);
    font-size: 0.86rem;
    line-height: 1.45;
  }

  .note.ok {
    background: rgba(91, 228, 155, 0.1);
  }

  .note.bad {
    color: #ffb3c0;
    background: rgba(255, 107, 129, 0.1);
  }

  .row {
    display: flex;
    gap: 8px;
    margin-top: 14px;
  }

  .row button {
    flex: 1;
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 6px;
    padding: 13px;
    border-radius: 15px;
    font-weight: 800;
  }

  .ghost {
    color: var(--text);
    background: var(--card);
    border: 1px solid var(--line);
  }

  .go {
    color: #0b0912;
    background: linear-gradient(120deg, var(--accent), var(--accent-3));
    border: 0;
  }

  .go:disabled {
    opacity: 0.4;
  }

  .hint {
    margin-top: 10px;
    text-align: center;
    color: var(--muted);
    font-size: 0.76rem;
  }
</style>
