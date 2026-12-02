<script>
  // Ícono de descarga animado (el #5 de "Icons"): la flecha gira sobre la línea,
  // cae hacia abajo y rebota mientras baja el archivo.
  let { size = 22, active = true, stroke = 2.2, progress = null } = $props();
</script>

<svg class="dl" class:active viewBox="0 0 24 24" width={size} height={size} fill="none" stroke="currentColor" stroke-width={stroke} stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
  <g class="arrow"><path d="M12 4.5v10m0 0l-4-4m4 4l4-4" /></g>
  <path class="base" d="M5 20h14" />
  {#if progress !== null}
    <path class="fill" d="M5 20h14" style="stroke-dasharray:14; stroke-dashoffset:{14 - Math.max(0, Math.min(1, progress)) * 14}" />
  {/if}
</svg>

<style>
  .dl {
    display: block;
    flex: none;
    overflow: visible;
  }

  .arrow {
    transform-origin: 12px 10px;
    transform-box: view-box;
  }

  .active .arrow {
    animation: turn 2.2s cubic-bezier(0.65, 0, 0.35, 1) infinite;
  }

  .fill {
    stroke: var(--accent-3, #2ee6ff);
    transition: stroke-dashoffset 0.4s ease;
  }

  .active .base {
    animation: press 2.2s ease-in-out infinite;
    transform-origin: 12px 20px;
    transform-box: view-box;
  }

  /* arriba → derecha → abajo (cae y rebota) → vuelve */
  @keyframes turn {
    0% {
      transform: rotate(180deg) translateY(0);
    }
    16% {
      transform: rotate(270deg) translateY(0);
    }
    32% {
      transform: rotate(360deg) translateY(0);
    }
    40% {
      transform: rotate(360deg) translateY(2.6px);
    }
    48% {
      transform: rotate(360deg) translateY(0);
    }
    56% {
      transform: rotate(360deg) translateY(1.6px);
    }
    66% {
      transform: rotate(360deg) translateY(0);
    }
    84% {
      transform: rotate(450deg) translateY(0);
    }
    100% {
      transform: rotate(540deg) translateY(0);
    }
  }

  @keyframes press {
    0%,
    36%,
    60%,
    100% {
      transform: scaleX(1);
    }
    42% {
      transform: scaleX(0.82);
    }
    52% {
      transform: scaleX(1.06);
    }
  }
</style>
