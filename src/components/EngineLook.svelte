<script>
  // Editor de color y fondo de la tarjeta de un motor (con vista previa en vivo).
  import Sheet from "./Sheet.svelte";
  import EngineCard from "./EngineCard.svelte";
  import Icon from "./Icon.svelte";
  import { engineInfo, setEngineLook, toast } from "../lib/store.svelte.js";
  import { SWATCHES, BACKGROUNDS, DEFAULT_LOOK, normLook, colorsFromImage, shiftHue } from "../lib/look.js";
  import { haptic } from "../lib/haptics.js";

  let { engine = null, open = false, onClose } = $props();

  let draft = $state({ ...DEFAULT_LOOK });
  let iconColors = $state([]);
  let info = $derived(engine ? engineInfo(engine) : null);
  let bgInfo = $derived(BACKGROUNDS.find((b) => b.id === draft.bg) || BACKGROUNDS[0]);
  let shownColor = $derived(draft.color || info?.baseColor || "#b388ff");

  $effect(() => {
    if (open && engine) {
      const i = engineInfo(engine);
      draft = normLook(i.look);
      iconColors = [];
      colorsFromImage(i.icon).then((c) => (iconColors = c));
    }
  });

  function setBg(id) {
    haptic();
    draft.bg = id;
  }

  function setColor(c) {
    haptic();
    draft.color = c;
  }

  function setColor2(c) {
    haptic();
    draft.color2 = c;
  }

  /** Usa los dos colores más fuertes del ícono. */
  function fromIcon() {
    if (!iconColors.length) return;
    haptic("confirm");
    draft.color = iconColors[0];
    draft.color2 = iconColors[1] || shiftHue(iconColors[0], 50);
  }

  function reset() {
    haptic();
    draft = { ...DEFAULT_LOOK };
  }

  function saveLook() {
    const same = JSON.stringify(normLook(draft)) === JSON.stringify(normLook(null));
    setEngineLook(engine, same ? null : { ...draft });
    haptic("confirm");
    toast("Tarjeta personalizada");
    onClose?.();
  }
</script>

