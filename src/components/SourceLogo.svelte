<script>
  // Logo de cada fuente de Explorar (LaloCF Ports, GameBanana, SwaggyMods).
  // Si el logo de la página no carga (sin internet), se ve un ícono normal.
  import Icon from "./Icon.svelte";

  let { id, size = 22, active = false } = $props();

  // Se prueban en orden: si uno no carga, sigue el siguiente.
  const SRC = {
    ports: ["/sources/lalocf.webp"],
    gb: ["https://www.google.com/s2/favicons?domain=gamebanana.com&sz=64", "/sources/gamebanana.png"],
    swaggy: [
      "https://www.google.com/s2/favicons?domain=swaggymods.com&sz=64",
      "https://www.swaggymods.com/favicon.ico",
      "https://www.swaggymods.com/brand/swaggy-mods-logo.png",
    ],
  };
  const FALLBACK = { ports: "globe", gb: "grid", swaggy: "star", fav: "heart" };

  let tries = $state(0);
  let src = $derived(SRC[id]?.[tries]);
</script>

{#if id === "fav"}
  <span class="logo icon" style:--s="{size}px"><Icon name={active ? "heartFill" : "heart"} size={size - 4} /></span>
{:else if src}
  <span class="logo" class:active style:--s="{size}px">
    <img {src} alt="" decoding="async" onerror={() => tries++} />
  </span>
{:else}
  <span class="logo icon" style:--s="{size}px"><Icon name={FALLBACK[id] || "globe"} size={size - 4} /></span>
{/if}

<style>
  .logo {
    width: var(--s);
    height: var(--s);
    flex: none;
    display: grid;
    place-items: center;
    border-radius: 30%;
    overflow: hidden;
    background: rgba(255, 255, 255, 0.08);
    box-shadow: 0 0 0 1px rgba(255, 255, 255, 0.1);
    transition:
      transform 0.35s var(--spring, ease),
      box-shadow 0.3s;
  }

  .logo.active {
    transform: scale(1.12) rotate(-6deg);
    box-shadow:
      0 0 0 1.5px rgba(255, 255, 255, 0.55),
      0 4px 12px rgba(0, 0, 0, 0.3);
  }

  .logo img {
    width: 100%;
    height: 100%;
    object-fit: contain;
  }

  .logo.icon {
    background: none;
    box-shadow: none;
  }
</style>
