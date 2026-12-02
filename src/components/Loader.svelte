<script>
  // Cargador de tres puntos que crecen en ola (el #4 de "Dots").
  let { size = 8, color = "currentColor", label = "" } = $props();
</script>

<span class="loader" style="--s:{size}px; --c:{color}" role="status" aria-label={label || "Cargando"}>
  <i></i><i></i><i></i>
  {#if label}<span class="lbl">{label}</span>{/if}
</span>

<style>
  .loader {
    display: inline-flex;
    align-items: center;
    gap: calc(var(--s) * 0.55);
    height: calc(var(--s) * 2.2);
    color: var(--c);
  }

  i {
    width: var(--s);
    height: var(--s);
    border-radius: 50%;
    background: currentColor;
    transform: scale(0.55);
    opacity: 0.45;
    animation: wave 1.05s cubic-bezier(0.45, 0, 0.55, 1) infinite;
  }

  i:nth-child(2) {
    animation-delay: 0.14s;
  }

  i:nth-child(3) {
    animation-delay: 0.28s;
  }

  @keyframes wave {
    0%,
    70%,
    100% {
      transform: scale(0.55);
      opacity: 0.45;
    }
    30% {
      transform: scale(1.15);
      opacity: 1;
    }
  }

  .lbl {
    margin-left: 8px;
    font-size: 0.85rem;
    font-weight: 600;
    color: var(--muted);
  }

  :global(html.reduce-motion) i {
    animation: wave 1.05s cubic-bezier(0.45, 0, 0.55, 1) infinite !important;
    animation-duration: 1.05s !important;
    animation-iteration-count: infinite !important;
  }
</style>
