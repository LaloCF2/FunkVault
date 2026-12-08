<script>
  // Vincular mods con su ficha de GameBanana para que la app avise cuando salga versión nueva.
  // Un mod: buscas y eliges. Todos: la app busca cada uno y te propone los que se parecen.
  import { fade, slide } from "svelte/transition";
  import { api, errorText, log } from "../lib/api.js";
  import { toast, motion } from "../lib/store.svelte.js";
  import { search, profile } from "../lib/gamebanana.js";
  import { checkModUpdates } from "../lib/modupdates.svelte.js";
  import { haptic } from "../lib/haptics.js";
  import Sheet from "./Sheet.svelte";
  import Icon from "./Icon.svelte";
  import Loader from "./Loader.svelte";

  /** mods: [mod] (uno = buscar a mano, varios = automático) */
  let { engine, folder, mods = null, onClose, onLinked = () => {} } = $props();

  let open = $derived(Boolean(mods?.length));
  let single = $derived(mods?.length === 1);

  let query = $state("");
  let results = $state([]);
  let busy = $state(false);
  let saving = $state("");

  // Automático
  let matches = $state([]);
  let progress = $state(0);
  let scanning = $state(false);

  const norm = (s) =>
    String(s || "")
      .toLowerCase()
      .normalize("NFD")
      .replace(/[̀-ͯ]/g, "")
      .replace(/\b(vs\.?|versus|fnf|friday night funkin'?|mod|port|mobile|android|psych|v-?slice)\b/g, " ")
      .replace(/[^a-z0-9]+/g, " ")
      .trim();

  /** Qué tanto se parecen dos nombres (0 a 1). */
  function similar(a, b) {
    const x = norm(a);
    const y = norm(b);
    if (!x || !y) return 0;
    if (x === y) return 1;
    const wa = new Set(x.split(" "));
    const wb = new Set(y.split(" "));
    const common = [...wa].filter((w) => wb.has(w)).length;
    return (2 * common) / (wa.size + wb.size);
  }

  $effect(() => {
    if (!open) return;
    if (single) {
      query = mods[0].title || mods[0].id;
      results = [];
      runSearch();
    } else {
      autoMatch();
    }
  });

  async function runSearch() {
    const q = query.trim();
    if (!q) return;
    busy = true;
    try {
      results = (await search(q)).slice(0, 12);
    } catch (e) {
      toast(errorText(e), "error");
    }
    busy = false;
  }

  async function link(mod, card) {
    saving = `${mod.uid || mod.id}`;
    try {
      const p = await profile(card.id);
      const meta = {
        ...(mod.meta || {}),
        origin: { type: "gb", id: card.id, title: p.name || card.name, stamp: p.updated || 0 },
      };
      await api.setModMeta(engine.path, folder, mod.id, mod.in_disabled, meta);
      mod.meta = meta;
      log("info", `Vinculado con GameBanana: ${mod.title} → ${card.name} (${card.id})`);
      saving = "";
      return true;
    } catch (e) {
      toast(`${mod.title}: ${errorText(e)}`, "error");
      saving = "";
      return false;
    }
  }

  async function pickOne(card) {
    haptic();
    if (await link(mods[0], card)) {
      toast(`Listo: te aviso cuando «${card.name}» tenga versión nueva`);
      onLinked();
      onClose();
    }
  }

  async function autoMatch() {
    scanning = true;
    matches = [];
    progress = 0;
    const list = mods.filter((m) => !m.meta?.origin);
    let i = 0;
    // De 3 en 3 para no saturar GameBanana.
    async function next() {
      while (i < list.length && open) {
        const m = list[i++];
        try {
          const res = await search(m.title || m.id);
          let best = null;
          let score = 0;
          for (const r of res.slice(0, 8)) {
            const sc = Math.max(similar(m.title, r.name), similar(m.id, r.name));
            if (sc > score) {
              score = sc;
              best = r;
            }
          }
          if (best && score >= 0.6) matches = [...matches, { mod: m, card: best, score, on: score >= 0.8 }];
        } catch {
          /* sin internet o GameBanana ocupado: se salta */
        }
        progress += 1;
      }
    }
    await Promise.all([next(), next(), next()]);
    matches = matches.sort((a, b) => b.score - a.score);
    scanning = false;
  }

  async function linkSelected() {
    haptic();
    const chosen = matches.filter((m) => m.on);
    let ok = 0;
    for (const m of chosen) if (await link(m.mod, m.card)) ok++;
    if (ok) {
      toast(`${ok} mod(s) vinculados con GameBanana`);
      onLinked();
      checkModUpdates(true);
    }
    onClose();
  }
</script>

<Sheet {open} onClose={() => !saving && onClose()} title={single ? "Buscar en GameBanana" : "Vincular mods con GameBanana"} subtitle={single ? "Elige su ficha y te aviso cuando suban una versión nueva." : "Busqué tus mods en GameBanana. Marca los que sí son y te aviso cuando tengan versión nueva."}>
  {#if single}
    <div class="srow">
      <input class="field" bind:value={query} placeholder="Nombre del mod" onkeydown={(e) => e.key === "Enter" && runSearch()} />
      <button class="btn btn-main small" onclick={runSearch} disabled={busy}><Icon name="search" size={16} /></button>
    </div>
    {#if busy}
      <div class="center"><Loader size={7} /></div>
    {:else}
      <div class="results">
        {#each results as r, i (r.id)}
          <button class="res" in:fade={{ duration: motion(200), delay: motion(i * 30) }} onclick={() => pickOne(r)} disabled={Boolean(saving)}>
            {#if r.image}<img src={r.image} alt="" loading="lazy" />{:else}<span class="ph"></span>{/if}
            <span class="rt"><b>{r.name}</b><small>{r.author}{r.category ? ` · ${r.category}` : ""}</small></span>
            {#if saving}<Loader size={5} />{:else}<Icon name="link" size={17} />{/if}
          </button>
        {:else}
          <p class="empty">No salió nada. Prueba con otro nombre.</p>
        {/each}
      </div>
    {/if}
  {:else}
    {#if scanning}
      <div class="scan">
        <Loader size={6} />
        <span>Buscando {progress} de {mods?.filter((m) => !m.meta?.origin).length || 0}…</span>
      </div>
      <div class="pbar"><i style="width:{(progress / Math.max(1, mods?.filter((m) => !m.meta?.origin).length || 1)) * 100}%"></i></div>
    {/if}
    <div class="results">
      {#each matches as m (m.mod.uid || m.mod.id)}
        <button class="res match" class:on={m.on} transition:slide={{ duration: motion(220) }} onclick={() => { haptic(); m.on = !m.on; }}>
          <span class="tick"><Icon name="check" size={14} stroke={3} /></span>
          {#if m.card.image}<img src={m.card.image} alt="" loading="lazy" />{:else}<span class="ph"></span>{/if}
          <span class="rt"><b>{m.mod.title}</b><small>→ {m.card.name}{m.card.author ? ` · ${m.card.author}` : ""}</small></span>
          <span class="score" class:hi={m.score >= 0.8}>{Math.round(m.score * 100)}%</span>
        </button>
      {/each}
    </div>
    {#if !scanning && !matches.length}
      <p class="empty">No encontré tus mods en GameBanana (o ya estaban vinculados). Puedes buscar uno por uno desde su menú.</p>
    {/if}
    {#if !scanning && matches.length}
      <button class="btn btn-main full" onclick={linkSelected} disabled={!matches.some((m) => m.on) || Boolean(saving)}>
        {#if saving}<Loader size={5} color="#fff" />{:else}Vincular {matches.filter((m) => m.on).length}{/if}
      </button>
    {/if}
  {/if}
</Sheet>

<style>
  .srow {
    display: flex;
    gap: 8px;
  }

  .srow .field {
    flex: 1;
    min-width: 0;
  }

  .center {
    display: grid;
    place-items: center;
    padding: 30px 0;
  }

  .results {
    display: grid;
    gap: 8px;
    margin: 12px 0;
  }

  .res {
    display: flex;
    align-items: center;
    gap: 11px;
    padding: 8px 12px 8px 8px;
    border-radius: 15px;
    text-align: left;
    background: rgba(255, 255, 255, 0.05);
    border: 1px solid var(--line);
    transition:
      transform 0.25s var(--spring, ease),
      border-color 0.25s,
      background 0.25s;
  }

  .res:active {
    transform: scale(0.98);
  }

  .res img,
  .res .ph {
    flex: none;
    width: 62px;
    height: 40px;
    object-fit: cover;
    border-radius: 9px;
    background: rgba(255, 255, 255, 0.06);
  }

  .rt {
    flex: 1;
    min-width: 0;
    display: grid;
  }

  .rt b,
  .rt small {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .rt small {
    color: var(--muted);
    font-size: 0.74rem;
  }

  .match .tick {
    flex: none;
    width: 22px;
    height: 22px;
    display: grid;
    place-items: center;
    border-radius: 7px;
    border: 2px solid var(--line);
    color: transparent;
    transition:
      background 0.2s,
      color 0.2s,
      border-color 0.2s;
  }

  .match.on {
    border-color: rgba(46, 230, 255, 0.45);
    background: rgba(46, 230, 255, 0.08);
  }

  .match.on .tick {
    background: var(--accent-3);
    border-color: var(--accent-3);
    color: #0b0912;
  }

  .score {
    flex: none;
    font-size: 0.72rem;
    font-weight: 800;
    color: var(--warn);
  }

  .score.hi {
    color: var(--accent-3);
  }

  .scan {
    display: flex;
    align-items: center;
    gap: 10px;
    color: var(--muted);
    font-size: 0.86rem;
    margin-top: 6px;
  }

  .pbar {
    height: 5px;
    border-radius: 9px;
    margin: 10px 0 4px;
    overflow: hidden;
    background: rgba(255, 255, 255, 0.07);
  }

  .pbar i {
    display: block;
    height: 100%;
    border-radius: inherit;
    background: linear-gradient(90deg, var(--accent), var(--accent-3));
    transition: width 0.35s ease;
  }

  .empty {
    color: var(--muted);
    font-size: 0.86rem;
    text-align: center;
    margin: 18px 0;
  }
</style>
