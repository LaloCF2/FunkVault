<script>
  // Fila que se desliza a los lados (swipe actions).
  // right = acción al deslizar hacia la derecha (aparece a la izquierda),
  // left = acción al deslizar hacia la izquierda (aparece a la derecha).
  // Cada acción: { icon, label, color, run, remove } — `remove` hace que la fila salga volando.
  import Icon from "./Icon.svelte";
  import { haptic } from "../lib/haptics.js";

  let { left = null, right = null, disabled = false, children } = $props();

  let row = $state(null);
  let dx = $state(0);
  let dragging = $state(false);
  let gone = $state(false);
  let sx = 0;
  let sy = 0;
  let dir = null; // "h" | "v"
  let armed = false;
  let moved = false;
  let pid = null;

  const LIMIT = 0.32; // parte del ancho para que cuente

  function down(e) {
    if (disabled || gone || (e.button && e.button !== 0)) return;
    sx = e.clientX;
    sy = e.clientY;
    dir = null;
    armed = false;
    moved = false;
    pid = e.pointerId;
  }

  function move(e) {
    if (pid !== e.pointerId) return;
    const mx = e.clientX - sx;
    const my = e.clientY - sy;
    if (dir === null) {
      if (Math.abs(mx) < 10 && Math.abs(my) < 10) return;
      dir = Math.abs(mx) > Math.abs(my) * 1.2 ? "h" : "v";
      if (dir === "h") {
        dragging = true;
        row?.setPointerCapture?.(e.pointerId);
      }
    }
    if (dir !== "h") return;
    moved = true;
    let d = mx;
    if (d > 0 && !right) d *= 0.15;
    if (d < 0 && !left) d *= 0.15;
    dx = d;
    const w = row?.offsetWidth || 320;
    const on = Math.abs(d) > w * LIMIT && ((d > 0 && right) || (d < 0 && left));
    if (on !== armed) {
      armed = on;
      if (on) haptic();
    }
  }

  function up(e) {
    if (pid !== e.pointerId) return;
    pid = null;
    if (!dragging) return;
    dragging = false;
    const action = dx > 0 ? right : left;
    if (armed && action) {
      const w = row?.offsetWidth || 320;
      haptic("confirm");
      if (action.remove) {
        gone = true;
        dx = Math.sign(dx) * (w + 40);
        setTimeout(() => action.run?.(), 220);
        // Si la acción se deshace, la fila vuelve sola.
        setTimeout(() => {
          gone = false;
          dx = 0;
        }, 700);
      } else {
        dx = 0;
        action.run?.();
      }
    } else {
      dx = 0;
    }
    armed = false;
  }

  function click(e) {
    // Un deslizamiento no cuenta como toque.
    if (moved) {
      e.stopPropagation();
      e.preventDefault();
      moved = false;
    }
  }

  let side = $derived(dx > 0 ? right : dx < 0 ? left : null);
  let progress = $derived(Math.min(Math.abs(dx) / ((row?.offsetWidth || 320) * LIMIT), 1));
</script>

<div class="swipe" class:gone>
  {#if side}
    <div class="behind" class:to-right={dx > 0} class:on={progress >= 1} style="--c:{side.color || 'var(--accent)'}; --p:{progress}">
      <span class="act">
        <Icon name={side.icon} size={20} stroke={2.4} />
        <b>{side.label}</b>
      </span>
    </div>
  {/if}
  <div
    class="front"
    class:dragging
    bind:this={row}
    style="--dx:{dx}px"
    onpointerdown={down}
    onpointermove={move}
    onpointerup={up}
    onpointercancel={up}
    onclickcapture={click}
    role="presentation"
  >
    {@render children?.()}
  </div>
</div>

<style>
  .swipe {
    position: relative;
    border-radius: 18px;
    transition: opacity 0.25s;
  }

  .swipe.gone {
    opacity: 0.4;
  }

  .front {
    position: relative;
    z-index: 1;
    touch-action: pan-y;
    transform: translate3d(var(--dx), 0, 0);
    transition: transform 0.42s var(--spring);
  }

  .front.dragging {
    transition: none;
  }

  .behind {
    position: absolute;
    inset: 1px;
    border-radius: 18px;
    display: flex;
    align-items: center;
    justify-content: flex-end;
    padding: 0 20px;
    color: #fff;
    background: color-mix(in srgb, var(--c) calc(25% + var(--p) * 60%), #0c0a14);
    transition: background 0.2s;
  }

  .behind.to-right {
    justify-content: flex-start;
  }

  .act {
    display: flex;
    align-items: center;
    gap: 8px;
    font-size: 0.85rem;
    transform: scale(calc(0.75 + var(--p) * 0.25));
    opacity: calc(0.4 + var(--p) * 0.6);
    transition: transform 0.25s var(--spring);
  }

  .behind.on .act {
    transform: scale(1.08);
  }
</style>
