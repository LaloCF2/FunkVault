<script>
  // Estado vacío con dibujito animado (flechas de FNF + un ícono al centro).
  import Icon from "./Icon.svelte";

  let { icon = "box", title = "", text = "", action = null, compact = false, children } = $props();

  const arrows = [
    { r: 0, c: "#c24b99", x: 14, y: 30, d: 0 },
    { r: 90, c: "#00e5ff", x: 70, y: 12, d: -0.6 },
    { r: -90, c: "#12fa05", x: 92, y: 52, d: -1.2 },
    { r: 180, c: "#f9393f", x: 36, y: 66, d: -1.8 },
  ];
</script>

<div class="empty rise" class:compact>
  <div class="art" aria-hidden="true">
    {#each arrows as a}
      <svg class="arrow" viewBox="0 0 100 100" style="left:{a.x}px; top:{a.y}px; --r:{a.r}deg; --c:{a.c}; --d:{a.d}s">
        <path d="M50 8 L92 50 L66 50 L66 92 L34 92 L34 50 L8 50 Z" />
      </svg>
    {/each}
    <div class="core"><Icon name={icon} size={compact ? 26 : 32} stroke={2} /></div>
  </div>
  {#if title}<h3>{title}</h3>{/if}
  {#if text}<p>{text}</p>{/if}
  {@render children?.()}
  {#if action}
    <button class="cta" onclick={action.run}>
      {#if action.icon}<Icon name={action.icon} size={18} stroke={2.4} />{/if}
      {action.label}
    </button>
  {/if}
</div>

<style>
  .empty {
    text-align: center;
    padding: 26px 20px 30px;
    border-radius: var(--radius);
    background: rgba(255, 255, 255, 0.03);
    border: 1px dashed rgba(255, 255, 255, 0.12);
  }

  .empty.compact {
    padding: 18px 16px 22px;
  }

  .art {
    position: relative;
    width: 128px;
    height: 104px;
    margin: 0 auto 6px;
  }

  .compact .art {
    transform: scale(0.8);
    margin-bottom: -6px;
  }

  .arrow {
    position: absolute;
    width: 20px;
    fill: var(--c);
    opacity: 0.85;
    filter: drop-shadow(0 0 8px var(--c));
    transform: rotate(var(--r));
    animation: float 3.2s ease-in-out infinite;
    animation-delay: var(--d);
  }

  @keyframes float {
    50% {
      transform: rotate(var(--r)) translateY(-7px) scale(1.08);
    }
  }

  .core {
    position: absolute;
    left: 50%;
    top: 50%;
    width: 62px;
    height: 62px;
    margin: -31px 0 0 -31px;
    border-radius: 20px;
    display: grid;
    place-items: center;
    color: #fff;
    background: linear-gradient(135deg, var(--accent), var(--accent-2));
    box-shadow: 0 12px 34px color-mix(in srgb, var(--accent-2) 40%, transparent);
    animation: breathe 3.2s ease-in-out infinite;
  }

  @keyframes breathe {
    50% {
      transform: scale(1.06) rotate(-3deg);
    }
  }

  h3 {
    margin: 8px 0 6px;
    font-size: 1.05rem;
  }

  p {
    margin: 0 auto;
    max-width: 320px;
    color: var(--muted);
    line-height: 1.5;
    font-size: 0.88rem;
  }

  .cta {
    margin-top: 16px;
    display: inline-flex;
    align-items: center;
    gap: 8px;
    padding: 11px 18px;
    border-radius: 14px;
    font-weight: 800;
    color: #0b0912;
    background: linear-gradient(120deg, var(--accent-3), var(--accent));
  }
</style>
