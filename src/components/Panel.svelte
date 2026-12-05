<script>
  // Pantalla completa que entra desde la derecha. El botón atrás de Android la cierra.
  import { onBack } from "../lib/back.js";
  import { panelIn, panelOut } from "../lib/anim.js";
  import Icon from "./Icon.svelte";

  let { onClose, title = "", subtitle = "", actions, children } = $props();

  let closing = false;
  function close() {
    if (closing) return;
    closing = true;
    // Si por algo no se cerró, se puede volver a intentar.
    setTimeout(() => (closing = false), 700);
    onClose?.();
  }

  $effect(() => onBack(close));
</script>

<div class="panel" in:panelIn out:panelOut>
  <header>
    <button class="round" onclick={close} aria-label="Volver"><Icon name="back" size={24} stroke={2.2} /></button>
    <div class="titles">
      {#if title}<h2>{title}</h2>{/if}
      {#if subtitle}<small>{subtitle}</small>{/if}
    </div>
    {@render actions?.()}
  </header>
  <div class="scroll">
    {@render children?.()}
  </div>
</div>

<style>
  .panel {
    position: fixed;
    inset: 0;
    z-index: 10;
    background: var(--panel);
    display: flex;
    flex-direction: column;
    padding-top: var(--top);
    will-change: transform;
    box-shadow: -20px 0 50px rgba(0, 0, 0, 0.5);
  }

  header {
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 8px 16px 10px;
  }

  .titles {
    flex: 1;
    min-width: 0;
  }

  h2 {
    margin: 0;
    font-size: 1.35rem;
    font-weight: 900;
    letter-spacing: -0.3px;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  small {
    color: var(--muted);
    font-size: 0.8rem;
  }

  .round {
    width: 44px;
    height: 44px;
    flex: none;
    border-radius: 14px;
    display: grid;
    place-items: center;
    background: var(--card);
    border: 1px solid var(--line);
  }

  .scroll {
    flex: 1;
    overflow-y: auto;
    padding: 4px 16px calc(var(--bottom) + 30px);
  }

  /* Tablets y pantallas grandes: el contenido se centra y no queda estirado. */
  @media (min-width: 760px) {
    header,
    .scroll {
      padding-left: max(24px, calc((100vw - 860px) / 2));
      padding-right: max(24px, calc((100vw - 860px) / 2));
    }
  }
</style>
