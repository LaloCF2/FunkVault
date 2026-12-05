<script>
  // Barra de pestañas con "Particle Gather": al cambiar de pestaña, el ícono viejo se deshace
  // en partículas que vuelan y forman el ícono nuevo. La burbuja se desliza con resorte.
  import { onMount, untrack } from "svelte";
  import { app } from "../lib/store.svelte.js";
  import { haptic } from "../lib/haptics.js";
  import DownloadAnim from "./DownloadAnim.svelte";

  let { tab, onChange, errors = 0, active = 0, progress = null } = $props();

  const tabs = [
    { id: "engines", label: "Motores", icon: "M4 5h16v4H4zM4 11h16v4H4zM4 17h10v2H4z" },
    { id: "explore", label: "Explorar", icon: "M12 3l2.6 5.6L20 9.5l-4 4.1.9 5.9L12 16.8 7.1 19.5 8 13.6l-4-4.1 5.4-.9z" },
    { id: "downloads", label: "Descargas", icon: "M12 4v10m0 0l-4-4m4 4l4-4M5 19h14" },
    { id: "logs", label: "Registro", icon: "M8 6h11M8 12h11M8 18h7M4 6h.01M4 12h.01M4 18h.01" },
  ];

  let nav = $state(null);
  let canvas = $state(null);
  let btns = $state([]);
  let index = $derived(Math.max(0, tabs.findIndex((t) => t.id === tab)));
  let hiding = $state(null); // { from, to } mientras vuelan las partículas
  let stretch = $state(false);
  let prev = -1;

  // ---------- Partículas ----------
  const cache = new Map();
  const ICON = 24;

  /** Puntos (x, y) que forman el trazo de un ícono, centrados en 0,0. */
  function points(d) {
    if (cache.has(d)) return cache.get(d);
    const scale = 3;
    const c = document.createElement("canvas");
    c.width = c.height = ICON * scale;
    const ctx = c.getContext("2d", { willReadFrequently: true });
    ctx.scale(scale, scale);
    ctx.lineWidth = 2;
    ctx.lineCap = "round";
    ctx.lineJoin = "round";
    ctx.strokeStyle = "#fff";
    ctx.stroke(new Path2D(d));
    const img = ctx.getImageData(0, 0, c.width, c.height).data;
    const pts = [];
    const step = 4;
    for (let y = 0; y < c.height; y += step) {
      for (let x = 0; x < c.width; x += step) {
        if (img[(y * c.width + x) * 4 + 3] > 120) pts.push([x / scale - ICON / 2, y / scale - ICON / 2]);
      }
    }
    // Mezclar para que cada partícula viaje a un lugar distinto.
    for (let i = pts.length - 1; i > 0; i--) {
      const j = Math.floor(Math.random() * (i + 1));
      [pts[i], pts[j]] = [pts[j], pts[i]];
    }
    cache.set(d, pts);
    return pts;
  }

  function center(i) {
    const b = btns[i]?.querySelector(".ico");
    if (!b || !nav) return null;
    const r = b.getBoundingClientRect();
    const n = nav.getBoundingClientRect();
    return [r.left + r.width / 2 - n.left, r.top + r.height / 2 - n.top];
  }

  let raf = 0;
  function burst(from, to) {
    cancelAnimationFrame(raf);
    const a = center(from);
    const b = center(to);
    if (!a || !b || !canvas || !nav) return false;
    const dpr = window.devicePixelRatio || 1;
    const n = nav.getBoundingClientRect();
    canvas.width = n.width * dpr;
    canvas.height = (n.height + 60) * dpr;
    const ctx = canvas.getContext("2d");
    ctx.setTransform(dpr, 0, 0, dpr, 0, 60 * dpr);
    const src = points(tabs[from].icon);
    const dst = points(tabs[to].icon);
    const count = Math.max(dst.length, 46);
    const styles = getComputedStyle(document.documentElement);
    const c1 = styles.getPropertyValue("--accent").trim() || "#b388ff";
    const c2 = styles.getPropertyValue("--accent-2").trim() || "#ff5fb0";
    const c3 = styles.getPropertyValue("--accent-3").trim() || "#2ee6ff";
    const colors = [c1, c2, c3, "#ffffff"];
    const ps = [];
    for (let i = 0; i < count; i++) {
      const s = src[i % src.length];
      const t = dst[i % dst.length];
      const ang = Math.atan2(s[1], s[0]) + (Math.random() - 0.5);
      ps.push({
        sx: a[0] + s[0],
        sy: a[1] + s[1],
        tx: b[0] + t[0],
        ty: b[1] + t[1],
        // Explosión inicial hacia afuera
        ex: Math.cos(ang) * (8 + Math.random() * 12),
        ey: Math.sin(ang) * (8 + Math.random() * 12),
        // Altura del arco del viaje
        arc: -(18 + Math.random() * 26),
        delay: Math.random() * 110,
        size: 1.1 + Math.random() * 1.1,
        color: colors[i % colors.length],
      });
    }
    const dur = 620;
    const start = performance.now();
    const ease = (t) => (t < 0.5 ? 4 * t * t * t : 1 - Math.pow(-2 * t + 2, 3) / 2);
    function frame(now) {
      ctx.clearRect(0, -60, n.width, n.height + 60);
      let alive = false;
      for (const p of ps) {
        const raw = Math.min(Math.max((now - start - p.delay) / dur, 0), 1);
        if (raw < 1) alive = true;
        const t = ease(raw);
        const boom = Math.sin(Math.min(raw * 2.2, 1) * Math.PI); // sube y baja al inicio
        const mx = (p.sx + p.tx) / 2;
        const my = Math.min(p.sy, p.ty) + p.arc;
        // Bézier cuadrática de origen a destino pasando por arriba
        const x = (1 - t) * (1 - t) * p.sx + 2 * (1 - t) * t * mx + t * t * p.tx + p.ex * boom;
        const y = (1 - t) * (1 - t) * p.sy + 2 * (1 - t) * t * my + t * t * p.ty + p.ey * boom;
        const alpha = raw < 0.9 ? 1 : 1 - (raw - 0.9) / 0.1;
        ctx.globalAlpha = alpha;
        ctx.fillStyle = p.color;
        ctx.shadowColor = p.color;
        ctx.shadowBlur = 6;
        ctx.beginPath();
        ctx.arc(x, y, p.size * (1 + boom * 0.5), 0, Math.PI * 2);
        ctx.fill();
      }
      if (alive && now - start < dur + 400) {
        raf = requestAnimationFrame(frame);
      } else {
        ctx.clearRect(0, -60, n.width, n.height + 60);
        hiding = null;
      }
    }
    raf = requestAnimationFrame(frame);
    // El ícono nuevo aparece cuando las partículas ya casi llegaron.
    setTimeout(() => {
      if (hiding?.to === to) hiding = { ...hiding, reveal: true };
    }, dur * 0.82);
    return true;
  }

  $effect(() => {
    const i = index;
    untrack(() => change(i));
  });

  function change(i) {
    if (prev === -1) {
      prev = i;
      return;
    }
    if (i === prev) return;
    const from = prev;
    prev = i;
    stretch = true;
    setTimeout(() => (stretch = false), 260);
    const reduced = !app.settings.animations || window.matchMedia?.("(prefers-reduced-motion: reduce)").matches;
    if (reduced) return;
    hiding = { from, to: i, reveal: false };
    if (!burst(from, i)) hiding = null;
  }

  function pick(t) {
    if (t.id !== tab) haptic();
    onChange(t.id);
  }

  onMount(() => () => cancelAnimationFrame(raf));
