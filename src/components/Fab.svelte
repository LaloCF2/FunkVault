<script>
  // Botón flotante (+) que se abre en un menú de acciones rápidas.
  import { fly, fade } from "svelte/transition";
  import { backOut } from "svelte/easing";
  import Icon from "./Icon.svelte";
  import { motion, app } from "../lib/store.svelte.js";
  import { onBack } from "../lib/back.js";
  import { haptic } from "../lib/haptics.js";

  let { actions = [], hidden = false } = $props();

  let open = $state(false);

  $effect(() => {
    if (open) return onBack(() => (open = false));
  });

  $effect(() => {
    if (hidden) open = false;
  });

  function toggle() {
    haptic(open ? "tap" : "confirm");
    open = !open;
  }

  function run(a) {
    open = false;
    haptic();
    a.run();
  }
</script>

{#if open}
  <button class="scrim" transition:fade={{ duration: motion(200) }} onclick={() => (open = false)} aria-label="Cerrar menú"></button>
{/if}

<div class="fab-wrap" class:hidden class:up={Boolean(app.toast)}>
  {#if open}
    <div class="dial">
      {#each actions as a, i (a.label)}
        <button
          class="item"
          onclick={() => run(a)}
          in:fly={{ y: 18, duration: motion(320), delay: motion((actions.length - 1 - i) * 45), easing: backOut }}
          out:fly={{ y: 12, duration: motion(150) }}
        >
          <span class="lbl">{a.label}</span>
          <span class="mini" style="--c:{a.color || 'var(--accent)'}"><Icon name={a.icon} size={20} stroke={2.2} /></span>
        </button>
      {/each}
    </div>
  {/if}
  <button class="fab btn-main" class:open onclick={toggle} aria-label={open ? "Cerrar" : "Acciones rápidas"} aria-expanded={open}>
    <Icon name="plus" size={26} stroke={2.6} />
  </button>
</div>

<style>
  .scrim {
    position: fixed;
    inset: 0;
    z-index: 7;
    background: rgba(4, 2, 10, 0.55);
    backdrop-filter: blur(2px);
    -webkit-backdrop-filter: blur(2px);
    border-radius: 0;
  }

  .scrim:active {
    transform: none;
  }

  .fab-wrap {
    position: fixed;
    right: 18px;
    bottom: calc(var(--bottom) + 88px);
    z-index: 8;
    display: flex;
    flex-direction: column;
    align-items: flex-end;
    gap: 12px;
    transition:
      transform 0.4s var(--spring),
      opacity 0.3s;
  }

  .fab-wrap.up {
    transform: translateY(-74px);
  }

  .fab-wrap.hidden {
    transform: translateY(30px) scale(0.6);
    opacity: 0;
    pointer-events: none;
  }

  .fab {
    width: 58px;
    height: 58px;
    border-radius: 20px;
    display: grid;
    place-items: center;
    box-shadow:
      0 14px 34px color-mix(in srgb, var(--accent-2) 45%, transparent),
      0 0 0 1px rgba(255, 255, 255, 0.12) inset;
  }

  .fab :global(.ico) {
    transition: transform 0.45s var(--spring);
  }

  .fab.open :global(.ico) {
    transform: rotate(135deg);
  }

  .fab.open {
    border-radius: 50%;
  }

  .dial {
    display: flex;
    flex-direction: column;
    align-items: flex-end;
    gap: 10px;
  }

  .item {
    display: flex;
    align-items: center;
    gap: 10px;
  }

  .lbl {
    padding: 8px 12px;
    border-radius: 12px;
    font-size: 0.85rem;
    font-weight: 700;
    background: rgba(28, 23, 41, 0.96);
    border: 1px solid var(--line);
    box-shadow: 0 8px 20px rgba(0, 0, 0, 0.4);
  }

  .mini {
    width: 46px;
    height: 46px;
    border-radius: 15px;
    display: grid;
    place-items: center;
    color: var(--c);
    background: var(--surface);
    border: 1px solid color-mix(in srgb, var(--c) 45%, transparent);
    box-shadow: 0 8px 22px rgba(0, 0, 0, 0.4);
  }
</style>
