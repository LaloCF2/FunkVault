// Asistente sin internet: describe en español lo que quieres y arma un script .lua de Psych.
// No es una IA: entiende frases comunes de los mods (fondos, destellos, zoom, textos, flechas,
// sonidos, vida, cámara…) y cuándo pasan (al empezar, en cada beat, en el paso 128…).

const COLORS = {
  blanco: "FFFFFF", negro: "000000", rojo: "FF0000", azul: "0066FF", verde: "00FF66", amarillo: "FFE500",
  morado: "8A2BE2", purpura: "8A2BE2", rosa: "FF66CC", naranja: "FF8800", gris: "808080", cyan: "00FFFF", celeste: "66CCFF",
};

const norm = (s) => s.toLowerCase().normalize("NFD").replace(/[̀-ͯ]/g, "");

function colorIn(t, fallback = "FFFFFF") {
  const hex = t.match(/#?\b([0-9a-f]{6})\b/i);
  if (hex) return hex[1].toUpperCase();
  for (const [w, c] of Object.entries(COLORS)) if (new RegExp(`\\b${w}`).test(t)) return c;
  return fallback;
}

function numIn(t, re, fallback) {
  const m = t.match(re);
  return m ? Number(m[1]) : fallback;
}

/** Cuándo pasa algo en esta frase. */
function whenIn(t) {
  let m;
  if ((m = t.match(/(?:paso|step)\s*(\d+)/))) return { cb: "onStepHit", cond: `curStep == ${m[1]}`, label: `en el paso ${m[1]}` };
  if ((m = t.match(/(?:en el|al)\s*beat\s*(\d+)/))) return { cb: "onBeatHit", cond: `curBeat == ${m[1]}`, label: `en el beat ${m[1]}` };
  if ((m = t.match(/cada\s*(\d+)\s*(?:beats?|golpes?|tiempos?)/))) return { cb: "onBeatHit", cond: `curBeat % ${m[1]} == 0`, label: `cada ${m[1]} beats` };
  if ((m = t.match(/cada\s*(\d+)\s*(?:pasos?|steps?)/))) return { cb: "onStepHit", cond: `curStep % ${m[1]} == 0`, label: `cada ${m[1]} pasos` };
  if (/cada\s*(beat|golpe|tiempo)|al ritmo|con el ritmo|en cada beat/.test(t)) return { cb: "onBeatHit", cond: "", label: "en cada beat" };
  if (/cada\s*compas|cada\s*seccion/.test(t)) return { cb: "onSectionHit", cond: "", label: "en cada sección" };
  if (/(cuando|al)\s*(falle|fallar|pierda una nota)|si falla/.test(t)) return { cb: "noteMiss", cond: "", label: "al fallar una nota" };
  if (/(cuando|al)\s*(atine|acierte|acertar|le pegue|presione bien|toque una nota)/.test(t)) return { cb: "goodNoteHit", cond: "", label: "al atinarle a una nota" };
  if (/rival\s*cante|cante el rival|(cuando|al)\s*cante\s*(el\s*)?(rival|dad|enemigo)/.test(t)) return { cb: "opponentNoteHit", cond: "", label: "cuando canta el rival" };
  if (/al (terminar|final)|cuando (termine|acabe)/.test(t)) return { cb: "onEndSong", cond: "", label: "al terminar" };
  if (/al (empezar|iniciar|inicio|comenzar)|cuando (empiece|inicie|comience)|al principio/.test(t)) return { cb: "onSongStart", cond: "", label: "al empezar la canción" };
  if (/(siempre|todo el tiempo|cada frame|sin parar)/.test(t)) return { cb: "onUpdate", cond: "", label: "todo el tiempo" };
  return null;
}

/** Busca el nombre de una imagen en la frase (comillas, .png o una de las imágenes del mod). */
function imageIn(raw, t, images) {
  const q = raw.match(/["'«“]([^"'»”]+)["'»”]/);
  if (q) return { name: q[1].replace(/\.png$/i, ""), found: images.some((i) => norm(i) === norm(q[1].replace(/\.png$/i, ""))) };
  const png = raw.match(/([\w\-/]+)\.png/i);
  if (png) return { name: png[1], found: images.some((i) => norm(i) === norm(png[1])) };
  // Una imagen del mod cuyo nombre aparece en la frase
  const hit = [...images].sort((a, b) => b.length - a.length).find((i) => {
    const base = norm(i.split("/").pop());
    return base.length > 2 && t.includes(base);
  });
  if (hit) return { name: hit, found: true };
  return null;
}

function tagFor(name, used) {
  let base = norm(name.split("/").pop()).replace(/[^a-z0-9]/g, "") || "spr";
  if (/^\d/.test(base)) base = "s" + base;
  let t = base;
  let n = 2;
  while (used.has(t)) t = base + n++;
  used.add(t);
  return t;
}

/**
 * Arma el script. images: nombres de imágenes del mod (relativos a images/, sin .png).
 * Devuelve { code, understood: [texto], unknown: [frase], notes: [texto] }
 */
export function buildScript(request, images = []) {
  const blocks = { onCreate: [], onCreatePost: [], onSongStart: [], onUpdate: [], onBeatHit: [], onStepHit: [], onSectionHit: [], noteMiss: [], goodNoteHit: [], opponentNoteHit: [], onEndSong: [], onTimerCompleted: [] };
  const header = [];
  const understood = [];
  const unknown = [];
  const notes = [];
  const used = new Set();
  let lastTag = null;
  let overlay = false;

  // Una idea por frase: se parte en comas, puntos, "y luego", "también"…
  const parts = request
    .split(/[.;\n]|,\s*(?=(?:y\s+)?(?:que|pon|agrega|haz|luego|despues|tambien|cuando|al|en)\b)|\by luego\b|\bdespues\b|\btambien\b|\by que\b/i)
    .map((s) => s.trim())
    .filter((s) => s.length > 2);

  const add = (cb, cond, lines) => {
    const body = cond ? [`if ${cond} then`, ...lines.map((l) => "\t" + l), "end"] : lines;
    blocks[cb].push(...body);
  };

  for (const raw of parts) {
    const t = norm(raw);
    const when = whenIn(t);
    let did = false;

    // --- Sprites / fondos / imágenes ---
    const imgWords = /\b(fondo|imagen|sprite|png|personaje extra|decoracion|capa)\b/.test(t);
    const textOrSound = /(texto|que diga|\bdiga\b|letrero|mensaje|titulo|sonido|suene|reproduc)/.test(t);
    let img = imageIn(raw, t, images);
    // Lo que va entre comillas en un texto o un sonido no es una imagen.
    if (img && !img.found && textOrSound && !imgWords) img = null;
    if (img || imgWords) {
      const name = img?.name || "mi-imagen";
      const tag = tagFor(name, used);
      lastTag = tag;
      const animated = /animad|xml|que se mueva solo|baile|bailando/.test(t);
      const front = /(enfrente|delante|encima|adelante|sobre los personajes)/.test(t);
      const hud = /\b(hud|interfaz|en la pantalla|sobre todo)\b/.test(t);
      const full = /(toda la pantalla|pantalla completa|que cubra|cubra todo)/.test(t);
      const x = numIn(t, /\bx\s*=?\s*(-?\d+)/, full ? 0 : -400);
      const y = numIn(t, /\by\s*=?\s*(-?\d+)/, full ? 0 : -200);
      const lines = [];
      lines.push(`-- ${raw}`);
      if (animated) {
        const prefix = (t.match(/prefijo\s*["'«]?([\w ]+)/) || [])[1] || "idle";
        lines.push(`makeAnimatedLuaSprite('${tag}', '${name}', ${x}, ${y})`);
        lines.push(`addAnimationByPrefix('${tag}', 'idle', '${prefix}', 24, true) -- cambia '${prefix}' por el nombre de la animación en su XML`);
        lines.push(`playAnim('${tag}', 'idle', true)`);
      } else lines.push(`makeLuaSprite('${tag}', '${name}', ${x}, ${y})`);
      if (/(lento|lejos|parallax|al fondo del todo)/.test(t)) lines.push(`setScrollFactor('${tag}', 0.5, 0.5) -- se mueve menos con la cámara (se ve lejos)`);
      else if (/(fijo|no se mueva|quieto|estatico)/.test(t) || hud) lines.push(`setScrollFactor('${tag}', 0, 0) -- no se mueve con la cámara`);
      if (/(grande|doble)/.test(t)) lines.push(`scaleObject('${tag}', 2, 2)`);
      else if (/(chico|pequen|mitad)/.test(t)) lines.push(`scaleObject('${tag}', 0.5, 0.5)`);
      const sc = t.match(/escala\s*(\d+(?:\.\d+)?)/);
      if (sc) lines.push(`scaleObject('${tag}', ${sc[1]}, ${sc[1]})`);
      if (full) {
        lines.push(`setGraphicSize('${tag}', screenWidth, screenHeight)`);
        lines.push(`updateHitbox('${tag}')`);
        lines.push(`screenCenter('${tag}', 'xy')`);
      } else if (/(centr)/.test(t)) lines.push(`screenCenter('${tag}', 'xy')`);
      if (/(transparente|medio visible|semi)/.test(t)) lines.push(`setProperty('${tag}.alpha', 0.5)`);
      if (/(aparezca poco a poco|aparezca lento|desvanec|fade in)/.test(t)) lines.push(`setProperty('${tag}.alpha', 0)`);
      if (hud) lines.push(`setObjectCamera('${tag}', 'hud')`);
      lines.push(`addLuaSprite('${tag}', ${front})${front ? " -- delante de los personajes" : ""}`);
      blocks.onCreate.push(...lines, "");
      if (/(aparezca poco a poco|aparezca lento|fade in)/.test(t)) add(when?.cb === "onCreate" || !when ? "onSongStart" : when.cb, when?.cond, [`doTweenAlpha('${tag}In', '${tag}', 1, 1.5, 'quadOut')`]);
      if (/(flote|flotando|flotar|suba y baje)/.test(t)) {
        header.push(`local ${tag}Y = ${y}`);
        add("onUpdate", "", [`setProperty('${tag}.y', ${tag}Y + math.sin(getSongPosition() / 400) * 20) -- flota`]);
      }
      if (/(gire|rote|girando|dando vueltas)/.test(t)) add("onUpdate", "", [`setProperty('${tag}.angle', getProperty('${tag}.angle') + 90 * elapsed) -- gira`]);
      understood.push(`${animated ? "Sprite animado" : "Imagen"} «${name}»${front ? " delante" : " detrás"} de los personajes${img?.found ? "" : img ? " (no la encontré en images/, revisa el nombre)" : " (dime el nombre de la imagen entre comillas)"}`);
      did = true;
    }

    // --- Destello ---
    if (/(parpade|destell|flash|brill|relampag)/.test(t)) {
      const c = colorIn(t);
      add(when?.cb || "onBeatHit", when ? when.cond : "", [`cameraFlash('game', '${c}', 0.4, true) -- destello`]);
      understood.push(`Destello ${c} ${when?.label || "en cada beat"}`);
      did = true;
    }

    // --- Zoom ---
    if (/zoom|acerque la camara|acercamiento/.test(t)) {
      const amount = /(fuerte|mucho|grande)/.test(t) ? "0.04" : "0.015";
      add(when?.cb || "onBeatHit", when ? when.cond : "curBeat % 4 == 0", [`triggerEvent('Add Camera Zoom', '${amount}', '0.03') -- zoom`]);
      understood.push(`Zoom ${when?.label || "cada 4 beats"}`);
      did = true;
    }

    // --- Sacudida ---
    if (/(tiembl|sacud|vibr|temblor|shake|terremoto)/.test(t)) {
      const f = /(fuerte|mucho)/.test(t) ? 0.03 : 0.01;
      add(when?.cb || "onBeatHit", when ? when.cond : "", [`cameraShake('game', ${f}, 0.2) -- sacudida`, `cameraShake('hud', ${f / 2}, 0.2)`]);
      understood.push(`Sacudida ${when?.label || "en cada beat"}`);
      did = true;
    }

    // --- Oscurecer / pantalla de color ---
    if (/(oscurez|se ponga negr|se oscurez|fade|pantalla negra|apague la luz)/.test(t) && !/fade in/.test(t)) {
      if (!overlay) {
        overlay = true;
        blocks.onCreatePost.push("-- Capa de color encima de todo (para oscurecer)", "makeLuaSprite('capaColor', '', 0, 0)", `makeGraphic('capaColor', screenWidth, screenHeight, '${colorIn(t, "000000")}')`, "setObjectCamera('capaColor', 'hud')", "setProperty('capaColor.alpha', 0)", "addLuaSprite('capaColor', true)", "");
      }
      const back = /(regrese|vuelva|aclare)/.test(t);
      add(when?.cb || "onSongStart", when ? when.cond : "", [`doTweenAlpha('oscurecer', 'capaColor', ${back ? 0 : 0.85}, 1.5, 'quadInOut')`]);
      understood.push(`${back ? "Aclarar" : "Oscurecer"} la pantalla ${when?.label || "al empezar"}`);
      did = true;
    }

    // --- Texto ---
    if (/(texto|letrero|mensaje|creditos|titulo|que diga|escriba)/.test(t) && !/barra/.test(t)) {
      const q = raw.match(/["'«“]([^"'»”]+)["'»”]/) || raw.match(/(?:que diga|diga|texto)\s*:?\s*(.+)$/i);
      const said = q ? q[1].trim() : /cancion|titulo/.test(t) ? null : "Tu texto aquí";
      const tag = tagFor("texto", used);
      blocks.onCreatePost.push(`-- ${raw}`, `makeLuaText('${tag}', ${said ? `'${said.replace(/'/g, "\\'")}'` : "songName"}, 0, 0, ${/abajo/.test(t) ? "screenHeight - 100" : "100"})`, `setTextSize('${tag}', ${/grande/.test(t) ? 48 : 32})`, `setTextBorder('${tag}', 3, '000000')`);
      if (/color|rojo|azul|verde|amarillo|morado|rosa|naranja/.test(t)) blocks.onCreatePost.push(`setTextColor('${tag}', '${colorIn(t)}')`);
      blocks.onCreatePost.push(`setObjectCamera('${tag}', 'hud')`, `screenCenter('${tag}', 'x')`, `setProperty('${tag}.alpha', 0)`, `addLuaText('${tag}')`, "");
      add(when?.cb || "onSongStart", when ? when.cond : "", [`doTweenAlpha('${tag}In', '${tag}', 1, 0.5, 'quadOut')`, `runTimer('${tag}Fuera', 3)`]);
      blocks.onTimerCompleted.push(`if tag == '${tag}Fuera' then`, `\tdoTweenAlpha('${tag}Out', '${tag}', 0, 1, 'quadIn')`, "end");
      understood.push(`Texto «${said || "nombre de la canción"}» ${when?.label || "al empezar"} (se quita a los 3 s)`);
      did = true;
    }

    // --- Flechas ---
    if (/(flecha|nota|strum)/.test(t) && /(invisib|desaparez|transparen|escond|oculta|se vean menos|alpha)/.test(t)) {
      const rival = /rival|enemigo|dad/.test(t);
      const player = /jugador|mias|bf|boyfriend/.test(t);
      const from = player ? 4 : 0;
      const to = rival ? 3 : 7;
      const a = /(medio|un poco|menos)/.test(t) ? 0.4 : 0;
      add(when?.cb || "onSongStart", when ? when.cond : "", [`for i = ${from}, ${to} do`, `\tnoteTweenAlpha('flecha' .. i, i, ${a}, 1, 'quadOut')`, "end"]);
      understood.push(`Flechas ${rival ? "del rival" : player ? "del jugador" : "de todos"} a ${a ? "medio transparente" : "invisible"} ${when?.label || "al empezar"}`);
      did = true;
    } else if (/(flecha|nota)/.test(t) && /(muevan|mueva|bailen|onda|ola)/.test(t)) {
      add("onUpdate", "", ["for i = 0, 7 do", "\tsetPropertyFromGroup('strumLineNotes', i, 'y', defaultStrumY + math.sin(getSongPosition() / 300 + i) * 15)", "end"]);
      header.push("local defaultStrumY = 50");
      blocks.onCreatePost.push("defaultStrumY = getPropertyFromGroup('strumLineNotes', 0, 'y')", "");
      understood.push("Flechas haciendo ola todo el tiempo");
      did = true;
    }

    // --- Barra de vida ---
    if (/barra de vida|healthbar|barra/.test(t) && /(color|rojo|azul|verde|morado|rosa|amarillo|naranja|negro|blanco)/.test(t)) {
      const cs = [...t.matchAll(/\b(blanco|negro|rojo|azul|verde|amarillo|morado|purpura|rosa|naranja|gris|cyan|celeste)/g)].map((m) => COLORS[m[1]]);
      blocks.onCreatePost.push(`setHealthBarColors('${cs[0] || "FF0000"}', '${cs[1] || cs[0] || "00FF66"}') -- rival, jugador`, "");
      understood.push("Colores de la barra de vida");
      did = true;
    }

    // --- Vida ---
    const lifeTalk = /\bvida\b/.test(t) && !/barra/.test(t);
    if (lifeTalk && /(quit|baj|rest|dren|pierd)/.test(t)) {
      const amt = /(mucho|bastante)/.test(t) ? 0.1 : 0.02;
      const cb = when?.cb || "opponentNoteHit";
      add(cb, when ? when.cond : "", [`if getHealth() > ${amt + 0.05} then addHealth(-${amt}) end -- quita vida sin matar`]);
      understood.push(`Quitar vida ${when?.label || "cuando canta el rival"}`);
      did = true;
    } else if (lifeTalk && /(sub|dar vida|de vida|regener|cur|sum|gan)/.test(t)) {
      add(when?.cb || "goodNoteHit", when ? when.cond : "", ["addHealth(0.02)"]);
      understood.push(`Dar vida ${when?.label || "al atinarle a una nota"}`);
      did = true;
    }

    // --- Sonido ---
    if (/(sonido|suene|reproduc|efecto de sonido)/.test(t)) {
      const q = raw.match(/["'«“]([^"'»”]+)["'»”]/);
      const s = q ? q[1].replace(/\.ogg$/i, "") : "confirmMenu";
      add(when?.cb || "onSongStart", when ? when.cond : "", [`playSound('${s}', 0.8) -- sounds/${s}.ogg`]);
      understood.push(`Sonido «${s}» ${when?.label || "al empezar"}`);
      if (!q) notes.push("Pon el nombre del sonido entre comillas para usar el tuyo (de sounds/).");
      did = true;
    }

    // --- Cámara ---
    if (/camara/.test(t) && /(mire|siga|apunte|enfoque)/.test(t)) {
      const who = /(rival|dad|enemigo)/.test(t) ? "dad" : "boyfriend";
      add(when?.cb || "onSongStart", when ? when.cond : "", [`cameraSetTarget('${who}')`]);
      understood.push(`Cámara hacia ${who === "dad" ? "el rival" : "el jugador"} ${when?.label || "al empezar"}`);
      did = true;
    }
    if (/camara/.test(t) && /(gire|incline|rote|ladee)/.test(t)) {
      add(when?.cb || "onBeatHit", when ? when.cond : "", ["setProperty('camGame.angle', curBeat % 2 == 0 and 2 or -2) -- se ladea"]);
      understood.push(`Cámara se ladea ${when?.label || "en cada beat"}`);
      did = true;
    }

    // --- Animación de personaje ---
    if (/(baile|hey|animacion|anim)/.test(t) && /(bf|boyfriend|jugador|novio|gf|novia|dad|rival)/.test(t) && !did) {
      const who = /(gf|novia)/.test(t) ? "gf" : /(dad|rival)/.test(t) ? "dad" : "boyfriend";
      const anim = /hey/.test(t) ? "hey" : "idle";
      add(when?.cb || "onBeatHit", when ? when.cond : "", [`playAnim('${who}', '${anim}', true)`, `setProperty('${who}.specialAnim', true)`]);
      understood.push(`${who} hace «${anim}» ${when?.label || "en cada beat"}`);
      did = true;
    }

    // Gira el último sprite si se pidió aparte
    if (!did && lastTag && /(gire|rote|gira)/.test(t)) {
      add("onUpdate", "", [`setProperty('${lastTag}.angle', getProperty('${lastTag}.angle') + 90 * elapsed)`]);
      understood.push(`«${lastTag}» gira`);
      did = true;
    }

    if (!did) unknown.push(raw);
  }

  // Armar el archivo
  const SIG = {
    onCreate: "onCreate()",
    onCreatePost: "onCreatePost()",
    onSongStart: "onSongStart()",
    onUpdate: "onUpdate(elapsed)",
    onBeatHit: "onBeatHit()",
    onStepHit: "onStepHit()",
    onSectionHit: "onSectionHit()",
    noteMiss: "noteMiss(id, direction, noteType, isSustainNote)",
    goodNoteHit: "goodNoteHit(id, direction, noteType, isSustainNote)",
    opponentNoteHit: "opponentNoteHit(id, direction, noteType, isSustainNote)",
    onEndSong: "onEndSong()",
    onTimerCompleted: "onTimerCompleted(tag, loops, loopsLeft)",
  };
  const out = ["-- Hecho con el asistente de FunkVault", `-- Pedido: ${request.replace(/\n/g, " ").slice(0, 200)}`, ""];
  if (header.length) out.push(...[...new Set(header)], "");
  for (const [cb, lines] of Object.entries(blocks)) {
    if (!lines.length) continue;
    while (lines.length && lines[lines.length - 1] === "") lines.pop();
    out.push(`function ${SIG[cb]}`, ...lines.map((l) => (l ? "\t" + l : "")));
    if (cb === "onEndSong") out.push("\treturn Function_Continue");
    out.push("end", "");
  }
  if (!understood.length) notes.push("No entendí qué hacer. Prueba con frases como las de los ejemplos.");
  return { code: out.join("\n"), understood, unknown, notes };
}

export const EXAMPLES = [
  "Pon un fondo 'stageback' detrás que se mueva lento",
  "Que la pantalla parpadee rojo en cada beat",
  "Zoom cada 4 beats",
  "Que diga \"¡Ya viene!\" en el paso 128",
  "Las flechas del rival invisibles al empezar",
  "Que tiemble fuerte en el beat 64",
  "Que se oscurezca la pantalla al terminar",
  "Barra de vida morado y verde",
  "Quitar vida cuando cante el rival",
];
