<script>
  // Bienvenida + cómo funciona la app (sale una sola vez).
  // A quien viene de una versión anterior también le sale, con lo nuevo de esta versión.
  import { fade } from "svelte/transition";
  import Icon from "./Icon.svelte";
  import DownloadAnim from "./DownloadAnim.svelte";
  import { motion } from "../lib/store.svelte.js";
  import { onBack } from "../lib/back.js";
  import { haptic } from "../lib/haptics.js";

  let { onDone, upgraded = false, version = "" } = $props();

  let step = $state(0);
  let dx = $state(0);
  let dragging = $state(false);
  let sx = 0;
  let sy = 0;
  let dir = null;

  const slides = [
    { key: "hello", title: "¡Bienvenido a FunkVault!", text: "Tu bóveda de mods de Friday Night Funkin' en el celular. Ordena, descarga e instala sin andar dando vueltas." },
    { key: "engines", title: "Tus motores, en orden", text: "Encuentro solito tus motores (Psych, P-Slice, NovaFlare, Codename…). Prende y apaga mods con un toque, desliza para borrar y mantén presionado para elegir varios." },
    { key: "download", title: "Descarga e instala solito", text: "Busca en LaloCF Ports y GameBanana, o pega un enlace de MediaFire, Drive o GitHub. Baja en segundo plano y lo puedes pausar." },
    { key: "care", title: "Tus mods, siempre a salvo", text: "Revisa y repara scripts y archivos dañados. Si borras algo sin querer, tócale «Deshacer» o sácalo de la Papelera." },
  ];

  const news = ["Barra nueva con animación", "Papelera con «Deshacer»", "Pausar y reanudar descargas", "Desliza, jala para actualizar y elige varios", "Reparar scripts más preciso", "Favoritos y aviso de actualizaciones"];

  $effect(() => onBack(() => (step > 0 ? go(step - 1) : true)));

  function go(i) {
    const n = Math.max(0, Math.min(slides.length - 1, i));
    if (n !== step) haptic();
    step = n;
  }

  function next() {
    if (step < slides.length - 1) go(step + 1);
    else finish();
  }

  function finish() {
    haptic("confirm");
    onDone?.();
  }

  function down(e) {
    sx = e.clientX;
    sy = e.clientY;
    dir = null;
  }
  function move(e) {
    if (e.buttons === 0 && e.pointerType === "mouse") return;
    const mx = e.clientX - sx;
    const my = e.clientY - sy;
    if (dir === null && (Math.abs(mx) > 8 || Math.abs(my) > 8)) dir = Math.abs(mx) > Math.abs(my) ? "h" : "v";
    if (dir !== "h") return;
    dragging = true;
    let d = mx;
    if ((step === 0 && d > 0) || (step === slides.length - 1 && d < 0)) d *= 0.25;
    dx = d;
  }
  function up() {
    if (dragging) {
      if (dx < -60) go(step + 1);
      else if (dx > 60) go(step - 1);
    }
    dragging = false;
    dx = 0;
    dir = null;
  }
</script>

