<script>
  // Al terminar una descarga de mod: «¿Lo instalo en una base?» (elegir base o «Ahora no»).
  import Sheet from "./Sheet.svelte";
  import Icon from "./Icon.svelte";
  import { dl, answerAsk } from "../lib/downloads.svelte.js";
  import { app, engineInfo, setSetting } from "../lib/store.svelte.js";
  import { checkCompat, metaCompat } from "../lib/compat.js";
  import { api } from "../lib/api.js";
  import { haptic } from "../lib/haptics.js";

  const levelIco = { ok: "check", warn: "alert", bad: "close", unknown: "info" };
  const rank = { ok: 0, warn: 1, unknown: 2, bad: 3 };

  let item = $derived(dl.ask[0] || null);
  // Tipo del mod (se lee la lista del comprimido, sin extraer) para marcar con qué base jala.
  let kind = $state(null);
  let meta = $state(null);
  let reading = $state(false);
  let seen = null;

  $effect(() => {
    const it = item;
    if (!it || it.id === seen) return;
    seen = it.id;
    kind = null;
    meta = null;
    reading = true;
    api
      .analyze(it.path)
      .then((a) => {
        if (seen !== it.id) return;
        const c = a?.candidates?.[0];
        kind = c?.kind || null;
        meta = c?.meta || null;
      })
      .catch(() => {})
      .finally(() => {
        if (seen === it.id) reading = false;
      });
  });

  function compat(e) {
    if (!kind && !meta) return null;
    return metaCompat(meta, e.kind) || checkCompat(kind || "unknown", e.kind, engineInfo(e).baseVersion);
  }

  let engines = $derived(
    [...app.engines]
      .map((e) => ({ e, info: engineInfo(e), c: compat(e) }))
      .sort((a, b) => (a.c && b.c ? rank[a.c.level] - rank[b.c.level] : 0))
  );

  function pick(path) {
    haptic(path ? "confirm" : "tap");
    answerAsk(item, path);
  }
</script>

<Sheet open={Boolean(item)} onClose={() => pick(null)} title="Descarga lista" expandable={false}>
  {#if item}
    <div class="head">
      <span class="ico"><Icon name="download" size={24} stroke={2.4} /></span>
      <div>
        <b>{item.title}</b>
        <small>¿Lo extraigo en una base? Elige dónde y te muestro lo que trae antes de instalar.</small>
      </div>
    </div>

    {#if engines.length}
      <div class="list">
        {#each engines as { e, info, c } (e.path)}
          <button class="eng" style="--c:{info.style.color}" onclick={() => pick(e.path)}>
            {#if info.icon}<img src={info.icon} alt="" />{:else}<span class="letter">{info.style.label}</span>{/if}
            <span class="txt">
              <b>{info.fullName}</b>
              <small>{c ? c.text : reading ? "Revisando el mod…" : info.baseVersion ? "v" + info.baseVersion : e.id}</small>
            </span>
            {#if c}<i class="dot {c.level}"><Icon name={levelIco[c.level]} size={12} stroke={3.2} /></i>{/if}
          </button>
        {/each}
      </div>
    {:else}
      <p class="none">No tienes bases agregadas. Puedes instalarlo después desde Descargas.</p>
    {/if}

    <button class="later" onclick={() => pick(null)}>Ahora no</button>
    {#if dl.ask.length > 1}<p class="more">Hay {dl.ask.length - 1} descarga(s) más esperando.</p>{/if}
    <button class="off" onclick={() => { setSetting("askInstall", false); pick(null); }}>No volver a preguntar (se cambia en Ajustes)</button>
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
    word-break: break-word;
  }

  .head small {
    color: var(--muted);
    font-size: 0.82rem;
    line-height: 1.45;
  }

  .ico {
    width: 50px;
    height: 50px;
    flex: none;
    border-radius: 16px;
    display: grid;
    place-items: center;
    color: #0b0912;
    background: var(--accent);
    animation: pop 0.45s cubic-bezier(0.2, 1.4, 0.4, 1);
  }

  @keyframes pop {
    from {
      transform: scale(0.6);
      opacity: 0;
    }
  }

  .list {
    display: grid;
    gap: 8px;
  }

  .eng {
    display: flex;
    align-items: center;
    gap: 12px;
    width: 100%;
    padding: 10px 12px;
    border-radius: 16px;
    border: 1px solid color-mix(in srgb, var(--c) 35%, transparent);
    background: color-mix(in srgb, var(--c) 10%, var(--card));
    color: var(--text);
    text-align: left;
    transition: transform 0.15s ease, background 0.2s ease;
  }

  .eng:active {
    transform: scale(0.98);
    background: color-mix(in srgb, var(--c) 22%, var(--card));
  }

  .eng img,
  .letter {
    width: 40px;
    height: 40px;
    flex: none;
    border-radius: 12px;
    object-fit: cover;
  }

  .letter {
    display: grid;
    place-items: center;
    font-weight: 800;
    color: #0b0912;
    background: var(--c);
  }

  .txt {
    flex: 1;
    min-width: 0;
  }

  .txt b {
    display: block;
    font-size: 0.95rem;
  }

  .txt small {
    display: block;
    color: var(--muted);
    font-size: 0.78rem;
    line-height: 1.35;
  }

  .dot {
    width: 24px;
    height: 24px;
    flex: none;
    border-radius: 50%;
    display: grid;
    place-items: center;
    color: #0b0912;
  }

  .dot.ok {
    background: #5be49b;
  }

  .dot.warn {
    background: #ffd166;
  }

  .dot.bad {
    background: #ff6b81;
  }

  .dot.unknown {
    background: var(--muted);
  }

  .none,
  .more {
    color: var(--muted);
    font-size: 0.85rem;
    text-align: center;
  }

  .later {
    width: 100%;
    margin-top: 14px;
    padding: 13px;
    border-radius: 16px;
    border: 1px solid var(--line);
    background: transparent;
    color: var(--text);
    font-weight: 700;
  }

  .off {
    display: block;
    margin: 10px auto 0;
    background: none;
    border: 0;
    color: var(--muted);
    font-size: 0.78rem;
    text-decoration: underline;
  }
</style>