</script>

<nav bind:this={nav} style="--i:{index}; --n:{tabs.length}">
  <span class="bubble" class:stretch></span>
  <canvas bind:this={canvas} class="fx" aria-hidden="true"></canvas>
  {#each tabs as t, i}
    <button
      bind:this={btns[i]}
      class:on={tab === t.id}
      class:hide={hiding && (hiding.from === i || (hiding.to === i && !hiding.reveal))}
      class:reveal={hiding?.to === i && hiding.reveal}
      onclick={() => pick(t)}
      aria-label={t.label}
      aria-current={tab === t.id ? "page" : undefined}
    >
      <span class="ico">
        {#if t.id === "downloads" && active > 0}
          <DownloadAnim size={23} {progress} />
        {:else}
          <svg viewBox="0 0 24 24" width="23" height="23" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d={t.icon} /></svg>
        {/if}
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
    left: 14px;
    right: 14px;
    bottom: calc(var(--bottom) - 4px);
    z-index: 5;
    display: grid;
    grid-template-columns: repeat(var(--n), 1fr);
    padding: 7px 6px;
    border-radius: 30px;
    background: color-mix(in srgb, var(--surface-2) 82%, transparent);
    border: 1px solid rgba(255, 255, 255, 0.1);
    backdrop-filter: blur(20px) saturate(1.5);
    -webkit-backdrop-filter: blur(20px) saturate(1.5);
    box-shadow:
      0 18px 50px rgba(0, 0, 0, 0.55),
      inset 0 1px 0 rgba(255, 255, 255, 0.07);
  }

  .fx {
    position: absolute;
    left: 0;
    top: -60px;
    width: 100%;
    height: calc(100% + 60px);
    pointer-events: none;
    z-index: 3;
  }

  /* Burbuja redonda detrás del ícono activo */
  .bubble {
    position: absolute;
    top: 6px;
    left: calc(6px + (100% - 12px) / var(--n) * var(--i) + (100% - 12px) / var(--n) / 2 - 23px);
    width: 46px;
    height: 46px;
    border-radius: 50%;
    background:
      radial-gradient(circle at 35% 30%, rgba(255, 255, 255, 0.35), transparent 60%),
      linear-gradient(135deg, color-mix(in srgb, var(--accent) 70%, transparent), color-mix(in srgb, var(--accent-2) 55%, transparent));
    box-shadow:
      0 0 0 2px rgba(255, 255, 255, 0.14),
      0 6px 22px color-mix(in srgb, var(--accent) 45%, transparent);
    transition:
      left 0.55s var(--spring),
      transform 0.3s var(--ease);
    z-index: 0;
  }

  .bubble.stretch {
    transform: scaleX(1.35) scaleY(0.86);
  }

  button {
    position: relative;
    z-index: 1;
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 3px;
    padding: 4px 2px 2px;
    color: var(--muted);
    transition: color 0.3s;
  }

  button:active {
    transform: none;
  }

  button:active .ico {
    transform: scale(0.88);
  }

  button.on {
    color: #fff;
  }

  .ico {
    position: relative;
    width: 46px;
    height: 34px;
    display: grid;
    place-items: center;
    transition:
      transform 0.45s var(--spring),
      opacity 0.2s;
  }

  button.on .ico {
    transform: translateY(2px) scale(1.06);
  }

  button.hide .ico svg {
    opacity: 0;
    transform: scale(0.6);
  }

  button.reveal .ico svg {
    animation: form 0.3s var(--spring);
  }

  .ico :global(svg) {
    transition:
      opacity 0.18s,
      transform 0.3s var(--spring);
  }

  @keyframes form {
    from {
      opacity: 0;
      transform: scale(0.7);
    }
  }

  .lbl {
    font-size: 0.64rem;
    font-weight: 800;
    letter-spacing: 0.2px;
    opacity: 0.75;
    transition:
      opacity 0.3s,
      color 0.3s;
  }

  button.on .lbl {
    opacity: 1;
    color: var(--text);
    margin-top: 6px;
  }

  .lbl {
    margin-top: 6px;
  }

  .badge {
    position: absolute;
    top: -3px;
    right: 1px;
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
    z-index: 2;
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

  @media (min-width: 760px) {
    nav {
      left: 50%;
      right: auto;
      width: 520px;
      margin-left: -260px;
    }
  }
</style>
