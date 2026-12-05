<script>
  // Editor de colores (hasta 5) y fondo de la tarjeta de un motor, con vista previa en vivo.
  import { fly } from "svelte/transition";
  import Sheet from "./Sheet.svelte";
  import EngineCard from "./EngineCard.svelte";
  import Icon from "./Icon.svelte";
  import { engineInfo, setEngineLook, toast, motion } from "../lib/store.svelte.js";
  import { SWATCHES, BACKGROUNDS, DEFAULT_LOOK, MAX_COLORS, normLook, colorsFromImage, shiftHue } from "../lib/look.js";
  import { haptic } from "../lib/haptics.js";

  let { engine = null, open = false, onClose } = $props();

  let draft = $state({ ...DEFAULT_LOOK, colors: [] });
  let slot = $state(0); // casilla de color que se está editando
  let iconColors = $state([]);
  let info = $derived(engine ? engineInfo(engine) : null);
  let bgInfo = $derived(BACKGROUNDS.find((b) => b.id === draft.bg) || BACKGROUNDS[0]);
  // Colores que se ven (si no eligió ninguno, el del motor).
  let shown = $derived(draft.colors.length ? draft.colors : [info?.baseColor || "#b388ff"]);
  let tileStyle = $derived(`--c:${shown[0]}; --c2:${shown[1] || shiftHue(shown[0], 50)}; --bar:${(shown.length > 1 ? shown : [shown[0], shiftHue(shown[0], 50)]).join(",")}`);

  $effect(() => {
    if (open && engine) {
      const i = engineInfo(engine);
      draft = normLook(i.look);
      slot = 0;
      iconColors = [];
      colorsFromImage(i.icon).then((c) => (iconColors = c));
    }
  });

  function setBg(id) {
    haptic();
    draft.bg = id;
  }

  /** Pone un color en la casilla elegida (si no hay casillas, crea la primera). */
  function setColor(c) {
    haptic();
    const list = draft.colors.length ? [...draft.colors] : [];
    if (!list.length) {
      list.push(c);
      slot = 0;
    } else list[Math.min(slot, list.length - 1)] = c;
    draft.colors = list;
  }

  function addSlot() {
    if (draft.colors.length >= MAX_COLORS) return;
    haptic();
    const list = draft.colors.length ? [...draft.colors] : [shown[0]];
    const next = iconColors.find((c) => !list.includes(c)) || shiftHue(list[list.length - 1], 55);
    list.push(next);
    draft.colors = list;
    slot = list.length - 1;
  }

  function removeSlot(i) {
    haptic();
    draft.colors = draft.colors.filter((_, k) => k !== i);
    slot = Math.max(0, Math.min(slot, draft.colors.length - 1));
  }

  /** Usa los colores más fuertes del ícono (hasta 5). */
  function fromIcon() {
    if (!iconColors.length) return;
    haptic("confirm");
    draft.colors = iconColors.slice(0, MAX_COLORS);
    slot = 0;
  }

  function reset() {
    haptic();
    draft = { ...DEFAULT_LOOK, colors: [] };
    slot = 0;
  }

  function saveLook() {
    const n = normLook(draft);
    const isDefault = !n.colors.length && n.bg === DEFAULT_LOOK.bg && n.intensity === DEFAULT_LOOK.intensity && n.angle === DEFAULT_LOOK.angle;
    setEngineLook(engine, isDefault ? null : { bg: n.bg, colors: n.colors, intensity: n.intensity, angle: n.angle });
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
        <button class="bg-tile t-{b.id}" class:on={draft.bg === b.id} style={tileStyle} onclick={() => setBg(b.id)}>
          <span class="sw"></span>
          <b>{b.label}</b>
        </button>
      {/each}
    </div>
    <p class="hint">{bgInfo.hint}</p>

    <p class="label">Colores <small>{draft.colors.length || 1} de {MAX_COLORS}</small></p>
    <div class="slots">
      {#if !draft.colors.length}
        <span class="slot on auto" style="--s:{shown[0]}"><small>Original</small></span>
      {/if}
      {#each draft.colors as c, i (i)}
        <span class="slot-wrap" in:fly={{ y: 8, duration: motion(180) }}>
          <button class="slot" class:on={slot === i} style="--s:{c}" onclick={() => { haptic(); slot = i; }} aria-label="Color {i + 1}">
            <i>{i + 1}</i>
          </button>
          {#if draft.colors.length > 1}
            <button class="slot-x" onclick={() => removeSlot(i)} aria-label="Quitar color {i + 1}"><Icon name="close" size={11} stroke={3} /></button>
          {/if}
        </span>
      {/each}
      {#if draft.colors.length < MAX_COLORS}
        <button class="slot add" onclick={addSlot} aria-label="Agregar color"><Icon name="plus" size={18} stroke={2.6} /></button>
      {/if}
    </div>
    <p class="hint">{draft.colors.length ? `Toca un color de abajo para cambiar el ${slot + 1}.` : "Toca un color de abajo o + para agregar hasta 5."}</p>

    <div class="colors">
      <button class="sw-btn auto" class:on={!draft.colors.length} style="--s:{info.baseColor}" onclick={reset} aria-label="Colores originales">
        <Icon name="undo" size={14} stroke={2.6} />
      </button>
      {#each SWATCHES as c}
        <button class="sw-btn" class:on={draft.colors[slot] === c} style="--s:{c}" onclick={() => setColor(c)} aria-label={c}></button>
      {/each}
      <label class="sw-btn custom" aria-label="Color propio">
        <Icon name="palette" size={15} />
        <input type="color" value={draft.colors[slot] || shown[0]} oninput={(e) => setColor(e.currentTarget.value)} />
      </label>
    </div>

    {#if info.icon}
      <div class="from-icon">
        <img src={info.icon} alt="" />
        <span class="ic-cols">
          {#each iconColors as c}
            <button class="sw-btn small" class:on={draft.colors[slot] === c} style="--s:{c}" onclick={() => setColor(c)} aria-label={c}></button>
          {:else}
            <small>Leyendo colores del ícono…</small>
          {/each}
        </span>
        <button class="use-icon" onclick={fromIcon} disabled={!iconColors.length}><Icon name="wand" size={15} /> Usar los del juego</button>
      </div>
    {/if}

    <p class="label">Intensidad <small>{draft.intensity}%</small></p>
    <input class="range" type="range" min="0" max="100" step="5" bind:value={draft.intensity} style="--c:{shown[0]}" />

    {#if bgInfo.angle}
      <p class="label">Dirección <small>{draft.angle}°</small></p>
      <input class="range" type="range" min="0" max="360" step="15" bind:value={draft.angle} style="--c:{shown[0]}" />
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
    background: linear-gradient(135deg, var(--bar));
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

  .slots {
    display: flex;
    flex-wrap: wrap;
    gap: 10px;
    align-items: center;
  }

  .slot-wrap {
    position: relative;
  }

  .slot {
    width: 46px;
    height: 46px;
    border-radius: 15px;
    background: var(--s);
    display: grid;
    place-items: center;
    border: 2px solid rgba(255, 255, 255, 0.1);
    transition: transform 0.2s var(--spring), box-shadow 0.2s;
  }

  .slot i {
    font-style: normal;
    font-weight: 900;
    font-size: 0.78rem;
    color: rgba(0, 0, 0, 0.55);
  }

  .slot.on {
    transform: translateY(-2px) scale(1.06);
    box-shadow: 0 0 0 2px #08070e, 0 0 0 4px var(--s), 0 8px 20px color-mix(in srgb, var(--s) 45%, transparent);
  }

  .slot.auto {
    width: auto;
    padding: 0 12px;
    color: #0b0912;
    font-weight: 800;
  }

  .slot.add {
    background: var(--card-strong);
    border: 2px dashed rgba(255, 255, 255, 0.2);
    color: var(--muted);
  }

  .slot-x {
    position: absolute;
    top: -6px;
    right: -6px;
    width: 20px;
    height: 20px;
    border-radius: 50%;
    display: grid;
    place-items: center;
    background: var(--surface);
    border: 1px solid var(--line);
    color: var(--text);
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
