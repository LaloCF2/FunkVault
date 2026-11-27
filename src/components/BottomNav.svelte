<script>
  let { tab, onChange, errors = 0, active = 0 } = $props();

  const tabs = [
    { id: "engines", label: "Motores", icon: "M4 5h16v4H4zM4 11h16v4H4zM4 17h10v2H4z" },
    { id: "explore", label: "Explorar", icon: "M12 3l2.6 5.6L20 9.5l-4 4.1.9 5.9L12 16.8 7.1 19.5 8 13.6l-4-4.1 5.4-.9z" },
    { id: "downloads", label: "Descargas", icon: "M12 4v10m0 0l-4-4m4 4l4-4M5 19h14" },
    { id: "logs", label: "Registro", icon: "M8 6h11M8 12h11M8 18h7M4 6h.01M4 12h.01M4 18h.01" },
  ];

  let index = $derived(Math.max(0, tabs.findIndex((t) => t.id === tab)));
</script>

<nav style="--i:{index}; --n:{tabs.length}">
  <span class="indicator"></span>
  {#each tabs as t}
    <button class:on={tab === t.id} onclick={() => onChange(t.id)}>
      <span class="ico">
        <svg viewBox="0 0 24 24" width="22" height="22" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d={t.icon} /></svg>
        {#if t.id === "logs" && errors > 0}<i class="badge red">{errors > 9 ? "9+" : errors}</i>{/if}
        {#if t.id === "downloads" && active > 0}<i class="badge cyan">{active}</i>{/if}
      </span>
      <span class="lbl">{t.label}</span>
    </button>
  {/each}
</nav>

<style>
  nav {
    position: fixed;
    left: 12px;
    right: 12px;
    bottom: calc(var(--bottom) - 6px);
    z-index: 5;
    display: grid;
    grid-template-columns: repeat(var(--n), 1fr);
    padding: 6px;
    border-radius: 24px;
    background: rgba(16, 13, 26, 0.86);
    border: 1px solid rgba(255, 255, 255, 0.09);
    backdrop-filter: blur(18px) saturate(1.4);
    -webkit-backdrop-filter: blur(18px) saturate(1.4);
    box-shadow: 0 16px 50px rgba(0, 0, 0, 0.55), inset 0 1px 0 rgba(255, 255, 255, 0.06);
  }

  .indicator {
    position: absolute;
    top: 6px;
    bottom: 6px;
    left: 6px;
    width: calc((100% - 12px) / var(--n));
    border-radius: 18px;
    background: linear-gradient(135deg, rgba(179, 136, 255, 0.32), rgba(255, 95, 176, 0.26));
    box-shadow: 0 0 24px rgba(179, 136, 255, 0.25), inset 0 0 0 1px rgba(255, 255, 255, 0.08);
    transform: translateX(calc(var(--i) * 100%));
    transition: transform 0.45s var(--spring);
  }

  button {
    position: relative;
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 2px;
    padding: 8px 2px;
    border-radius: 18px;
    color: var(--muted);
    transition: color 0.3s;
  }

  button.on {
    color: var(--text);
  }

  .ico {
    position: relative;
    transition: transform 0.4s var(--spring);
  }

  button.on .ico {
    transform: translateY(-2px) scale(1.12);
  }

  .badge {
    position: absolute;
    top: -6px;
    right: -11px;
    min-width: 17px;
    height: 17px;
    padding: 0 4px;
    border-radius: 9px;
    color: #0b0912;
    font-size: 0.62rem;
    font-style: normal;
    font-weight: 900;
    display: grid;
    place-items: center;
  }

  .badge.red {
    background: var(--danger);
    color: #fff;
  }

  .badge.cyan {
    background: var(--accent-3);
    animation: pop 1.2s ease-in-out infinite;
  }

  @keyframes pop {
    50% {
      transform: scale(1.15);
    }
  }

  .lbl {
    font-size: 0.7rem;
    font-weight: 700;
    letter-spacing: 0.2px;
  }
</style>
