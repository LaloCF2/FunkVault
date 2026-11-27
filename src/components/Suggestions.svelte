<script>
  import Panel from "./Panel.svelte";
  import Icon from "./Icon.svelte";
  import { api, errorText } from "../lib/api.js";
  import { toast } from "../lib/store.svelte.js";
  import { WEB } from "../lib/config.js";

  let { onClose, onExplore } = $props();

  let logoOk = $state(true);

  function open(url) {
    api.openUrl(url).catch((e) => toast(errorText(e), "error"));
  }

  const tools = [
    { icon: "search", name: "Escanear desde cero", text: "Une y recorta los dibujos de un PNG y genera el XML del personaje" },
    { icon: "wand", name: "Optimizador PNG + XML", text: "Reduce la imagen y ajusta el XML para que siga funcionando" },
    { icon: "image", name: "Compresor de PNG", text: "Menos peso sin cambiar la resolución" },
    { icon: "music", name: "Compresor de audio OGG", text: "Instrumentales y voces más ligeras (beta)" },
    { icon: "tune", name: "Offset Lab", text: "Posiciones, escala, renombrar en lote y vista previa de animaciones" },
    { icon: "gamepad", name: "Psych Live Editor", text: "Acomoda personaje, barra de vida y cámara en vivo (beta)" },
    { icon: "layers", name: "Atlas de Animate a Sparrow", text: "Convierte spritemap.json al XML de FNF (beta)" },
    { icon: "video", name: "Generador de GIF", text: "GIF animados sincronizados con el BPM" },
  ];
</script>

<Panel {onClose} title="Sugerencias" subtitle="Recomendado por LaloCF">
  <section class="hero rise">
    {#if logoOk}
      <img src="{WEB.ports}/assets/images/logo/LaloCF.webp" alt="" onerror={() => (logoOk = false)} />
    {:else}
      <div class="avatar">L</div>
    {/if}
    <div>
      <b>LaloCF</b>
      <small>Ports de FNF optimizados para móvil</small>
    </div>
  </section>

  <article class="card rise" style="--d:60ms; --c:var(--accent-3)">
    <div class="card-head">
      <span class="badge"><Icon name="globe" size={22} /></span>
      <div>
        <h3>FNF' Ports Mobile</h3>
        <small>lalocf-ports.xubi.org</small>
      </div>
    </div>
    <p>La página principal: bases, mods optimizados y scripts, con guías para instalar.</p>
    <div class="chips">
      <span><Icon name="android" size={14} /> Bases</span>
      <span><Icon name="box" size={14} /> Mods</span>
      <span><Icon name="code" size={14} /> Scripts</span>
      <span><Icon name="info" size={14} /> Tutoriales</span>
    </div>
    <div class="btns">
      <button class="btn-main" onclick={() => onExplore?.("ports")}><Icon name="grid" size={18} /> Ver en la app</button>
      <button class="ghost" onclick={() => open(WEB.ports)}><Icon name="external" size={18} /> Abrir la web</button>
    </div>
  </article>

  <article class="card rise" style="--d:120ms; --c:var(--accent-2)">
    <div class="card-head">
      <span class="badge"><Icon name="wand" size={22} /></span>
      <div>
        <h3>Spritesheet Generator FNF'</h3>
        <small>Optimiza PNG, XML y audio desde el navegador</small>
      </div>
    </div>
    <p>Todo se procesa en tu móvil; los archivos no se suben a ningún servidor.</p>
    <ul class="tools">
      {#each tools as t}
        <li>
          <span class="t-ico"><Icon name={t.icon} size={17} /></span>
          <span><b>{t.name}</b><small>{t.text}</small></span>
        </li>
      {/each}
    </ul>
    <div class="btns">
      <button class="btn-main" onclick={() => open(WEB.spritesheet)}><Icon name="external" size={18} /> Abrir herramienta</button>
    </div>
  </article>

  <article class="card rise" style="--d:180ms; --c:#29b6f6">
    <div class="card-head">
      <span class="badge"><Icon name="send" size={22} /></span>
      <div>
        <h3>Canal de Telegram</h3>
        <small>t.me/lalo_cf_mods</small>
      </div>
    </div>
    <p>Avisos de ports nuevos y actualizaciones.</p>
    <div class="btns">
      <button class="ghost" onclick={() => open(WEB.telegram)}><Icon name="external" size={18} /> Unirme</button>
    </div>
  </article>
</Panel>

<style>
  .hero {
    display: flex;
    align-items: center;
    gap: 14px;
    padding: 6px 4px 16px;
  }

  .hero img,
  .avatar {
    width: 58px;
    height: 58px;
    border-radius: 18px;
    object-fit: cover;
    background: linear-gradient(135deg, var(--accent), var(--accent-2));
    box-shadow: 0 0 26px rgba(179, 136, 255, 0.35);
  }

  .avatar {
    display: grid;
    place-items: center;
    font-weight: 900;
    font-size: 1.6rem;
  }

  .hero b {
    display: block;
    font-size: 1.2rem;
  }

  .hero small {
    color: var(--muted);
  }

  .card {
    margin-bottom: 14px;
    padding: 16px;
    border-radius: 22px;
    background:
      linear-gradient(#110e1a, #110e1a) padding-box,
      linear-gradient(150deg, var(--c), transparent 60%) border-box;
    border: 1px solid transparent;
    position: relative;
    overflow: hidden;
  }

  .card::before {
    content: "";
    position: absolute;
    top: -60px;
    right: -60px;
    width: 160px;
    height: 160px;
    border-radius: 50%;
    background: var(--c);
    filter: blur(60px);
    opacity: 0.22;
    pointer-events: none;
  }

  .card-head {
    display: flex;
    align-items: center;
    gap: 12px;
    position: relative;
  }

  .badge {
    width: 46px;
    height: 46px;
    flex: none;
    border-radius: 15px;
    display: grid;
    place-items: center;
    color: var(--c);
    background: color-mix(in srgb, var(--c) 18%, transparent);
  }

  h3 {
    margin: 0;
    font-size: 1.05rem;
  }

  .card-head small {
    color: var(--muted);
    font-size: 0.78rem;
  }

  p {
    position: relative;
    margin: 12px 0;
    color: #d6d0ea;
    font-size: 0.88rem;
    line-height: 1.5;
  }

  .chips {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
  }

  .chips span {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    padding: 5px 10px;
    border-radius: 99px;
    font-size: 0.75rem;
    font-weight: 700;
    background: rgba(255, 255, 255, 0.06);
  }

  .tools {
    list-style: none;
    margin: 0;
    padding: 0;
    display: flex;
    flex-direction: column;
    gap: 8px;
  }

  .tools li {
    display: flex;
    gap: 10px;
    align-items: flex-start;
  }

  .t-ico {
    width: 30px;
    height: 30px;
    flex: none;
    border-radius: 10px;
    display: grid;
    place-items: center;
    color: var(--c);
    background: rgba(255, 255, 255, 0.05);
  }

  .tools b {
    display: block;
    font-size: 0.86rem;
  }

  .tools small {
    color: var(--muted);
    font-size: 0.75rem;
  }

  .btns {
    display: flex;
    gap: 8px;
    margin-top: 14px;
    position: relative;
  }

  .btns button {
    flex: 1;
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 8px;
    padding: 12px;
    border-radius: 14px;
    font-weight: 800;
  }

  .ghost {
    background: rgba(255, 255, 255, 0.07);
    border: 1px solid var(--line);
  }
</style>
