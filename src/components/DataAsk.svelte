<script>
  // "Estás con datos móviles": bajar ya, esperar Wi-Fi o cancelar.
  import Sheet from "./Sheet.svelte";
  import Icon from "./Icon.svelte";
  import { dl } from "../lib/downloads.svelte.js";
  import { formatBytes } from "../lib/api.js";
  import { haptic } from "../lib/haptics.js";

  let remember = $state(false);
  let ask = $derived(dl.dataAsk);
  let heavy = $derived(ask?.size > 150 * 1024 * 1024);

  function pick(choice) {
    haptic(choice === "cancel" ? "tap" : "confirm");
    ask?.resolve(choice, remember);
    remember = false;
  }
</script>

<Sheet open={Boolean(ask)} onClose={() => pick("cancel")} title="Estás usando datos móviles" expandable={false}>
  {#if ask}
    <div class="head">
      <span class="ico" class:heavy><Icon name="globe" size={24} /></span>
      <div>
        <b>{ask.title}</b>
        <small>
          {#if ask.size}Pesa <strong>{formatBytes(ask.size)}</strong>{heavy ? ": es una descarga pesada" : ""}.{:else}No sé cuánto pesa todavía.{/if}
          Si la bajas ahora, se gastan tus datos.
        </small>
      </div>
    </div>
    <div class="opts">
      <button class="opt wifi" onclick={() => pick("wifi")}>
        <Icon name="pause" size={19} stroke={2.4} />
        <span><b>Esperar Wi-Fi</b><small>Se queda en la cola y se baja sola cuando te conectes</small></span>
      </button>
      <button class="opt now" onclick={() => pick("now")}>
        <Icon name="download" size={19} stroke={2.4} />
        <span><b>Bajar ya con datos</b><small>Empieza en este momento</small></span>
      </button>
    </div>
    <label class="rem"><input type="checkbox" bind:checked={remember} /> No volver a preguntar hasta cerrar la app</label>
    <button class="cancel" onclick={() => pick("cancel")}>Cancelar</button>
  {/if}
</Sheet>

<style>
  .head {
    display: flex;
    gap: 12px;
    align-items: center;
    margin-bottom: 14px;
  }

  .head b {
    display: block;
    font-size: 1rem;
  }

  .head small {
    color: var(--muted);
    font-size: 0.82rem;
    line-height: 1.45;
  }

  .head strong {
    color: var(--text);
  }

  .ico {
    width: 50px;
    height: 50px;
    flex: none;
    border-radius: 16px;
    display: grid;
    place-items: center;
    color: #0b0912;
    background: var(--accent-3);
  }

  .ico.heavy {
    background: var(--warn, #facc15);
    animation: wob 1.6s ease-in-out infinite;
  }

  @keyframes wob {
    50% {
      transform: rotate(-6deg) scale(1.05);
    }
  }

  .opts {
    display: grid;
    gap: 9px;
  }

  .opt {
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 14px;
    text-align: left;
    border-radius: 16px;
    background: var(--card-strong);
    border: 1px solid var(--line);
  }

  .opt b {
    display: block;
  }

  .opt small {
    color: var(--muted);
    font-size: 0.78rem;
  }

  .opt.wifi {
    border-color: color-mix(in srgb, var(--accent-3) 55%, transparent);
    background: color-mix(in srgb, var(--accent-3) 12%, transparent);
  }

  .rem {
    display: flex;
    align-items: center;
    gap: 9px;
    margin: 14px 2px 4px;
    font-size: 0.84rem;
    color: var(--muted);
  }

  .rem input {
    accent-color: var(--accent);
    width: 18px;
    height: 18px;
  }

  .cancel {
    width: 100%;
    margin-top: 8px;
    padding: 12px;
    border-radius: 14px;
    color: var(--muted);
    font-weight: 700;
  }
</style>