<div class="welcome" transition:fade={{ duration: motion(300) }}>
  <div class="glow g{step}"></div>
  <header>
    <span class="brand">Funk<b>Vault</b></span>
    {#if step < slides.length - 1}<button class="skip" onclick={finish}>Saltar</button>{/if}
  </header>

  <div class="track" class:dragging style="--i:{step}; --dx:{dx}px" onpointerdown={down} onpointermove={move} onpointerup={up} onpointercancel={up} role="presentation">
    {#each slides as s, i}
      <section class="slide" class:on={step === i} aria-hidden={step !== i}>
        <div class="art">
          {#if s.key === "hello"}
            <div class="orbit">
              {#each [0, 90, -90, 180] as r, k}
                <svg class="o-arrow" viewBox="0 0 100 100" style="--r:{r}deg; --k:{k}; --c:{['#c24b99', '#00e5ff', '#12fa05', '#f9393f'][k]}">
                  <path d="M50 8 L92 50 L66 50 L66 92 L34 92 L34 50 L8 50 Z" />
                </svg>
              {/each}
              <div class="logo">
                <svg viewBox="0 0 100 100" width="54" height="54"><path d="M50 8 L92 50 L66 50 L66 92 L34 92 L34 50 L8 50 Z" fill="#fff" /></svg>
              </div>
            </div>
          {:else if s.key === "engines"}
            <div class="mock">
              {#each ["VS Hex", "Mid-Fight Masses", "Doki Doki Takeover"] as m, k}
                <div class="m-row" style="--k:{k}">
                  <span class="m-ico" style="--c:{['#c084fc', '#ff5fb0', '#2ee6ff'][k]}">{m[0]}</span>
                  <span class="m-txt"><b>{m}</b><i></i></span>
                  <span class="m-sw" class:on={k !== 1}><span></span></span>
                </div>
              {/each}
            </div>
          {:else if s.key === "download"}
            <div class="dl-art">
              <div class="dl-ball"><DownloadAnim size={54} stroke={2} /></div>
              <div class="chips">
                <span>LaloCF Ports</span><span>GameBanana</span><span>MediaFire</span><span>Drive</span><span>GitHub</span>
              </div>
              <div class="bar"><i></i></div>
            </div>
          {:else}
            <div class="care">
              <div class="shield"><Icon name="shield" size={50} stroke={1.8} /></div>
              <div class="pill-undo"><Icon name="trash" size={15} /> Mod borrado <b><Icon name="undo" size={14} stroke={2.6} /> Deshacer</b></div>
            </div>
          {/if}
        </div>
        <h1>{s.title}</h1>
        <p>{s.text}</p>
        {#if s.key === "hello" && upgraded}
          <div class="news">
            <b><Icon name="sparkle" size={15} /> Novedades de la v{version}</b>
            <ul>
              {#each news as n}<li>{n}</li>{/each}
            </ul>
          </div>
        {/if}
      </section>
    {/each}
  </div>

  <footer>
    <div class="dots">
      {#each slides as _, i}
        <button class:on={step === i} onclick={() => go(i)} aria-label="Paso {i + 1}"></button>
      {/each}
    </div>
    <button class="next btn-main" onclick={next}>
      {step === slides.length - 1 ? "¡Empezar!" : "Siguiente"}
      <Icon name={step === slides.length - 1 ? "check" : "arrowRight"} size={19} stroke={2.6} />
    </button>
  </footer>
</div>

<style>
  .welcome {
    position: fixed;
    inset: 0;
    z-index: 200;
    display: flex;
    flex-direction: column;
    padding: var(--top) 0 calc(var(--bottom) + 10px);
    background: #08060f;
    overflow: hidden;
  }

  .glow {
    position: absolute;
    inset: -20% -30% auto;
    height: 70%;
    border-radius: 50%;
    filter: blur(70px);
    opacity: 0.5;
    transition: background 0.8s var(--ease);
    pointer-events: none;
  }

  .g0 {
    background: radial-gradient(circle, #7c3aed, transparent 65%);
  }
  .g1 {
    background: radial-gradient(circle, #db2777, transparent 65%);
  }
  .g2 {
    background: radial-gradient(circle, #0891b2, transparent 65%);
  }
  .g3 {
    background: radial-gradient(circle, #16a34a, transparent 65%);
  }

  header {
    position: relative;
    display: flex;
    justify-content: space-between;
    align-items: center;
    padding: 10px 22px;
  }

  .brand {
    font-weight: 900;
    font-size: 1.2rem;
  }

  .brand b {
    background: linear-gradient(90deg, var(--accent), var(--accent-2));
    -webkit-background-clip: text;
    background-clip: text;
    color: transparent;
  }

  .skip {
    padding: 8px 14px;
    border-radius: 12px;
    color: var(--muted);
    font-weight: 700;
    background: rgba(255, 255, 255, 0.06);
  }

  .track {
    position: relative;
    flex: 1;
    display: flex;
    width: 100%;
    touch-action: pan-y;
    transform: translate3d(calc(var(--i) * -100% + var(--dx)), 0, 0);
    transition: transform 0.6s var(--ease);
  }

  .track.dragging {
    transition: none;
  }

  .slide {
    flex: 0 0 100%;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    padding: 0 28px;
    text-align: center;
    overflow-y: auto;
    opacity: 0.25;
    transform: scale(0.94);
    transition:
      opacity 0.5s,
      transform 0.6s var(--ease);
  }

  .slide.on {
    opacity: 1;
    transform: none;
  }

  h1 {
    margin: 26px 0 10px;
    font-size: 1.7rem;
    font-weight: 900;
    letter-spacing: -0.5px;
  }

  p {
    margin: 0;
    max-width: 360px;
    color: var(--muted);
    line-height: 1.55;
  }

  .art {
    height: 230px;
    display: grid;
    place-items: center;
  }

  /* 1: logo con flechas en órbita */
  .orbit {
    position: relative;
    width: 200px;
    height: 200px;
    display: grid;
    place-items: center;
  }

  .logo {
    width: 104px;
    height: 104px;
    border-radius: 32px;
    display: grid;
    place-items: center;
    background: linear-gradient(135deg, var(--accent), var(--accent-2));
    box-shadow: 0 20px 60px color-mix(in srgb, var(--accent-2) 50%, transparent);
    animation: breathe 2.6s ease-in-out infinite;
  }

  @keyframes breathe {
    50% {
      transform: scale(1.07) rotate(-4deg);
    }
  }

  .o-arrow {
    position: absolute;
    left: 50%;
    top: 50%;
    width: 30px;
    margin: -15px;
    fill: var(--c);
    filter: drop-shadow(0 0 10px var(--c));
    animation: spin-orbit 9s linear infinite;
    animation-delay: calc(var(--k) * -2.25s);
  }

  @keyframes spin-orbit {
    from {
      transform: rotate(0deg) translateX(94px) rotate(0deg) rotate(var(--r));
    }
    to {
      transform: rotate(360deg) translateX(94px) rotate(-360deg) rotate(var(--r));
    }
  }

  /* 2: lista de mods */
  .mock {
    width: min(300px, 82vw);
    display: flex;
    flex-direction: column;
    gap: 10px;
  }

  .m-row {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 10px;
    border-radius: 16px;
    background: rgba(255, 255, 255, 0.05);
    border: 1px solid var(--line);
    animation: slidein 0.7s var(--ease) backwards;
    animation-delay: calc(var(--k) * 120ms + 150ms);
  }

  .m-row:nth-child(2) {
    animation:
      slidein 0.7s var(--ease) backwards 270ms,
      swipehint 3.4s var(--ease) infinite 1.4s;
  }

  @keyframes slidein {
    from {
      opacity: 0;
      transform: translateX(40px);
    }
  }

  @keyframes swipehint {
    0%,
    55%,
    100% {
      transform: none;
    }
    25%,
    35% {
      transform: translateX(-70px);
    }
  }

  .m-ico {
    width: 38px;
    height: 38px;
    border-radius: 12px;
    display: grid;
    place-items: center;
    font-weight: 900;
    color: #0b0912;
    background: var(--c);
  }

  .m-txt {
    flex: 1;
    text-align: left;
  }

  .m-txt b {
    display: block;
    font-size: 0.85rem;
  }

  .m-txt i {
    display: block;
    width: 60%;
    height: 6px;
    margin-top: 6px;
    border-radius: 4px;
    background: rgba(255, 255, 255, 0.1);
  }

  .m-sw {
    width: 44px;
    height: 26px;
    border-radius: 99px;
    position: relative;
    background: rgba(255, 255, 255, 0.15);
  }

  .m-sw span {
    position: absolute;
    top: 3px;
    left: 3px;
    width: 20px;
    height: 20px;
    border-radius: 50%;
    background: #fff;
    transition: transform 0.4s var(--spring);
  }

  .m-sw.on {
    background: linear-gradient(120deg, var(--accent), var(--accent-2));
  }

  .m-sw.on span {
    transform: translateX(18px);
  }

  /* 3: descargas */
  .dl-art {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 18px;
  }

  .dl-ball {
    width: 110px;
    height: 110px;
    border-radius: 50%;
    display: grid;
    place-items: center;
    color: #fff;
    background: linear-gradient(135deg, var(--accent-3), var(--accent));
    box-shadow: 0 20px 60px color-mix(in srgb, var(--accent-3) 45%, transparent);
  }

  .chips {
    display: flex;
    flex-wrap: wrap;
    justify-content: center;
    gap: 6px;
    max-width: 300px;
  }

  .chips span {
    padding: 5px 10px;
    border-radius: 99px;
    font-size: 0.75rem;
    font-weight: 700;
    background: rgba(255, 255, 255, 0.07);
    border: 1px solid var(--line);
  }

  .bar {
    width: 220px;
    height: 8px;
    border-radius: 99px;
    background: rgba(255, 255, 255, 0.08);
    overflow: hidden;
  }

  .bar i {
    display: block;
    height: 100%;
    border-radius: 99px;
    background: linear-gradient(90deg, var(--accent-3), var(--accent), var(--accent-2));
    animation: fill 3s var(--ease) infinite;
  }

  @keyframes fill {
    from {
      width: 4%;
    }
    80%,
    to {
      width: 100%;
    }
  }

  /* 4: cuidar */
  .care {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 22px;
  }

  .shield {
    width: 110px;
    height: 110px;
    border-radius: 34px;
    display: grid;
    place-items: center;
    color: #fff;
    background: linear-gradient(135deg, #22c55e, var(--accent-3));
    box-shadow: 0 20px 60px rgba(34, 197, 94, 0.4);
    animation: breathe 2.6s ease-in-out infinite;
  }

  .pill-undo {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 9px 9px 9px 14px;
    border-radius: 16px;
    font-size: 0.85rem;
    background: rgba(28, 23, 41, 0.97);
    border: 1px solid rgba(179, 136, 255, 0.45);
    animation: slidein 0.8s var(--spring) backwards 0.3s;
  }

  .pill-undo b {
    display: flex;
    align-items: center;
    gap: 4px;
    padding: 6px 10px;
    border-radius: 10px;
    color: #fff;
    background: linear-gradient(120deg, var(--accent), var(--accent-2));
  }

  .news {
    margin-top: 18px;
    width: min(340px, 100%);
    padding: 14px 16px;
    border-radius: 18px;
    text-align: left;
    background: rgba(255, 255, 255, 0.05);
    border: 1px solid color-mix(in srgb, var(--accent) 40%, transparent);
  }

  .news b {
    display: flex;
    align-items: center;
    gap: 6px;
    color: var(--accent);
  }

  .news ul {
    margin: 8px 0 0;
    padding-left: 18px;
    color: var(--muted);
    font-size: 0.85rem;
    line-height: 1.6;
  }

  footer {
    position: relative;
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 16px;
    padding: 12px 22px 0;
  }

  .dots {
    display: flex;
    gap: 7px;
  }

  .dots button {
    width: 8px;
    height: 8px;
    padding: 0;
    border-radius: 99px;
    background: rgba(255, 255, 255, 0.2);
    transition:
      width 0.4s var(--spring),
      background 0.3s;
  }

  .dots button.on {
    width: 26px;
    background: linear-gradient(90deg, var(--accent), var(--accent-2));
  }

  .next {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 15px 22px;
    border-radius: 18px;
    font-size: 1rem;
  }
</style>
