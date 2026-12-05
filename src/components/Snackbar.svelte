<script>
  // Aviso flotante abajo (Snackbar). Se desliza a los lados para quitarlo;
  // con el dedo encima no se va. Si trae "Deshacer", muestra cuánto tiempo queda.
  import { fly } from "svelte/transition";
  import { backOut } from "svelte/easing";
  import Icon from "./Icon.svelte";
  import { app, closeToast, holdToast, motion } from "../lib/store.svelte.js";
  import { haptic } from "../lib/haptics.js";

  let { lifted = false } = $props();

  let dx = $state(0);
  let dragging = $state(false);
  let startX = 0;
  let startY = 0;
  let horizontal = null;

  function down(e) {
    startX = e.clientX;
    startY = e.clientY;
    horizontal = null;
    dragging = true;
    holdToast(true);
  }

  function move(e) {
    if (!dragging) return;
    const mx = e.clientX - startX;
    const my = e.clientY - startY;
    if (horizontal === null && (Math.abs(mx) > 8 || Math.abs(my) > 8)) horizontal = Math.abs(mx) > Math.abs(my);
    if (horizontal) dx = mx;
  }

  function up() {
    if (!dragging) return;
    dragging = false;
    if (Math.abs(dx) > 110) {
      haptic();
      const dir = Math.sign(dx);
      dx = dir * 500;
      setTimeout(() => {
        closeToast(false);
        dx = 0;
      }, motion(180));
      return;
    }
    dx = 0;
    holdToast(false);
  }

  function act() {
    const t = app.toast;
    if (!t?.action) return;
    haptic("confirm");
    const run = t.action.run;
    closeToast(true);
    run?.();
  }

  const icons = { ok: "check", error: "alert", info: "info" };
</script>

{#if app.toast}
  {#key app.toast.id}
    {@const t = app.toast}
    <div
      class="snack"
      class:error={t.type === "error"}
      class:undo={t.action?.undo}
      class:lifted
      class:dragging
      style="--dx:{dx}px; --o:{1 - Math.min(Math.abs(dx) / 260, 0.85)}; --ms:{t.ms}ms"
      role="status"
      aria-live="polite"
      onpointerdown={down}
      onpointermove={move}
      onpointerup={up}
      onpointercancel={up}
      in:fly={{ y: 60, duration: motion(420), easing: backOut, opacity: 0 }}
      out:fly={{ y: 40, duration: motion(220) }}
    >
      <span class="ico"><Icon name={t.action?.undo ? "trash" : icons[t.type] || "check"} size={18} stroke={2.4} /></span>
      <span class="txt">{t.text}</span>
      {#if t.action}
        <button class="act" onpointerdown={(e) => e.stopPropagation()} onclick={act}>
          {#if t.action.undo}<Icon name="undo" size={16} stroke={2.6} />{/if}
          {t.action.label}
        </button>
      {/if}
      {#if t.action?.undo}<span class="timer"></span>{/if}
    </div>
  {/key}
{/if}

<style>
  .snack {
    position: fixed;
    left: 14px;
    right: 14px;
    bottom: calc(var(--bottom) + 84px);
    z-index: 60;
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 10px 10px 10px 12px;
    border-radius: 18px;
    background: color-mix(in srgb, var(--surface) 97%, transparent);
    border: 1px solid rgba(74, 222, 128, 0.35);
    box-shadow: 0 18px 40px rgba(0, 0, 0, 0.55);
    font-size: 0.9rem;
    overflow: hidden;
    touch-action: pan-y;
    transform: translateX(var(--dx));
    opacity: var(--o);
    transition: transform 0.35s var(--spring), opacity 0.3s, bottom 0.35s var(--ease);
  }

  .snack.dragging {
    transition: none;
  }

  .snack.lifted {
    bottom: calc(var(--bottom) + 150px);
  }

  .ico {
    width: 32px;
    height: 32px;
    flex: none;
    border-radius: 11px;
    display: grid;
    place-items: center;
    color: var(--ok);
    background: color-mix(in srgb, var(--ok) 16%, transparent);
  }

  .txt {
    flex: 1;
    min-width: 0;
    line-height: 1.3;
  }

  .act {
    flex: none;
    display: flex;
    align-items: center;
    gap: 5px;
    padding: 9px 13px;
    border-radius: 12px;
    font-weight: 800;
    color: #0b0912;
    background: var(--ok);
  }

  .snack.undo {
    border-color: rgba(179, 136, 255, 0.45);
  }

  .snack.undo .ico {
    color: var(--accent);
    background: color-mix(in srgb, var(--accent) 16%, transparent);
  }

  .snack.undo .act {
    background: linear-gradient(120deg, var(--accent), var(--accent-2));
    color: #fff;
  }

  .timer {
    position: absolute;
    left: 0;
    bottom: 0;
    height: 3px;
    width: 100%;
    transform-origin: left;
    background: linear-gradient(90deg, var(--accent), var(--accent-2));
    animation: drain var(--ms) linear forwards;
  }

  .snack.dragging .timer {
    animation-play-state: paused;
  }

  @keyframes drain {
    to {
      transform: scaleX(0);
    }
  }

  .snack.error {
    border-color: rgba(255, 107, 122, 0.55);
    color: #fecaca;
  }

  .snack.error .ico {
    color: var(--danger);
    background: color-mix(in srgb, var(--danger) 16%, transparent);
  }

  .snack.error .act {
    background: var(--danger);
    color: #fff;
  }
</style>
