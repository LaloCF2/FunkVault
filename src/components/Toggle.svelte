<script>
  // Fila de ajuste con interruptor de encendido/apagado.
  import Icon from "./Icon.svelte";
  import { haptic } from "../lib/haptics.js";

  let { checked = false, onChange, label, hint = "", icon = "", disabled = false } = $props();
</script>

<button class="row" class:off={disabled} role="switch" aria-checked={checked} {disabled} onclick={() => { haptic(); onChange?.(!checked); }}>
  {#if icon}<span class="ic"><Icon name={icon} size={19} /></span>{/if}
  <span class="txt">
    <b>{label}</b>
    {#if hint}<small>{hint}</small>{/if}
  </span>
  <span class="sw" class:on={checked}><span></span></span>
</button>

<style>
  .row {
    width: 100%;
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 13px 14px;
    text-align: left;
    color: var(--text);
  }

  .row:active {
    transform: none;
    background: rgba(255, 255, 255, 0.04);
  }

  .row.off {
    opacity: 0.45;
  }

  .ic {
    width: 36px;
    height: 36px;
    flex: none;
    border-radius: 11px;
    display: grid;
    place-items: center;
    color: var(--accent);
    background: rgba(255, 255, 255, 0.05);
  }

  .txt {
    flex: 1;
    min-width: 0;
  }

  b {
    display: block;
    font-size: 0.93rem;
    font-weight: 700;
  }

  small {
    display: block;
    margin-top: 2px;
    color: var(--muted);
    font-size: 0.76rem;
    line-height: 1.35;
  }

  .sw {
    width: 48px;
    height: 28px;
    flex: none;
    border-radius: 99px;
    padding: 3px;
    background: rgba(255, 255, 255, 0.12);
    transition: background 0.3s var(--ease);
  }

  .sw span {
    display: block;
    width: 22px;
    height: 22px;
    border-radius: 50%;
    background: #fff;
    box-shadow: 0 2px 6px rgba(0, 0, 0, 0.35);
    transition: transform 0.35s var(--spring);
  }

  .sw.on {
    background: linear-gradient(120deg, var(--accent), var(--accent-2));
  }

  .sw.on span {
    transform: translateX(20px);
  }
</style>
