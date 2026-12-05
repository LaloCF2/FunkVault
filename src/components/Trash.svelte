<script>
  import { flip } from "svelte/animate";
  import { fly, slide } from "svelte/transition";
  import Panel from "./Panel.svelte";
  import Icon from "./Icon.svelte";
  import Empty from "./Empty.svelte";
  import Loader from "./Loader.svelte";
  import SwipeRow from "./SwipeRow.svelte";
  import Sheet from "./Sheet.svelte";
  import { api, errorText, formatBytes, timeAgo } from "../lib/api.js";
  import { app, dirs, toast, motion, scan } from "../lib/store.svelte.js";
  import { restore } from "../lib/trash.js";
  import { refreshLibrary } from "../lib/downloads.svelte.js";
  import { haptic } from "../lib/haptics.js";

  let { onClose } = $props();

  let items = $state([]);
  let loading = $state(true);
  let confirmEmpty = $state(false);

  async function load() {
    loading = true;
    try {
      items = (await api.listTrash(dirs().trash, app.settings.trashDays || 7)) || [];
    } catch (e) {
      toast(errorText(e), "error");
    }
    loading = false;
  }
  load();

  let total = $derived(items.reduce((n, i) => n + (i.size || 0), 0));

  async function back(it) {
    const r = await restore(it);
    if (r) {
      items = items.filter((x) => x.id !== it.id);
      if (it.kind === "mod") scan(true);
      else refreshLibrary();
    }
  }

  async function purge(it) {
    try {
      await api.purgeTrash(dirs().trash, it.id);
      items = items.filter((x) => x.id !== it.id);
      toast(`Borrado para siempre: ${it.title}`);
    } catch (e) {
      toast(errorText(e), "error");
    }
  }

  async function emptyAll() {
    confirmEmpty = false;
    try {
      const n = await api.purgeTrash(dirs().trash, "");
      items = [];
      haptic("heavy");
      toast(`Papelera vacía (${n})`);
    } catch (e) {
      toast(errorText(e), "error");
    }
  }

  function where(it) {
    if (it.kind === "mod") {
      const eng = (it.engine_path || "").split("/").pop() || "motor";
      return `Mod de ${eng}/${it.folder}`;
    }
    return "Archivo de Descargas";
  }
</script>

<Panel {onClose} title="Papelera" subtitle={items.length ? `${items.length} cosa(s) · ${formatBytes(total)}` : "Lo que borras se guarda aquí"}>
  {#snippet actions()}
    {#if items.length}
      <button class="round" onclick={() => (confirmEmpty = true)} aria-label="Vaciar papelera"><Icon name="trash" size={20} /></button>
    {/if}
  {/snippet}

  <p class="hint">
    <Icon name="info" size={15} />
    Se vacía sola después de {app.settings.trashDays || 7} días. Desliza a la derecha para regresar o a la izquierda para borrar para siempre.
  </p>

  {#if loading}
    <div class="center"><Loader label="Abriendo papelera…" /></div>
  {:else if !items.length}
    <Empty icon="trash" title="La papelera está vacía" text="Cuando borres un mod o una descarga, aquí lo vas a encontrar por si te arrepientes." />
  {:else}
    <div class="list">
      {#each items as it (it.id)}
        <div animate:flip={{ duration: motion(300) }} in:fly={{ y: 14, duration: motion(300) }} out:slide={{ duration: motion(220) }}>
          <SwipeRow
            right={{ icon: "restore", label: "Regresar", color: "var(--ok)", run: () => back(it), remove: true }}
            left={{ icon: "trash", label: "Borrar", color: "var(--danger)", run: () => purge(it), remove: true }}
          >
            <div class="row">
              <span class="ico" class:mod={it.kind === "mod"}><Icon name={it.kind === "mod" ? "puzzle" : it.is_dir ? "folder" : "file"} size={20} /></span>
              <span class="txt">
                <b>{it.title}</b>
                <small>{where(it)} · {formatBytes(it.size)} · {timeAgo(it.deleted_at)}</small>
              </span>
              <button class="restore" onclick={() => back(it)}><Icon name="restore" size={17} /> Regresar</button>
            </div>
          </SwipeRow>
        </div>
      {/each}
    </div>
  {/if}
</Panel>

<Sheet open={confirmEmpty} onClose={() => (confirmEmpty = false)} title="¿Vaciar la papelera?">
  <p class="sub">Se borran para siempre {items.length} cosa(s) ({formatBytes(total)}). Esto sí no se puede deshacer.</p>
  <div class="btns">
    <button class="btn-ghost b" onclick={() => (confirmEmpty = false)}>Cancelar</button>
    <button class="b danger" onclick={emptyAll}>Vaciar</button>
  </div>
</Sheet>

<style>
  .round {
    width: 44px;
    height: 44px;
    flex: none;
    border-radius: 14px;
    display: grid;
    place-items: center;
    color: var(--danger);
    background: var(--card);
    border: 1px solid var(--line);
  }

  .hint {
    display: flex;
    gap: 8px;
    align-items: flex-start;
    margin: 0 0 14px;
    padding: 10px 12px;
    border-radius: 14px;
    font-size: 0.8rem;
    line-height: 1.45;
    color: var(--muted);
    background: rgba(255, 255, 255, 0.04);
  }

  .center {
    display: grid;
    place-items: center;
    padding: 40px 0;
    color: var(--accent);
  }

  .list {
    display: flex;
    flex-direction: column;
    gap: 9px;
  }

  .row {
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 11px 11px 11px 12px;
    border-radius: 18px;
    background: var(--surface-2);
    border: 1px solid var(--line);
  }

  .ico {
    width: 42px;
    height: 42px;
    flex: none;
    border-radius: 13px;
    display: grid;
    place-items: center;
    color: var(--accent-3);
    background: rgba(46, 230, 255, 0.1);
  }

  .ico.mod {
    color: var(--accent);
    background: rgba(179, 136, 255, 0.12);
  }

  .txt {
    flex: 1;
    min-width: 0;
  }

  .txt b {
    display: block;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .txt small {
    display: block;
    margin-top: 2px;
    font-size: 0.74rem;
    color: var(--muted);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .restore {
    flex: none;
    display: flex;
    align-items: center;
    gap: 5px;
    padding: 8px 10px;
    border-radius: 12px;
    font-size: 0.78rem;
    font-weight: 800;
    color: var(--ok);
    background: rgba(74, 222, 128, 0.1);
  }

  .sub {
    margin: 0 0 14px;
    color: var(--muted);
    line-height: 1.5;
  }

  .btns {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 10px;
  }

  .b {
    padding: 14px;
    border-radius: 14px;
    font-weight: 800;
  }

  .danger {
    color: #fff;
    background: var(--danger);
  }
</style>