<Sheet {open} {onClose} title="Personalizar tarjeta" subtitle={info?.fullName}>
  {#if engine && info}
    <div class="prev">
      <EngineCard {engine} previewLook={draft} preview />
    </div>

    <p class="label">Fondo</p>
    <div class="bgs">
      {#each BACKGROUNDS as b (b.id)}
        <button class="bg-tile t-{b.id}" class:on={draft.bg === b.id} style="--c:{shownColor}; --c2:{draft.color2 || shiftHue(shownColor, 50)}" onclick={() => setBg(b.id)}>
          <span class="sw"></span>
          <b>{b.label}</b>
        </button>
      {/each}
    </div>
    <p class="hint">{bgInfo.hint}</p>

    <p class="label">Color</p>
    <div class="colors">
      <button class="sw-btn auto" class:on={!draft.color} style="--s:{info.baseColor}" onclick={() => setColor("")} aria-label="Color original">
        <Icon name="undo" size={14} stroke={2.6} />
      </button>
      {#each SWATCHES as c}
        <button class="sw-btn" class:on={draft.color === c} style="--s:{c}" onclick={() => setColor(c)} aria-label={c}></button>
      {/each}
      <label class="sw-btn custom" style="--s:{shownColor}" aria-label="Color propio">
        <Icon name="palette" size={15} />
        <input type="color" value={shownColor} oninput={(e) => (draft.color = e.currentTarget.value)} />
      </label>
    </div>

    {#if info.icon}
      <div class="from-icon">
        <img src={info.icon} alt="" />
        <span class="ic-cols">
          {#each iconColors as c}
            <button class="sw-btn small" class:on={draft.color === c} style="--s:{c}" onclick={() => setColor(c)} aria-label={c}></button>
          {:else}
            <small>Leyendo colores del ícono…</small>
          {/each}
        </span>
        <button class="use-icon" onclick={fromIcon} disabled={!iconColors.length}><Icon name="wand" size={15} /> Usar los del juego</button>
      </div>
    {/if}

    {#if bgInfo.two}
      <p class="label">Segundo color</p>
      <div class="colors">
        <button class="sw-btn auto" class:on={!draft.color2} style="--s:{shiftHue(shownColor, 50)}" onclick={() => setColor2("")} aria-label="Automático">
          <Icon name="sparkle" size={13} stroke={2.4} />
        </button>
        {#each [...iconColors, ...SWATCHES.slice(0, 8)] as c}
          <button class="sw-btn" class:on={draft.color2 === c} style="--s:{c}" onclick={() => setColor2(c)} aria-label={c}></button>
        {/each}
        <label class="sw-btn custom" style="--s:{draft.color2 || shiftHue(shownColor, 50)}" aria-label="Segundo color propio">
          <Icon name="palette" size={15} />
          <input type="color" value={draft.color2 || shiftHue(shownColor, 50)} oninput={(e) => (draft.color2 = e.currentTarget.value)} />
        </label>
      </div>
    {/if}

    <p class="label">Intensidad <small>{draft.intensity}%</small></p>
    <input class="range" type="range" min="0" max="100" step="5" bind:value={draft.intensity} style="--c:{shownColor}" />

    {#if bgInfo.angle}
      <p class="label">Dirección <small>{draft.angle}°</small></p>
      <input class="range" type="range" min="0" max="360" step="15" bind:value={draft.angle} style="--c:{shownColor}" />
    {/if}

    <div class="row">
      <button class="btn ghost" onclick={reset}><Icon name="undo" size={16} /> Como viene</button>
      <button class="btn btn-main" onclick={saveLook}><Icon name="check" size={16} stroke={2.6} /> Guardar</button>
    </div>
    <p class="hint">Tip: mantén presionada la tarjeta de un motor para abrir esto.</p>
  {/if}
</Sheet>

<style>
  .prev {
    margin: 4px 0 14px;
    pointer-events: none;
  }

  .label {
    margin: 14px 0 8px;
    font-size: 0.78rem;
    font-weight: 800;
    letter-spacing: 0.4px;
    text-transform: uppercase;
    color: var(--muted);
    display: flex;
    justify-content: space-between;
  }

  .label small {
    text-transform: none;
    color: var(--text);
  }

  .hint {
    margin: 8px 2px 0;
    font-size: 0.78rem;
    color: var(--muted);
  }

  .bgs {
    display: grid;
    grid-template-columns: repeat(4, 1fr);
    gap: 8px;
  }

  .bg-tile {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 6px;
    padding: 8px 4px 9px;
    border-radius: 14px;
    background: var(--card);
    border: 1.5px solid transparent;
    font-size: 0.72rem;
    transition: border-color 0.2s, transform 0.2s var(--spring);
  }

  .bg-tile.on {
    border-color: var(--c);
    transform: translateY(-2px);
  }

  .bg-tile b {
    font-weight: 700;
  }

  .sw {
    width: 100%;
    height: 34px;
    border-radius: 10px;
    background: #120f1c;
    overflow: hidden;
    position: relative;
  }

  .t-aurora .sw {
    background: radial-gradient(120% 120% at 0% 0%, var(--c), transparent 60%), #120f1c;
  }
  .t-gradient .sw {
    background: linear-gradient(135deg, var(--c), var(--c2));
  }
  .t-solid .sw {
    background: var(--c);
  }
  .t-glass .sw {
    background: linear-gradient(115deg, rgba(255, 255, 255, 0.35), rgba(255, 255, 255, 0.05) 45%), color-mix(in srgb, var(--c) 30%, #1a1626);
    border: 1px solid rgba(255, 255, 255, 0.3);
  }
  .t-mesh .sw {
    background:
      radial-gradient(60% 80% at 20% 20%, var(--c), transparent 70%),
      radial-gradient(60% 80% at 90% 70%, var(--c2), transparent 70%),
      #120f1c;
  }
  .t-neon .sw {
    background: #07060c;
    box-shadow: inset 0 0 0 1.5px var(--c), inset 0 0 12px var(--c);
  }
  .t-stripes .sw {
    background: repeating-linear-gradient(135deg, var(--c) 0 6px, transparent 6px 12px, var(--c2) 12px 18px, transparent 18px 24px), #120f1c;
  }
  .t-icon .sw {
    background: linear-gradient(90deg, #07060c, transparent), conic-gradient(from 90deg, var(--c), var(--c2), var(--c));
  }

  .colors {
    display: flex;
    flex-wrap: wrap;
    gap: 9px;
  }

  .sw-btn {
    width: 34px;
    height: 34px;
    border-radius: 50%;
    background: var(--s);
    display: grid;
    place-items: center;
    color: #0b0912;
    border: 2px solid rgba(255, 255, 255, 0.08);
    position: relative;
    transition: transform 0.2s var(--spring), box-shadow 0.2s;
  }

  .sw-btn.small {
    width: 28px;
    height: 28px;
  }

  .sw-btn.on {
    transform: scale(1.12);
    box-shadow: 0 0 0 2px #08070e, 0 0 0 4px var(--s);
  }

  .sw-btn.custom {
    background: conic-gradient(#ff5fb0, #facc15, #12fa05, #2ee6ff, #b388ff, #ff5fb0);
    color: #fff;
    overflow: hidden;
  }

  .sw-btn.custom input {
    position: absolute;
    inset: 0;
    opacity: 0;
    width: 100%;
    height: 100%;
  }

  .from-icon {
    margin-top: 12px;
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 10px;
    border-radius: 16px;
    background: var(--card);
  }

  .from-icon img {
    width: 38px;
    height: 38px;
    border-radius: 11px;
    flex: none;
  }

  .ic-cols {
    flex: 1;
    display: flex;
    flex-wrap: wrap;
    gap: 7px;
    min-width: 0;
  }

  .ic-cols small {
    color: var(--muted);
    font-size: 0.75rem;
  }

  .use-icon {
    display: flex;
    align-items: center;
    gap: 5px;
    font-size: 0.75rem;
    font-weight: 800;
    padding: 8px 10px;
    border-radius: 12px;
    background: var(--card-strong);
    white-space: nowrap;
  }

  .range {
    width: 100%;
    accent-color: var(--c);
  }

  .row {
    display: flex;
    gap: 10px;
    margin-top: 18px;
  }

  .btn {
    flex: 1;
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 7px;
    padding: 13px;
    border-radius: 15px;
    font-weight: 800;
  }

  .btn.ghost {
    background: var(--card-strong);
  }
</style>
