<script>
  let { children } = $props();

  // Flechas de FNF flotando en el fondo (izquierda, abajo, arriba, derecha).
  const arrows = [
    { rot: 0, color: "#c24b99", x: 8, y: 14, size: 54, dur: 16, delay: 0 },
    { rot: 90, color: "#00e5ff", x: 78, y: 9, size: 40, dur: 19, delay: -4 },
    { rot: -90, color: "#12fa05", x: 86, y: 58, size: 62, dur: 22, delay: -9 },
    { rot: 180, color: "#f9393f", x: 4, y: 72, size: 46, dur: 18, delay: -6 },
    { rot: -90, color: "#c24b99", x: 46, y: 88, size: 34, dur: 24, delay: -12 },
    { rot: 90, color: "#12fa05", x: 30, y: 40, size: 28, dur: 20, delay: -3 },
  ];
</script>

<div class="bg" aria-hidden="true">
  <span class="spot s1"></span>
  <span class="spot s2"></span>
  <span class="spot s3"></span>
  {#each arrows as a}
    <svg
      class="arrow"
      viewBox="0 0 100 100"
      style="left:{a.x}%; top:{a.y}%; width:{a.size}px; --r:{a.rot}deg; --dur:{a.dur}s; --delay:{a.delay}s; --c:{a.color}"
    >
      <path d="M50 8 L92 50 L66 50 L66 92 L34 92 L34 50 L8 50 Z" />
    </svg>
  {/each}
  <div class="grid"></div>
</div>

{@render children()}

<style>
  :global(:root) {
    --bg: #07060d;
    --card: rgba(255, 255, 255, 0.045);
    --card-strong: rgba(255, 255, 255, 0.085);
    --card-solid: #13101d;
    --line: rgba(255, 255, 255, 0.08);
    --text: #f6f3ff;
    --muted: #a49dbf;
    --accent: #b388ff;
    --accent-2: #ff5fb0;
    --accent-3: #2ee6ff;
    --fnf-purple: #c24b99;
    --fnf-cyan: #00e5ff;
    --fnf-green: #12fa05;
    --fnf-red: #f9393f;
    --danger: #ff6b7a;
    --ok: #4ade80;
    --warn: #facc15;
    --radius: 22px;
    --ease: cubic-bezier(0.22, 1, 0.36, 1);
    --spring: cubic-bezier(0.34, 1.56, 0.64, 1);
    --top: max(env(safe-area-inset-top), 34px);
    --bottom: max(env(safe-area-inset-bottom), 18px);
    color-scheme: dark;
  }

  :global(*) {
    box-sizing: border-box;
    -webkit-tap-highlight-color: transparent;
  }

  :global(html),
  :global(body) {
    margin: 0;
    padding: 0;
    background: var(--bg);
    color: var(--text);
    font-family: system-ui, -apple-system, "Segoe UI", Roboto, sans-serif;
    -webkit-font-smoothing: antialiased;
    user-select: none;
    -webkit-user-select: none;
    overscroll-behavior: none;
  }

  :global(button) {
    font: inherit;
    color: inherit;
    border: none;
    background: none;
    cursor: pointer;
    transition: transform 0.2s var(--spring), background 0.25s, opacity 0.25s, box-shadow 0.25s;
  }

  :global(button:active) {
    transform: scale(0.95);
  }

  :global(input),
  :global(select) {
    font: inherit;
    user-select: text;
    -webkit-user-select: text;
  }

  /* Tarjeta de vidrio con borde degradado */
  :global(.glass) {
    background:
      linear-gradient(var(--card-solid), var(--card-solid)) padding-box,
      linear-gradient(135deg, rgba(255, 255, 255, 0.16), rgba(255, 255, 255, 0.03) 40%, rgba(255, 255, 255, 0.08)) border-box;
    border: 1px solid transparent;
  }

  /* Botón principal con brillo que cruza */
  :global(.btn-main) {
    position: relative;
    overflow: hidden;
    background: linear-gradient(120deg, var(--accent), var(--accent-2));
    color: #fff;
    font-weight: 800;
    box-shadow: 0 10px 30px rgba(255, 95, 176, 0.3);
  }

  :global(.btn-main::after) {
    content: "";
    position: absolute;
    inset: 0;
    background: linear-gradient(100deg, transparent 30%, rgba(255, 255, 255, 0.35) 50%, transparent 70%);
    transform: translateX(-120%);
    animation: sheen 3.2s ease-in-out infinite;
  }

  @keyframes -global-sheen {
    60%,
    100% {
      transform: translateX(120%);
    }
  }

  :global(.rise) {
    animation: rise 0.6s var(--ease) backwards;
    animation-delay: var(--d, 0ms);
  }

  @keyframes -global-rise {
    from {
      opacity: 0;
      transform: translate3d(0, 24px, 0) scale(0.98);
    }
    to {
      opacity: 1;
      transform: none;
    }
  }

  @keyframes -global-shimmer {
    from {
      background-position: 200% 0;
    }
    to {
      background-position: -200% 0;
    }
  }

  @keyframes -global-spin {
    to {
      transform: rotate(360deg);
    }
  }

  :global(.skel) {
    background: linear-gradient(90deg, var(--card) 0%, var(--card-strong) 50%, var(--card) 100%);
    background-size: 200% 100%;
    animation: shimmer 1.3s linear infinite;
  }

  .bg {
    position: fixed;
    inset: 0;
    overflow: hidden;
    z-index: -1;
    pointer-events: none;
    background: radial-gradient(120% 70% at 50% -10%, #1d1233 0%, var(--bg) 60%);
  }

  .spot {
    position: absolute;
    width: 80vmax;
    height: 80vmax;
    border-radius: 50%;
    filter: blur(80px);
    opacity: 0.22;
    will-change: transform;
  }

  .s1 {
    background: #7c3aed;
    top: -45vmax;
    left: -35vmax;
    animation: sway 20s ease-in-out infinite alternate;
  }

  .s2 {
    background: #db2777;
    bottom: -50vmax;
    right: -40vmax;
    animation: sway 26s ease-in-out infinite alternate-reverse;
  }

  .s3 {
    background: #0891b2;
    top: 35vh;
    left: 45vw;
    width: 50vmax;
    height: 50vmax;
    opacity: 0.12;
    animation: sway 30s ease-in-out infinite alternate;
  }

  @keyframes sway {
    to {
      transform: translate3d(10vw, 8vh, 0) scale(1.15);
    }
  }

  .arrow {
    position: absolute;
    fill: var(--c);
    opacity: 0.09;
    filter: drop-shadow(0 0 12px var(--c));
    transform: rotate(var(--r));
    animation: bob var(--dur) ease-in-out infinite;
    animation-delay: var(--delay);
  }

  @keyframes bob {
    0%,
    100% {
      transform: rotate(var(--r)) translate3d(0, 0, 0);
    }
    50% {
      transform: rotate(calc(var(--r) + 8deg)) translate3d(0, -26px, 0);
    }
  }

  .grid {
    position: absolute;
    inset: 0;
    background-image:
      linear-gradient(rgba(255, 255, 255, 0.025) 1px, transparent 1px),
      linear-gradient(90deg, rgba(255, 255, 255, 0.025) 1px, transparent 1px);
    background-size: 44px 44px;
    mask-image: radial-gradient(ellipse at 50% 0%, #000 10%, transparent 70%);
    -webkit-mask-image: radial-gradient(ellipse at 50% 0%, #000 10%, transparent 70%);
  }

  @media (prefers-reduced-motion: reduce) {
    .spot,
    .arrow,
    :global(.rise),
    :global(.btn-main::after) {
      animation: none !important;
    }
  }

  /* Ajuste "Animaciones" apagado */
  :global(html.reduce-motion *),
  :global(html.reduce-motion *::before),
  :global(html.reduce-motion *::after) {
    animation-duration: 0.001ms !important;
    animation-iteration-count: 1 !important;
    animation-delay: 0ms !important;
    transition-duration: 0.001ms !important;
  }

  /* Ajuste "Fondo con flechas" apagado */
  :global(html.no-bg) .arrow,
  :global(html.no-bg) .grid {
    display: none;
  }
</style>
