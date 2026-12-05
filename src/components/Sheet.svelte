<script>
  // Hoja inferior (bottom sheet).
  // - Se arrastra desde la barrita o el título: hacia abajo la cierra, hacia arriba la agranda.
  // - Si el contenido es largo, al llegar arriba del scroll también se puede jalar para cerrar.
  // - El botón atrás de Android la cierra (solo esta).
  import { fade } from "svelte/transition";
  import { cubicOut } from "svelte/easing";
  import { onBack } from "../lib/back.js";
  import { motion } from "../lib/store.svelte.js";
  import { haptic } from "../lib/haptics.js";

  let { open = false, onClose, title = "", subtitle = "", expandable = true, children, footer } = $props();

  let sheet = $state(null);
  let body = $state(null);
  let dy = $state(0); // desplazamiento mientras se arrastra (+ abajo, - arriba)
  let full = $state(false);
  let dragging = $state(false);
  let startY = 0;
  let lastY = 0;
  let lastT = 0;
  let velocity = 0;
  let fromBody = false;
  let decided = false;

  $effect(() => {
    if (open) {
      full = false;
      dy = 0;
      return onBack(() => onClose?.());
    }
  });

  function begin(y, inBody) {
    startY = lastY = y;
    lastT = performance.now();
    velocity = 0;
    fromBody = inBody;
    decided = !inBody;
    dragging = !inBody;
  }

  function track(y) {
    if (fromBody && !decided) {
      const d = y - startY;
      if (Math.abs(d) < 6) return;
      decided = true;
      // Desde el contenido solo se arrastra si ya está arriba del todo y jalas hacia abajo.
      if (d > 0 && (body?.scrollTop ?? 0) <= 0) {
        dragging = true;
        startY = y;
      } else {
        return;
      }
    }
    if (!dragging) return;
    const now = performance.now();
    velocity = (y - lastY) / Math.max(1, now - lastT);
    lastY = y;
    lastT = now;
    let d = y - startY;
    // Hacia arriba: solo si se puede agrandar, con resistencia.
    if (d < 0) d = expandable && !full ? d * 0.6 : d * 0.18;
    dy = d;
  }

  function end() {
    if (!dragging) {
      fromBody = false;
      return;
    }
    dragging = false;
    const h = sheet?.offsetHeight || 400;
    if (dy > h * 0.3 || velocity > 0.75) {
      haptic();
      onClose?.();
    } else if (expandable && !full && (dy < -60 || velocity < -0.6)) {
      full = true;
      haptic();
    } else if (full && dy > 80) {
      full = false;
    }
    dy = 0;
  }

  // Eventos táctiles (se usan touch y no pointer para poder cancelar el scroll del contenido).
  const ts = (inBody) => (e) => begin(e.touches[0].clientY, inBody);
  const tm = (e) => track(e.touches[0].clientY);

  function slideUp(node) {
    return {
      duration: motion(420),
      easing: cubicOut,
      css: (t) => `transform: translate3d(0, ${(1 - t) * 105}%, 0)`,
    };
  }
</script>

{#if open}
  <button class="scrim" style="--fade:{Math.max(0, 1 - dy / 500)}" transition:fade={{ duration: motion(220) }} onclick={onClose} aria-label="Cerrar"></button>
  <div
    class="sheet"
    class:full
    class:dragging
    bind:this={sheet}
    style="--dy:{dy}px"
    role="dialog"
    aria-label={title || "Opciones"}
    transition:slideUp
  >
    <!-- svelte-ignore a11y_no_static_element_interactions -->
    <div class="handle" ontouchstart={ts(false)} ontouchmove={tm} ontouchend={end} ontouchcancel={end}>
      <div class="grip"></div>
      {#if title}<h3>{title}</h3>{/if}
      {#if subtitle}<p class="sub">{subtitle}</p>{/if}
    </div>
    <!-- svelte-ignore a11y_no_static_element_interactions -->
    <div class="body" bind:this={body} ontouchstart={ts(true)} ontouchmove={tm} ontouchend={end} ontouchcancel={end}>
      {@render children?.()}
    </div>
    {#if footer}<div class="foot">{@render footer()}</div>{/if}
  </div>
{/if}

<style>
  .scrim {
    position: fixed;
    inset: 0;
    z-index: 30;
    background: rgba(4, 2, 10, 0.6);
    backdrop-filter: blur(3px);
    -webkit-backdrop-filter: blur(3px);
    border-radius: 0;
    opacity: var(--fade);
  }

  .scrim:active {
    transform: none;
  }

  .sheet {
    position: fixed;
    left: 0;
    right: 0;
    bottom: 0;
    z-index: 31;
    max-height: 86vh;
    display: flex;
    flex-direction: column;
    border-radius: 28px 28px 0 0;
    background:
      radial-gradient(120% 60% at 50% 0%, color-mix(in srgb, var(--accent) 10%, transparent), transparent 60%),
      var(--surface);
    border-top: 1px solid rgba(255, 255, 255, 0.1);
    box-shadow: 0 -24px 60px rgba(0, 0, 0, 0.55);
    transform: translate3d(0, max(var(--dy), -40px), 0);
    transition:
      transform 0.45s var(--spring),
      max-height 0.45s var(--ease),
      border-radius 0.45s var(--ease);
    will-change: transform;
  }

  .sheet.dragging {
    transition: max-height 0.45s var(--ease);
  }

  .sheet.full {
    max-height: calc(100vh - var(--top));
    border-radius: 22px 22px 0 0;
  }

  .handle {
    flex: none;
    padding: 10px 20px 0;
    touch-action: none;
  }

  .grip {
    width: 44px;
    height: 5px;
    border-radius: 9px;
    background: rgba(255, 255, 255, 0.22);
    margin: 0 auto 14px;
    transition: width 0.3s var(--spring), background 0.3s;
  }

  .sheet.dragging .grip {
    width: 58px;
    background: var(--accent);
  }

  h3 {
    margin: 0 0 12px;
    font-size: 1.15rem;
    line-height: 1.25;
  }

  .sub {
    margin: -6px 0 12px;
    color: var(--muted);
    font-size: 0.85rem;
  }

  .body {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    overscroll-behavior: contain;
    padding: 0 20px calc(var(--bottom) + 16px);
  }

  .foot {
    flex: none;
    padding: 10px 20px calc(var(--bottom) + 12px);
    border-top: 1px solid var(--line);
    background: #17131f;
  }

  .body:has(+ .foot) {
    padding-bottom: 12px;
  }

  /* En tablets la hoja no ocupa todo el ancho. */
  @media (min-width: 760px) {
    .sheet {
      left: 50%;
      right: auto;
      width: min(640px, 92vw);
      margin-left: calc(min(640px, 92vw) / -2);
    }
  }
</style>
