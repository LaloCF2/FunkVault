<script module>
  // Resultados guardados por mod mientras la app está abierta: al volver a entrar, salen al instante.
  const memo = new Map();
</script>

<script>
  // Herramientas de porter para un mod (Modo creador).
  import { untrack } from "svelte";
  import { slide, fly } from "svelte/transition";
  import Panel from "./Panel.svelte";
  import Icon from "./Icon.svelte";
  import Loader from "./Loader.svelte";
  import { api, errorText, formatBytes, onProgress } from "../lib/api.js";
  import { app, dirs, toast, motion, engineInfo } from "../lib/store.svelte.js";
  import { WEB } from "../lib/config.js";
  import { haptic } from "../lib/haptics.js";
  import * as safApi from "../lib/saf.js";

  /** mod: { id, title, description }, modPath, engine */
  let { mod, modPath, engine, onClose, onExplore, onSprites } = $props();

  let info = $derived(engineInfo(engine));
  let isSaf = $derived(Boolean(safApi.safPath(modPath)));
  let open = $state("");

  const TOOLS = [
    { id: "sprites", group: "check", icon: "image", color: "#ff6b7a", title: "Spritesheets", text: "Frames que se salen del PNG, PNG que falta y animaciones del personaje que no existen en el XML." },
    { id: "songs", group: "check", icon: "music", color: "#ffd166", title: "Canciones y semanas", text: "Charts dañados, Inst o Voices que faltan y semanas que piden canciones que no están." },
    { id: "case", group: "check", icon: "tag", color: "#2ee6ff", title: "Mayúsculas y minúsculas", text: "Lo que piden los scripts vs. cómo se llaman los archivos. Bf.png ≠ bf.png dentro del APK." },
    { id: "pc", group: "check", icon: "cpu", color: "#ff9f43", title: "Cosas de PC", text: "Comandos, teclado/mouse, ventanas, shaders y videos que fallan en el celular." },
    { id: "orphans", group: "check", icon: "dupe", color: "#ff5fb0", title: "Archivos sin usar", text: "Imágenes, audios y videos que nada carga: apártalos y baja el peso." },
    { id: "dups", group: "check", icon: "copy", color: "#7c5cff", title: "Archivos repetidos", text: "Archivos idénticos dentro del mod (el mismo PNG en dos lugares, etc.)." },
    { id: "replace", group: "edit", icon: "search", color: "#2ee6ff", title: "Buscar y reemplazar en todo el mod", text: "Cambia un texto en todos los scripts, JSON y XML de una vez (con vista previa)." },
    { id: "audio", group: "edit", icon: "music", color: "#4ade80", title: "Comprimir audio", text: "Baja el peso de los .ogg (canciones y sonidos) con la calidad que elijas." },
    { id: "credits", group: "edit", icon: "user", color: "#facc15", title: "Créditos", text: "Edita los créditos del mod sin pelearte con el formato." },
    { id: "publish", group: "edit", icon: "send", color: "#b388ff", title: "Paquete para publicar", text: "Zip listo con buen nombre + texto para YouTube y Telegram." },
  ];

  function toggle(id) {
    haptic();
    open = open === id ? "" : id;
    if (open === "case" && !caseRep) runCase(false);
    if (open === "sprites" && !spr) runSprites();
    if (open === "songs" && !songsRep) runSongs();
    if (open === "dups" && !dups) runDups();
    if (open === "pc" && !pcRep) runPc();
    if (open === "orphans" && !orph) runOrphans();
    if (open === "audio" && oggOk === null) api.oggAvailable().then((v) => (oggOk = v));
    if (open === "credits" && !credits) loadCredits();
    if (open === "publish" && !auditInfo) prepPublish();
  }

  const levelIco = { bad: "close", warn: "alert", info: "info", fixable: "wand", fixed: "check" };

  // ---------- Revisar todo ----------
  let allBusy = $state(false);
  async function runAll() {
    haptic();
    allBusy = true;
    open = "";
    const all = (p) => Promise.allSettled([runSprites(p), runSongs(p), runCase(false, p), runPc(p), runOrphans(p), runDups(p)]);
    // FNF oficial: se copia el mod una sola vez y se revisa esa copia con todo.
    if (isSaf) await safApi.withLocalCopy(modPath, all).catch((e) => toast(errorText(e), "error"));
    else await all(modPath);
    allBusy = false;
    haptic("confirm");
  }

  const SHORT = { sprites: "Sprites", songs: "Canciones", case: "Mayúsculas", pc: "De PC", orphans: "Sin usar", dups: "Repetidos" };
  const bad = (items) => (items || []).filter((i) => i.level === "bad" || i.level === "fixable").length;
  let summary = $derived([
    { id: "sprites", n: spr ? bad(spr.items) : null, done: Boolean(spr) },
    { id: "songs", n: songsRep ? bad(songsRep.items) : null, done: Boolean(songsRep) },
    { id: "case", n: caseRep ? caseRep.items.filter((i) => i.level !== "fixed").length : null, done: Boolean(caseRep) },
    { id: "pc", n: pcRep ? pcRep.filter((i) => i.level !== "info").length : null, done: Boolean(pcRep) },
    { id: "orphans", n: orph ? orph.items.length : null, done: Boolean(orph), extra: orph?.total },
    { id: "dups", n: dups ? dups.groups.length : null, done: Boolean(dups), extra: dups?.wasted },
  ]);
  let anyDone = $derived(summary.some((x) => x.done));

  function openTool(id) {
    haptic();
    open = id;
    requestAnimationFrame(() => document.getElementById(`pt-${id}`)?.scrollIntoView({ behavior: "smooth", block: "start" }));
  }

  // ---------- Spritesheets ----------
  let spr = $state(memo.get(untrack(() => modPath))?.spr ?? null);
  let sprBusy = $state(false);
  async function runSprites(p = modPath) {
    sprBusy = true;
    try {
      spr = await api.spriteCheck(p);
    } catch (e) {
      toast(errorText(e), "error");
    }
    sprBusy = false;
  }

  // ---------- Canciones ----------
  let songsRep = $state(memo.get(untrack(() => modPath))?.songsRep ?? null);
  let songsBusy = $state(false);
  async function runSongs(p = modPath) {
    songsBusy = true;
    try {
      songsRep = await api.songCheck(p);
    } catch (e) {
      toast(errorText(e), "error");
    }
    songsBusy = false;
  }

  // ---------- Repetidos ----------
  let dups = $state(memo.get(untrack(() => modPath))?.dups ?? null);
  let dupsBusy = $state(false);
  async function runDups(p = modPath) {
    dupsBusy = true;
    try {
      dups = await api.dupFiles(p);
    } catch (e) {
      toast(errorText(e), "error");
    }
    dupsBusy = false;
  }

  // ---------- Buscar y reemplazar ----------
  let rFind = $state("");
  let rRepl = $state("");
  let rCase = $state(false);
  let rRes = $state(null);
  let rBusy = $state(false);
  async function runReplace(apply) {
    if (!rFind) return toast("Escribe qué buscar", "error");
    rBusy = true;
    try {
      rRes = await api.modReplace(modPath, rFind, rRepl, rCase, apply, apply ? `${dirs().backups}/Reemplazos/${mod.id.replace(/[\\/:*?"<>|]/g, "_")}` : null);
      if (apply) {
        haptic("confirm");
        toast(`${rRes.total} cambio(s) en ${rRes.files.length} archivo(s). Los originales quedaron en Respaldos/Reemplazos.`);
        caseRep = null;
        spr = null;
      }
    } catch (e) {
      toast(errorText(e), "error");
    }
    rBusy = false;
  }

  // Guardar y recuperar resultados (para no volver a revisar si sales y entras).
  $effect(() => {
    memo.set(modPath, { spr, songsRep, dups, caseRep, pcRep, orph });
  });

  // ---------- Mayúsculas ----------
  let caseRep = $state(memo.get(untrack(() => modPath))?.caseRep ?? null);
  let caseBusy = $state(false);
  async function runCase(fix, p = modPath) {
    caseBusy = true;
    try {
      caseRep = await api.caseCheck(p, fix);
      if (fix) {
        haptic("confirm");
        toast(`${caseRep.fixed} nombre(s) corregidos`);
      }
    } catch (e) {
      toast(errorText(e), "error");
    }
    caseBusy = false;
  }
  let caseFixable = $derived(caseRep?.items.filter((i) => i.level === "fixable").length || 0);

  // ---------- Cosas de PC ----------
  let pcRep = $state(memo.get(untrack(() => modPath))?.pcRep ?? null);
  let pcBusy = $state(false);
  async function runPc(p = modPath) {
    pcBusy = true;
    try {
      pcRep = await api.pcCheck(p);
    } catch (e) {
      toast(errorText(e), "error");
    }
    pcBusy = false;
  }

  // ---------- Sin usar ----------
  let orph = $state(memo.get(untrack(() => modPath))?.orph ?? null);
  let orphBusy = $state(false);
  let orphPick = $state(untrack(() => orph?.items.map((i) => i.path) || []));
  async function runOrphans(p = modPath) {
    orphBusy = true;
    try {
      orph = await api.findOrphans(p);
      orphPick = orph.items.map((i) => i.path);
    } catch (e) {
      toast(errorText(e), "error");
    }
    orphBusy = false;
  }
  let orphSize = $derived(orph ? orph.items.filter((i) => orphPick.includes(i.path)).reduce((a, i) => a + i.size, 0) : 0);
  async function moveOrph() {
    orphBusy = true;
    try {
      const n = await api.moveOrphans(modPath, orphPick, `${dirs().backups}/Sin usar/${mod.id.replace(/[\\/:*?"<>|]/g, "_")}`);
      haptic("confirm");
      toast(`${n} archivo(s) apartados (${formatBytes(orphSize)}). Si algo falta en el juego, regrésalos desde Respaldos/Sin usar.`);
      await runOrphans();
    } catch (e) {
      toast(errorText(e), "error");
    }
    orphBusy = false;
  }

  // ---------- Audio ----------
  let oggOk = $state(null);
  let quality = $state(0.2);
  let oggBusy = $state(false);
  let oggProg = $state({ done: 0, total: 0 });
  let oggRes = $state(null);
  const QUALITIES = [
    { q: 0.4, label: "Ligera", hint: "Casi igual al original" },
    { q: 0.2, label: "Media", hint: "Buen balance (recomendada)" },
    { q: 0.0, label: "Fuerte", hint: "Pesa mucho menos; se nota un poco" },
  ];
  async function runOgg() {
    oggBusy = true;
    oggRes = null;
    const id = "ogg-" + Date.now();
    const stop = await onProgress((p) => {
      if (p.id === id) oggProg = { done: p.done, total: p.total };
    });
    try {
      oggRes = await api.optimizeOggs(id, modPath, `${dirs().backups}/Audio original/${mod.id.replace(/[\\/:*?"<>|]/g, "_")}`, quality);
      haptic("confirm");
    } catch (e) {
      toast(errorText(e), "error");
    }
    stop?.();
    oggBusy = false;
  }

  // ---------- Créditos ----------
  let credits = $state(null); // { kind: "psych" | "vslice", rows: [...] }
  let creditsBusy = $state(false);
  let polyRaw = null;

  const read = (rel) => (isSaf ? safApi.readText(`${modPath}/${rel}`) : api.fsReadText(`${modPath}/${rel}`));
  const write = (rel, text) => (isSaf ? safApi.writeText(`${modPath}/${rel}`, text) : api.fsWriteText(`${modPath}/${rel}`, text, `${dirs().backups}/Editados`));

  async function loadCredits() {
    creditsBusy = true;
    try {
      const poly = await read("_polymod_meta.json").catch(() => null);
      if (poly) {
        polyRaw = JSON.parse(poly.replace(/,\s*([}\]])/g, "$1"));
        const list = Array.isArray(polyRaw.contributors) ? polyRaw.contributors : [];
        credits = { kind: "vslice", rows: list.map((c) => ({ name: c.name || "", role: c.role || "", url: c.url || "" })) };
      } else {
        const txt = await read("data/credits.txt").catch(() => "");
        const rows = String(txt || "")
          .split(/\r?\n/)
          .filter((l) => l.trim())
          .map((l) => {
            const p = l.split("::");
            if (p.length < 2) return { section: true, name: p[0].trim() };
            return { section: false, name: p[0] || "", icon: p[1] || "", desc: p[2] || "", link: p[3] || "", color: p[4] || "" };
          });
        credits = { kind: "psych", rows };
      }
    } catch (e) {
      toast(errorText(e), "error");
      credits = { kind: "psych", rows: [] };
    }
    creditsBusy = false;
  }

  function addRow(section = false) {
    haptic();
    const row = credits.kind === "vslice" ? { name: "", role: "", url: "" } : section ? { section: true, name: "Nueva sección" } : { section: false, name: "", icon: "", desc: "", link: "", color: "" };
    credits.rows = [...credits.rows, row];
  }

  function moveRow(i, d) {
    const r = [...credits.rows];
    const j = i + d;
    if (j < 0 || j >= r.length) return;
    [r[i], r[j]] = [r[j], r[i]];
    credits.rows = r;
  }

  function delRow(i) {
    credits.rows = credits.rows.filter((_, k) => k !== i);
  }

  async function saveCredits() {
    creditsBusy = true;
    try {
      if (credits.kind === "vslice") {
        const out = { ...(polyRaw || {}), contributors: credits.rows.filter((r) => r.name.trim()).map((r) => ({ name: r.name.trim(), role: r.role.trim(), ...(r.url.trim() ? { url: r.url.trim() } : {}) })) };
        await write("_polymod_meta.json", JSON.stringify(out, null, 2));
      } else {
        const text = credits.rows
          .filter((r) => r.name.trim())
          .map((r) => (r.section ? r.name.trim() : [r.name, r.icon, r.desc, r.link, r.color.replace("#", "")].map((x) => String(x || "").trim()).join("::")))
          .join("\n");
        await write("data/credits.txt", text + "\n");
      }
      haptic("confirm");
      toast("Créditos guardados");
    } catch (e) {
      toast(errorText(e), "error");
    }
    creditsBusy = false;
  }

  // ---------- Paquete para publicar ----------
  let auditInfo = $state(null);
  let pub = $state({ name: "", version: "", original: "", gama: "media", notes: "", link: "" });
  let pubBusy = $state(false);
  let zipPath = $state("");
  let txtTab = $state("yt");

  async function prepPublish() {
    pub.name = mod.title;
    auditInfo = await api.auditMod(modPath).catch(() => ({}));
  }

  let engineLabel = $derived(`${info.style.name === "Otro" ? info.fullName : info.style.name}${info.baseVersion ? " " + info.baseVersion : ""}`);
  let porter = $derived(app.settings.creatorName || "LaloCF");
  const GAMAS = { baja: "Gama baja", media: "Gama media", alta: "Gama alta" };

  let ytText = $derived(
    [
      `${pub.name}${pub.version ? " " + pub.version : ""} | FNF Port para ${engineLabel} (Android)`,
      "",
      pub.notes.trim(),
      pub.notes.trim() ? "" : null,
      `• Motor: ${engineLabel}`,
      info.fnfVersion ? `• Versión de FNF: ${info.fnfVersion}` : null,
      auditInfo?.size ? `• Peso: ${formatBytes(auditInfo.size)}` : null,
      `• Recomendado: ${GAMAS[pub.gama]}`,
      pub.original.trim() ? `• Mod original: ${pub.original.trim()}` : null,
      `• Port: ${porter}`,
      "",
      pub.link.trim() ? `Descarga: ${pub.link.trim()}` : "Descarga: (pega aquí tu enlace)",
      `Más ports: ${WEB.ports}`,
      `Canal de Telegram: ${WEB.telegram}`,
      "",
      "Instálalo fácil con FunkVault: abre el .zip con la app y elige tu motor.",
      "",
      `#FNF #FridayNightFunkin #${(info.style.name || "Psych").replace(/\s/g, "")} #Android #Mods`,
    ]
      .filter((l) => l !== null)
      .join("\n")
  );

  let tgText = $derived(
    [
      `${pub.name}${pub.version ? " " + pub.version : ""}`,
      `Port para ${engineLabel}`,
      "",
      auditInfo?.size ? `Peso: ${formatBytes(auditInfo.size)} · ${GAMAS[pub.gama]}` : GAMAS[pub.gama],
      pub.original.trim() ? `Original: ${pub.original.trim()}` : null,
      `Port: ${porter}`,
      pub.notes.trim() ? "\n" + pub.notes.trim() : null,
      "",
      pub.link.trim() ? `Descarga: ${pub.link.trim()}` : "Descarga: (tu enlace)",
      `Ábrelo con FunkVault para instalarlo solito.`,
    ]
      .filter((l) => l !== null)
      .join("\n")
  );

  const zipName = () => `${pub.name}${pub.version ? " " + pub.version : ""} [${engineLabel}] - ${porter}`.replace(/[\\/:*?"<>|]/g, "_").trim();

  async function makeZip() {
    pubBusy = true;
    try {
      const out = await api.exportMod(modPath, `${dirs().exports}/Publicar`);
      const name = zipName() + ".zip";
      zipPath = await api.fsRename(out, name).catch(() => out);
      await api.fsWriteText(`${dirs().exports}/Publicar/${zipName()} - textos.txt`, `YOUTUBE\n\n${ytText}\n\n----------\n\nTELEGRAM\n\n${tgText}\n`);
      haptic("confirm");
      toast(`Listo: ${name}`, "ok", { label: "Compartir", run: () => api.native("shareFile", { path: zipPath }).catch((e) => toast(errorText(e), "error")) });
    } catch (e) {
      toast(errorText(e), "error");
    }
    pubBusy = false;
  }

  async function copy(t) {
    try {
      await navigator.clipboard.writeText(t);
      haptic("confirm");
      toast("Copiado");
    } catch {
      toast("No se pudo copiar", "error");
    }
  }
</script>

<Panel {onClose} title="Herramientas de porter" subtitle={mod.title}>
  <div class="quick">
    {#if !isSaf}
      <button onclick={() => onExplore?.()}><Icon name="folderOpen" size={18} /> Ver archivos</button>
    {/if}
    <button onclick={() => onSprites?.()}><Icon name="wand" size={18} /> Spritesheet Generator</button>
  </div>

  <div class="all">
    <div class="all-head">
      <span class="all-ico"><Icon name="bolt" size={22} /></span>
      <span class="all-tx"><b>Revisar todo</b><small>Spritesheets, canciones, mayúsculas, cosas de PC, sin usar y repetidos, de un jalón</small></span>
      <button class="btn btn-main" onclick={runAll} disabled={allBusy}>{#if allBusy}<Loader size={5} color="#fff" />{:else}Revisar{/if}</button>
    </div>
    {#if anyDone || allBusy}
      <div class="sum" transition:slide={{ duration: motion(220) }}>
        {#each summary as x}
          {@const t = TOOLS.find((tt) => tt.id === x.id)}
          <button class="sum-chip" class:ok={x.done && !x.n} class:warn={x.n} style="--c:{t.color}" onclick={() => openTool(x.id)}>
            <Icon name={t.icon} size={14} />
            <span>{SHORT[x.id]}</span>
            <b>{#if !x.done}{allBusy ? "…" : "—"}{:else if x.n}{x.n}{:else}<Icon name="check" size={12} stroke={3} />{/if}</b>
          </button>
        {/each}
      </div>
    {/if}
  </div>

  <div class="tools">
    {#each TOOLS as t, i (t.id)}
      {#if i === 0 || TOOLS[i - 1].group !== t.group}
        <p class="group">{t.group === "check" ? "Revisar" : "Editar y publicar"}</p>
      {/if}
      <section class="tool" id="pt-{t.id}" class:open={open === t.id} style="--c:{t.color}; --d:{Math.min(i, 6) * 35}ms">
        <button class="head" onclick={() => toggle(t.id)}>
          <span class="ico"><Icon name={t.icon} size={21} /></span>
          <span class="tx"><b>{t.title}</b><small>{t.text}</small></span>
          <span class="chev" class:rot={open === t.id}><Icon name="chevron" size={17} /></span>
        </button>

        {#if open === t.id}
          <div class="body" transition:slide={{ duration: motion(260) }}>
            {#if t.id === "sprites"}
              {#if sprBusy && !spr}
                <div class="center"><Loader label="Leyendo XML y personajes…" /></div>
              {:else if spr}
                <p class="note">Revisé {spr.checked} spritesheet(s).</p>
                {#each spr.items as it}
                  <div class="issue {it.level}"><Icon name={levelIco[it.level] || "info"} size={15} stroke={2.6} /><span><b>{it.path}</b><small>{it.text}</small></span></div>
                {:else}
                  <p class="good"><Icon name="check" size={16} /> Los XML cuadran con sus PNG y las animaciones existen.</p>
                {/each}
                <button class="btn ghost full" onclick={() => runSprites()} disabled={sprBusy}><Icon name="refresh" size={16} /> Revisar otra vez</button>
              {/if}
            {:else if t.id === "songs"}
              {#if songsBusy && !songsRep}
                <div class="center"><Loader label="Revisando charts y audios…" /></div>
              {:else if songsRep}
                <p class="note">{songsRep.checked} canción(es) con chart en data/.</p>
                {#each songsRep.items as it}
                  <div class="issue {it.level}"><Icon name={levelIco[it.level] || "info"} size={15} stroke={2.6} /><span><b>{it.path}</b><small>{it.text}</small></span></div>
                {:else}
                  <p class="good"><Icon name="check" size={16} /> Cada canción tiene su chart, Inst y voces.</p>
                {/each}
                <button class="btn ghost full" onclick={() => runSongs()} disabled={songsBusy}><Icon name="refresh" size={16} /> Revisar otra vez</button>
              {/if}
            {:else if t.id === "dups"}
              {#if dupsBusy && !dups}
                <div class="center"><Loader label="Comparando archivos…" /></div>
              {:else if dups}
                {#if dups.groups.length}
                  <p class="note">{dups.groups.length} grupo(s) de archivos iguales: sobran {formatBytes(dups.wasted)}. Si borras uno, revisa que los scripts no lo pidan por ese nombre.</p>
                  {#each dups.groups.slice(0, 40) as g}
                    <div class="dup">
                      <small>{formatBytes(g.size)} × {g.paths.length}</small>
                      {#each g.paths as pth}<span>{pth}</span>{/each}
                    </div>
                  {/each}
                  {#if !isSaf}<button class="btn ghost full" onclick={() => onExplore?.()}><Icon name="folderOpen" size={16} /> Abrir archivos para quitarlos</button>{/if}
                {:else}
                  <p class="good"><Icon name="check" size={16} /> No hay archivos repetidos.</p>
                {/if}
              {/if}
            {:else if t.id === "replace"}
              <div class="form">
                <label>Buscar<input class="f" bind:value={rFind} placeholder="Ej. oldStage, characters/BF, ../" oninput={() => (rRes = null)} /></label>
                <label>Cambiar por<input class="f" bind:value={rRepl} placeholder="Déjalo vacío para borrarlo" /></label>
                <label class="chk"><input type="checkbox" bind:checked={rCase} onchange={() => (rRes = null)} /> Distinguir mayúsculas</label>
              </div>
              {#if rRes}
                <p class="note">{rRes.applied ? "Cambiado" : "Aparece"} {rRes.total} vez/veces en {rRes.files.length} archivo(s):</p>
                <div class="olist">
                  {#each rRes.files as f}
                    <div class="rrow"><b>{f.path}</b><small>{f.count}× · línea {f.line}: {f.sample}</small></div>
                  {/each}
                </div>
              {/if}
              <div class="two">
                <button class="btn ghost" onclick={() => runReplace(false)} disabled={rBusy || !rFind}><Icon name="search" size={16} /> Ver dónde</button>
                <button class="btn btn-main" onclick={() => runReplace(true)} disabled={rBusy || !rFind || !rRes?.total || rRes.applied}>{#if rBusy}<Loader size={5} color="#fff" />{:else}<Icon name="check" size={16} /> Reemplazar{/if}</button>
              </div>
              <p class="note">Primero toca «Ver dónde». Los archivos originales se guardan en Respaldos/Reemplazos.</p>
            {:else if t.id === "case"}
              {#if caseBusy && !caseRep}
                <div class="center"><Loader label="Leyendo scripts y JSON…" /></div>
              {:else if caseRep}
                <div class="stats">
                  <div><b>{caseRep.refs}</b><small>rutas revisadas</small></div>
                  <div><b class:y={caseFixable}>{caseFixable}</b><small>con arreglo</small></div>
                  <div><b class="g">{caseRep.fixed}</b><small>arreglados</small></div>
                </div>
                {#each caseRep.items as it}
                  <div class="issue {it.level}">
                    <Icon name={levelIco[it.level] || "info"} size={15} stroke={2.6} />
                    <span>
                      <b>{it.path}{it.line ? `:${it.line}` : ""}</b>
                      <small>{it.text}</small>
                    </span>
                  </div>
                {:else}
                  <p class="good"><Icon name="check" size={16} /> Todo coincide: los nombres están igual que como los piden.</p>
                {/each}
                {#if caseFixable}
                  <button class="btn btn-main full" onclick={() => runCase(true)} disabled={caseBusy}><Icon name="wand" size={17} /> Renombrar {caseFixable} archivo(s) como los piden</button>
                {/if}
                <p class="note">Si varios scripts lo piden distinto, no lo toco: ahí decides tú y corriges el script.</p>
              {/if}
            {:else if t.id === "pc"}
              {#if pcBusy && !pcRep}
                <div class="center"><Loader label="Revisando scripts, shaders y videos…" /></div>
              {:else if pcRep}
                {#each pcRep as it}
                  <div class="issue {it.level}">
                    <Icon name={levelIco[it.level] || "info"} size={15} stroke={2.6} />
                    <span><b>{it.path}{it.line ? `:${it.line}` : ""}</b><small>{it.text}</small></span>
                  </div>
                {:else}
                  <p class="good"><Icon name="check" size={16} /> No vi nada de PC que falle en el celular.</p>
                {/each}
                <button class="btn ghost full" onclick={() => runPc()} disabled={pcBusy}><Icon name="refresh" size={16} /> Revisar otra vez</button>
              {/if}
            {:else if t.id === "orphans"}
              {#if orphBusy && !orph}
                <div class="center"><Loader label="Buscando qué se usa…" /></div>
              {:else if orph}
                {#if orph.items.length}
                  <p class="note">Revisé {orph.checked} archivos. Estos parecen no usarse ({formatBytes(orph.total)}). Desmarca los que sí ocupes (por ejemplo, los que carga el juego solo).</p>
                  <div class="olist">
                    {#each orph.items as it}
                      <label class="orow">
                        <input type="checkbox" checked={orphPick.includes(it.path)} onchange={(e) => (orphPick = e.currentTarget.checked ? [...orphPick, it.path] : orphPick.filter((p) => p !== it.path))} />
                        <span>{it.path}</span>
                        <small>{formatBytes(it.size)}</small>
                      </label>
                    {/each}
                  </div>
                  {#if isSaf}
                    <p class="note">En el FNF oficial apártalos con el explorador de un gestor de archivos.</p>
                  {:else}
                    <button class="btn btn-main full" onclick={moveOrph} disabled={orphBusy || !orphPick.length}><Icon name="box" size={17} /> Apartar {orphPick.length} ({formatBytes(orphSize)})</button>
                  {/if}
                  <p class="note">No se borran: se mueven a FunkVault/Respaldos/Sin usar, por si acaso.</p>
                {:else}
                  <p class="good"><Icon name="check" size={16} /> Todo parece usarse.</p>
                {/if}
              {/if}
            {:else if t.id === "audio"}
              {#if oggOk === false}
                <p class="bad-n"><Icon name="alert" size={15} /> Esta compilación no trae el compresor de audio. Usa el de Spritesheet Generator.</p>
                <button class="btn ghost full" onclick={() => onSprites?.("audio")}><Icon name="wand" size={17} /> Abrir compresor de audio de la página</button>
              {:else}
                <div class="qs">
                  {#each QUALITIES as q}
                    <button class:on={quality === q.q} onclick={() => { haptic(); quality = q.q; }}><b>{q.label}</b><small>{q.hint}</small></button>
                  {/each}
                </div>
                {#if oggBusy}
                  <div class="prog"><i style="width:{oggProg.total ? (oggProg.done / oggProg.total) * 100 : 4}%"></i></div>
                  <p class="note center-t">{oggProg.done} de {oggProg.total || "…"} audios · puede tardar varios minutos</p>
                {/if}
                {#if oggRes}
                  <div class="stats">
                    <div><b>{oggRes.improved}</b><small>de {oggRes.files} audios</small></div>
                    <div><b>{formatBytes(oggRes.before)}</b><small>antes</small></div>
                    <div><b class="g">{formatBytes(oggRes.after)}</b><small>ahora</small></div>
                  </div>
                {/if}
                <button class="btn btn-main full" onclick={runOgg} disabled={oggBusy}>
                  {#if oggBusy}<Loader size={6} color="#fff" />{:else}<Icon name="compress" size={17} /> Comprimir audios{/if}
                </button>
                <p class="note">Solo se cambia si queda al menos 5 % más ligero. Los originales van a Respaldos/Audio original.</p>
              {/if}
            {:else if t.id === "credits"}
              {#if creditsBusy && !credits}
                <div class="center"><Loader /></div>
              {:else if credits}
                <p class="note">{credits.kind === "vslice" ? "Se guardan en _polymod_meta.json (contributors)." : "Se guardan en data/credits.txt (formato de Psych). El ícono es el nombre de la imagen en images/credits."}</p>
                {#each credits.rows as r, i}
                  <div class="crow" class:section={r.section} in:fly={{ y: 6, duration: motion(180) }}>
                    {#if r.section}
                      <input class="f" bind:value={r.name} placeholder="Título de sección" />
                    {:else if credits.kind === "vslice"}
                      <input class="f" bind:value={r.name} placeholder="Nombre" />
                      <input class="f" bind:value={r.role} placeholder="Qué hizo (Programación, Arte…)" />
                      <input class="f" bind:value={r.url} placeholder="Enlace (opcional)" />
                    {:else}
                      <div class="two">
                        <input class="f" bind:value={r.name} placeholder="Nombre" />
                        <input class="f" bind:value={r.icon} placeholder="Ícono" />
                      </div>
                      <input class="f" bind:value={r.desc} placeholder="Qué hizo" />
                      <div class="two">
                        <input class="f" bind:value={r.link} placeholder="Enlace" />
                        <label class="color"><input type="color" value={"#" + (r.color || "b388ff").replace("#", "").slice(0, 6)} oninput={(e) => (r.color = e.currentTarget.value.slice(1).toUpperCase())} /><span>{r.color || "Color"}</span></label>
                      </div>
                    {/if}
                    <div class="rbtn">
                      <button onclick={() => moveRow(i, -1)} aria-label="Subir"><Icon name="up" size={15} /></button>
                      <button onclick={() => moveRow(i, 1)} aria-label="Bajar"><Icon name="down" size={15} /></button>
                      <button class="x" onclick={() => delRow(i)} aria-label="Quitar"><Icon name="trash" size={15} /></button>
                    </div>
                  </div>
                {/each}
                <div class="two">
                  <button class="btn ghost" onclick={() => addRow(false)}><Icon name="plus" size={16} /> Persona</button>
                  {#if credits.kind === "psych"}<button class="btn ghost" onclick={() => addRow(true)}><Icon name="list" size={16} /> Sección</button>{/if}
                </div>
                <button class="btn btn-main full" onclick={saveCredits} disabled={creditsBusy}><Icon name="save" size={17} /> Guardar créditos</button>
              {/if}
            {:else if t.id === "publish"}
              <div class="form">
                <label>Nombre<input class="f" bind:value={pub.name} /></label>
                <div class="two">
                  <label>Versión<input class="f" bind:value={pub.version} placeholder="v2, Fix…" /></label>
                  <label>Recomendado para
                    <select class="f" bind:value={pub.gama}>
                      <option value="baja">Gama baja</option>
                      <option value="media">Gama media</option>
                      <option value="alta">Gama alta</option>
                    </select>
                  </label>
                </div>
                <label>Mod original / creadores<input class="f" bind:value={pub.original} placeholder="Vs Hex por YingYang48…" /></label>
                <label>Notas<textarea class="f" rows="2" bind:value={pub.notes} placeholder="Qué trae, qué arreglaste…"></textarea></label>
                <label>Enlace de descarga<input class="f" bind:value={pub.link} placeholder="Pégalo cuando lo subas" /></label>
              </div>
              <div class="seg">
                <button class:on={txtTab === "yt"} onclick={() => (txtTab = "yt")}>YouTube</button>
                <button class:on={txtTab === "tg"} onclick={() => (txtTab = "tg")}>Telegram</button>
              </div>
              <pre class="out">{txtTab === "yt" ? ytText : tgText}</pre>
              <div class="two">
                <button class="btn ghost" onclick={() => copy(txtTab === "yt" ? ytText : tgText)}><Icon name="clipboard" size={16} /> Copiar texto</button>
                <button class="btn btn-main" onclick={makeZip} disabled={pubBusy}>{#if pubBusy}<Loader size={6} color="#fff" />{:else}<Icon name="box" size={16} /> Crear .zip{/if}</button>
              </div>
              {#if zipPath}<p class="good" transition:slide={{ duration: motion(200) }}><Icon name="check" size={16} /> {zipPath.split("/").pop()} en FunkVault/Exportados/Publicar (con un .txt de los textos).</p>{/if}
            {/if}
          </div>
        {/if}
      </section>
    {/each}
  </div>
</Panel>

<style>
  .all {
    padding: 14px;
    margin-bottom: 14px;
    border-radius: 20px;
    background: linear-gradient(130deg, color-mix(in srgb, var(--accent) 18%, transparent), var(--card) 70%);
    border: 1px solid color-mix(in srgb, var(--accent) 35%, transparent);
  }

  .all-head {
    display: flex;
    align-items: center;
    gap: 12px;
  }

  .all-ico {
    width: 44px;
    height: 44px;
    flex: none;
    border-radius: 14px;
    display: grid;
    place-items: center;
    color: #0b0912;
    background: linear-gradient(135deg, var(--accent-3), var(--accent));
  }

  .all-tx {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
  }

  .all-tx small {
    color: var(--muted);
    font-size: 0.74rem;
    line-height: 1.3;
  }

  .all-head .btn {
    padding: 11px 16px;
  }

  .sum {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(140px, 1fr));
    gap: 7px;
    margin-top: 12px;
  }

  .sum-chip {
    min-width: 0;
    display: flex;
    align-items: center;
    gap: 6px;
    padding: 9px 9px;
    border-radius: 12px;
    background: rgba(0, 0, 0, 0.25);
    font-size: 0.74rem;
    font-weight: 700;
    color: var(--c);
  }

  .sum-chip span {
    flex: 1;
    min-width: 0;
    text-align: left;
    color: var(--text);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .sum-chip b {
    min-width: 22px;
    height: 22px;
    padding: 0 6px;
    border-radius: 11px;
    display: grid;
    place-items: center;
    font-size: 0.72rem;
    color: var(--muted);
    background: rgba(255, 255, 255, 0.06);
  }

  .sum-chip.ok b {
    color: #0b0912;
    background: var(--ok);
  }

  .sum-chip.warn b {
    color: #0b0912;
    background: var(--warn);
  }

  .group {
    margin: 10px 4px 0;
    font-size: 0.74rem;
    font-weight: 800;
    letter-spacing: 0.5px;
    text-transform: uppercase;
    color: var(--muted);
  }

  .dup {
    display: flex;
    flex-direction: column;
    gap: 2px;
    padding: 9px 10px;
    margin-bottom: 6px;
    border-radius: 12px;
    background: rgba(0, 0, 0, 0.22);
    font-size: 0.76rem;
    word-break: break-all;
  }

  .dup small {
    color: var(--c);
    font-weight: 800;
  }

  .rrow {
    display: flex;
    flex-direction: column;
    padding: 8px 10px;
    border-bottom: 1px solid var(--line);
    font-size: 0.76rem;
    word-break: break-all;
  }

  .rrow small {
    color: var(--muted);
  }

  .chk {
    display: flex !important;
    grid-template-columns: none !important;
    align-items: center;
    gap: 8px;
  }

  .chk input {
    accent-color: var(--c);
    width: 17px;
    height: 17px;
  }

  .tool {
    content-visibility: auto;
    contain-intrinsic-size: auto 84px;
  }

  .quick {
    display: flex;
    gap: 8px;
    margin-bottom: 12px;
  }

  .quick button {
    flex: 1;
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 7px;
    padding: 12px;
    border-radius: 15px;
    background: var(--card-strong);
    font-weight: 800;
    font-size: 0.84rem;
  }

  .tools {
    display: grid;
    gap: 10px;
  }

  .tool {
    border-radius: 20px;
    background: var(--card);
    border: 1px solid var(--line);
    overflow: hidden;
    animation: rise 0.45s var(--ease) backwards;
    animation-delay: var(--d);
    transition: border-color 0.25s, background 0.25s;
  }

  .tool.open {
    border-color: color-mix(in srgb, var(--c) 45%, transparent);
    background: linear-gradient(180deg, color-mix(in srgb, var(--c) 9%, transparent), var(--card) 120px);
  }

  .head {
    width: 100%;
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 14px;
    text-align: left;
  }

  .ico {
    width: 44px;
    height: 44px;
    flex: none;
    border-radius: 14px;
    display: grid;
    place-items: center;
    color: #0b0912;
    background: var(--c);
    box-shadow: 0 8px 22px color-mix(in srgb, var(--c) 35%, transparent);
  }

  .tx {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 2px;
  }

  .tx small {
    color: var(--muted);
    font-size: 0.76rem;
    line-height: 1.35;
  }

  .chev {
    color: var(--muted);
    transition: transform 0.3s var(--spring);
  }

  .chev.rot {
    transform: rotate(90deg);
  }

  .body {
    padding: 0 14px 14px;
  }

  .center {
    padding: 20px 0;
    display: grid;
    place-items: center;
  }

  .stats {
    display: grid;
    grid-template-columns: repeat(3, 1fr);
    gap: 8px;
    margin-bottom: 10px;
  }

  .stats div {
    display: flex;
    flex-direction: column;
    align-items: center;
    padding: 10px 4px;
    border-radius: 14px;
    background: rgba(0, 0, 0, 0.25);
  }

  .stats b {
    font-size: 1.05rem;
  }

  .stats small {
    color: var(--muted);
    font-size: 0.68rem;
    text-align: center;
  }

  .g {
    color: var(--ok);
  }

  .y {
    color: var(--warn);
  }

  .issue {
    display: flex;
    gap: 9px;
    align-items: flex-start;
    padding: 9px 10px;
    border-radius: 12px;
    margin-bottom: 6px;
    background: rgba(0, 0, 0, 0.22);
  }

  .issue span {
    min-width: 0;
    display: flex;
    flex-direction: column;
  }

  .issue b {
    font-size: 0.78rem;
    word-break: break-all;
  }

  .issue small {
    color: var(--muted);
    font-size: 0.74rem;
    line-height: 1.35;
  }

  .issue.bad {
    color: var(--danger);
  }

  .issue.warn {
    color: var(--warn);
  }

  .issue.info {
    color: var(--accent-3);
  }

  .issue.fixable {
    color: var(--accent);
  }

  .issue.fixed {
    color: var(--ok);
  }

  .good,
  .bad-n {
    display: flex;
    gap: 7px;
    align-items: center;
    margin: 8px 2px;
    font-size: 0.84rem;
    color: var(--ok);
  }

  .bad-n {
    color: var(--warn);
  }

  .note {
    margin: 8px 2px;
    color: var(--muted);
    font-size: 0.76rem;
    line-height: 1.4;
  }

  .center-t {
    text-align: center;
  }

  .btn {
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 7px;
    padding: 13px;
    border-radius: 15px;
    font-weight: 800;
    font-size: 0.86rem;
  }

  .btn.full {
    width: 100%;
    margin-top: 8px;
  }

  .btn.ghost {
    background: var(--card-strong);
  }

  .olist {
    max-height: 300px;
    overflow-y: auto;
    border-radius: 12px;
    background: rgba(0, 0, 0, 0.22);
  }

  .orow {
    display: flex;
    align-items: center;
    gap: 9px;
    padding: 9px 10px;
    border-bottom: 1px solid var(--line);
    font-size: 0.76rem;
  }

  .orow input {
    accent-color: var(--accent-2);
    width: 17px;
    height: 17px;
    flex: none;
  }

  .orow span {
    flex: 1;
    min-width: 0;
    word-break: break-all;
  }

  .orow small {
    color: var(--muted);
    white-space: nowrap;
  }

  .qs {
    display: grid;
    grid-template-columns: repeat(3, 1fr);
    gap: 7px;
    margin-bottom: 8px;
  }

  .qs button {
    display: flex;
    flex-direction: column;
    gap: 2px;
    padding: 11px 8px;
    border-radius: 14px;
    background: rgba(0, 0, 0, 0.22);
    border: 1.5px solid transparent;
  }

  .qs button small {
    color: var(--muted);
    font-size: 0.66rem;
    line-height: 1.25;
  }

  .qs button.on {
    border-color: var(--c);
    background: color-mix(in srgb, var(--c) 14%, transparent);
  }

  .prog {
    height: 7px;
    border-radius: 9px;
    background: rgba(0, 0, 0, 0.3);
    overflow: hidden;
    margin-top: 6px;
  }

  .prog i {
    display: block;
    height: 100%;
    background: var(--c);
    transition: width 0.4s var(--ease);
  }

  .crow {
    display: grid;
    gap: 6px;
    padding: 10px;
    margin-bottom: 8px;
    border-radius: 14px;
    background: rgba(0, 0, 0, 0.22);
  }

  .crow.section {
    border-left: 3px solid var(--c);
  }

  .f {
    width: 100%;
    min-width: 0;
    padding: 10px 11px;
    border-radius: 11px;
    border: 1px solid var(--line);
    background: var(--card);
    color: var(--text);
    outline: none;
    font: inherit;
    font-size: 0.86rem;
  }

  textarea.f {
    resize: vertical;
  }

  .two {
    display: flex;
    gap: 8px;
  }

  .two > * {
    flex: 1;
    min-width: 0;
  }

  .color {
    display: flex;
    align-items: center;
    gap: 6px;
    padding: 0 8px;
    border-radius: 11px;
    border: 1px solid var(--line);
    background: var(--card);
    font-size: 0.76rem;
    color: var(--muted);
  }

  .color input {
    width: 26px;
    height: 26px;
    border: none;
    padding: 0;
    background: none;
  }

  .rbtn {
    display: flex;
    justify-content: flex-end;
    gap: 6px;
  }

  .rbtn button {
    width: 32px;
    height: 30px;
    border-radius: 9px;
    display: grid;
    place-items: center;
    background: var(--card-strong);
  }

  .rbtn .x {
    color: var(--danger);
  }

  .form {
    display: grid;
    gap: 8px;
  }

  .form label {
    display: grid;
    gap: 4px;
    font-size: 0.74rem;
    font-weight: 700;
    color: var(--muted);
  }

  .seg {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 4px;
    margin: 12px 0 8px;
    padding: 3px;
    border-radius: 12px;
    background: rgba(0, 0, 0, 0.25);
  }

  .seg button {
    padding: 8px;
    border-radius: 10px;
    font-weight: 800;
    font-size: 0.8rem;
    color: var(--muted);
  }

  .seg button.on {
    color: #0b0912;
    background: var(--c);
  }

  .out {
    margin: 0 0 8px;
    padding: 12px;
    border-radius: 12px;
    background: rgba(0, 0, 0, 0.3);
    font-size: 0.76rem;
    white-space: pre-wrap;
    word-break: break-word;
    max-height: 260px;
    overflow: auto;
    user-select: text;
    -webkit-user-select: text;
  }
</style>
