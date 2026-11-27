<script>
  import { app, engineInfo } from "../lib/store.svelte.js";
  import { checkCompat } from "../lib/compat.js";
  import Icon from "./Icon.svelte";

  const levelIco = { ok: "check", warn: "alert", bad: "close", unknown: "info" };

  // Lista horizontal para elegir motor (y carpeta mods/addons).
  let { selected = $bindable(""), folder = $bindable("mods"), exclude = "", modKind = null } = $props();

  let engines = $derived(app.engines.filter((e) => e.path !== exclude));
  let current = $derived(engines.find((e) => e.path === selected) || null);
</script>

{#if engines.length === 0}
  <p class="none">No hay otros motores detectados.</p>
{:else}
  <div class="engines">
    {#each engines as e (e.path)}
      {@const ei = engineInfo(e)}
      {@const c = modKind ? checkCompat(modKind, e.kind, ei.baseVersion) : null}
      <button
        class="eng"
        class:sel={e.path === selected}
        style="--c:{ei.style.color}; --g:{ei.style.glow}"
        onclick={() => {
          selected = e.path;
          folder = "mods";
        }}
      >
        {#if ei.icon}<img src={ei.icon} alt="" />{:else}<div class="letter">{ei.style.label}</div>{/if}
        <b>{ei.fullName}</b>
        <small>{ei.baseVersion ? "v" + ei.baseVersion : e.id}</small>
        {#if c}<i class="dot {c.level}"><Icon name={levelIco[c.level]} size={11} stroke={3.2} /></i>{/if}
      </button>
    {/each}
  </div>
  {#if current && current.folders.length > 1}
    <div class="folders">
      {#each current.folders as f}
        <button class:on={folder === f.name} onclick={() => (folder = f.name)}>{f.name}/</button>
      {/each}
    </div>
  {/if}
{/if}

<style>
  .none {
    color: var(--muted);
    font-size: 0.88rem;
  }

  .engines {
    display: flex;
    gap: 10px;
    overflow-x: auto;
    padding: 4px 2px 10px;
    margin: 0 -2px;
    scrollbar-width: none;
  }

  .eng {
    flex: none;
    width: 116px;
    padding: 14px 8px 12px;
    border-radius: 18px;
    background: var(--card);
    border: 2px solid transparent;
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 6px;
    position: relative;
    transition: border-color 0.25s, background 0.25s, transform 0.25s var(--spring);
  }

  .eng.sel {
    border-color: var(--c);
    background: color-mix(in srgb, var(--c) 16%, var(--card-solid));
    box-shadow: 0 0 22px var(--g);
    transform: translateY(-2px);
  }

  .eng img,
  .letter {
    width: 48px;
    height: 48px;
    border-radius: 15px;
  }

  .letter {
    display: grid;
    place-items: center;
    font-weight: 900;
    color: #0b0912;
    background: var(--c);
  }

  .eng b {
    font-size: 0.78rem;
    text-align: center;
    line-height: 1.2;
    display: -webkit-box;
    -webkit-line-clamp: 2;
    line-clamp: 2;
    -webkit-box-orient: vertical;
    overflow: hidden;
  }

  .eng small {
    font-size: 0.68rem;
    color: var(--muted);
  }

  .dot {
    position: absolute;
    top: 8px;
    right: 8px;
    width: 19px;
    height: 19px;
    border-radius: 50%;
    display: grid;
    place-items: center;
    font-style: normal;
    font-weight: 900;
    font-size: 0.68rem;
    color: #0b0912;
  }

  .dot.ok {
    background: var(--ok);
  }

  .dot.warn {
    background: var(--warn);
  }

  .dot.bad {
    background: var(--danger);
  }

  .dot.unknown {
    background: #94a3b8;
  }

  .folders {
    display: flex;
    gap: 8px;
    margin-top: 6px;
  }

  .folders button {
    flex: 1;
    padding: 10px;
    border-radius: 12px;
    background: var(--card);
    border: 1px solid var(--line);
    color: var(--muted);
    font-weight: 700;
  }

  .folders button.on {
    background: var(--accent);
    color: #0b0912;
  }
</style>
