<script>
  import { fade, fly } from "svelte/transition";
  import { cubicOut } from "svelte/easing";
  import { onBack } from "../lib/back.js";
  import { motion } from "../lib/store.svelte.js";

  let { open = false, onClose, title = "", children } = $props();

  // Atrás cierra esta hoja (y solo esta).
  $effect(() => {
    if (open) return onBack(() => onClose?.());
  });
</script>

{#if open}
  <button class="scrim" transition:fade={{ duration: motion(220) }} onclick={onClose} aria-label="Cerrar"></button>
  <div class="sheet" transition:fly={{ y: 420, duration: motion(360), opacity: 1, easing: cubicOut }}>
    <div class="grip"></div>
    {#if title}<h3>{title}</h3>{/if}
    {@render children?.()}
  </div>
{/if}

<style>
  .scrim {
    position: fixed;
    inset: 0;
    z-index: 30;
    background: rgba(0, 0, 0, 0.55);
    border-radius: 0;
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
    overflow-y: auto;
    padding: 10px 20px calc(var(--bottom) + 16px);
    border-radius: 26px 26px 0 0;
    background: #17131f;
    border-top: 1px solid var(--line);
    box-shadow: 0 -20px 60px rgba(0, 0, 0, 0.5);
  }

  .grip {
    width: 42px;
    height: 5px;
    border-radius: 9px;
    background: rgba(255, 255, 255, 0.18);
    margin: 0 auto 14px;
  }

  h3 {
    margin: 0 0 12px;
    font-size: 1.15rem;
  }
</style>
