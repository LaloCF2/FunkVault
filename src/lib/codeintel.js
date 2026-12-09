// Ayuda para el editor: autocompletar, revisar compatibilidad y arreglos rápidos.
// Las funciones son las más usadas de Psych Engine (Lua y HScript), V-Slice (.hxc)
// y los campos de los JSON de FNF. Cada una lleva su forma completa y una explicación corta.

/** [nombre, firma (con lo que se inserta), descripción, desde qué Psych existe] */
const LUA_FN = [
  // Sprites
  ["makeLuaSprite", "makeLuaSprite('tag', 'imagen', 0, 0)", "Crea un sprite con una imagen de images/", "0.4"],
  ["makeAnimatedLuaSprite", "makeAnimatedLuaSprite('tag', 'imagen', 0, 0)", "Sprite animado (PNG + XML)", "0.4"],
  ["addAnimationByPrefix", "addAnimationByPrefix('tag', 'idle', 'prefijo en el XML', 24, true)", "Agrega una animación por su nombre del XML", "0.4"],
  ["addAnimationByIndices", "addAnimationByIndices('tag', 'anim', 'prefijo', '0,1,2,3', 24)", "Animación con frames escogidos", "0.4"],
  ["playAnim", "playAnim('tag', 'idle', true)", "Reproduce una animación", "0.6"],
  ["makeGraphic", "makeGraphic('tag', 1280, 720, '000000')", "Rellena el sprite con un color", "0.4"],
  ["addLuaSprite", "addLuaSprite('tag', false)", "Lo pone en pantalla (true = delante de los personajes)", "0.4"],
  ["removeLuaSprite", "removeLuaSprite('tag', true)", "Lo quita (true = lo borra de memoria)", "0.4"],
  ["luaSpriteExists", "luaSpriteExists('tag')", "¿Existe ese sprite?", "0.5"],
  ["scaleObject", "scaleObject('tag', 1, 1)", "Cambia la escala", "0.5"],
  ["setGraphicSize", "setGraphicSize('tag', 1280, 720)", "Tamaño exacto en píxeles", "0.4"],
  ["updateHitbox", "updateHitbox('tag')", "Recalcula su caja después de escalar", "0.4"],
  ["setScrollFactor", "setScrollFactor('tag', 0.9, 0.9)", "Qué tanto se mueve con la cámara (0 = fijo)", "0.4"],
  ["screenCenter", "screenCenter('tag', 'xy')", "Lo centra en pantalla", "0.4"],
  ["setObjectCamera", "setObjectCamera('tag', 'hud')", "En qué cámara se dibuja: game, hud u other", "0.4"],
  ["setObjectOrder", "setObjectOrder('tag', 0)", "Capa en la que se dibuja", "0.4"],
  ["getObjectOrder", "getObjectOrder('tag')", "Capa actual", "0.4"],
  ["setBlendMode", "setBlendMode('tag', 'add')", "Modo de mezcla (add, multiply, screen…)", "0.5"],
  ["setProperty", "setProperty('tag.alpha', 1)", "Cambia una propiedad (x, y, alpha, angle, visible…)", "0.4"],
  ["getProperty", "getProperty('tag.x')", "Lee una propiedad", "0.4"],
  ["setPropertyFromClass", "setPropertyFromClass('backend.ClientPrefs', 'data.downScroll', false)", "Propiedad de una clase del juego", "0.4"],
  ["getPropertyFromClass", "getPropertyFromClass('backend.ClientPrefs', 'data.downScroll')", "Lee una propiedad de una clase", "0.4"],
  ["setPropertyFromGroup", "setPropertyFromGroup('strumLineNotes', 0, 'alpha', 1)", "Propiedad de un objeto dentro de un grupo", "0.4"],
  ["getPropertyFromGroup", "getPropertyFromGroup('unspawnNotes', 0, 'noteType')", "Lee algo de un objeto de un grupo", "0.4"],
  ["callMethod", "callMethod('tag.kill', {})", "Llama a una función de un objeto", "0.7"],
  ["callMethodFromClass", "callMethodFromClass('flixel.FlxG', 'resetState', {})", "Llama a una función de una clase", "0.7"],
  ["createInstance", "createInstance('tag', 'flixel.FlxSprite', {0, 0})", "Crea cualquier objeto de Haxe", "0.7"],
  ["addInstance", "addInstance('tag', true)", "Pone en pantalla un objeto creado con createInstance", "0.7"],
  ["setSpriteShader", "setSpriteShader('tag', 'shader')", "Le pone un shader al sprite", "0.7"],
  ["initLuaShader", "initLuaShader('shader')", "Carga un shader de shaders/", "0.7"],
  ["setShaderFloat", "setShaderFloat('tag', 'iTime', 0)", "Valor de un shader", "0.7"],
  // Texto
  ["makeLuaText", "makeLuaText('tag', 'Texto', 0, 0, 0)", "Crea un texto (ancho 0 = automático)", "0.5"],
  ["addLuaText", "addLuaText('tag')", "Pone el texto en pantalla", "0.5"],
  ["setTextString", "setTextString('tag', 'Texto nuevo')", "Cambia lo que dice", "0.5"],
  ["setTextSize", "setTextSize('tag', 24)", "Tamaño de letra", "0.5"],
  ["setTextColor", "setTextColor('tag', 'FFFFFF')", "Color del texto", "0.5"],
  ["setTextFont", "setTextFont('tag', 'vcr.ttf')", "Fuente de fonts/", "0.5"],
  ["setTextBorder", "setTextBorder('tag', 2, '000000')", "Borde del texto", "0.5"],
  ["setTextAlignment", "setTextAlignment('tag', 'center')", "left, center o right", "0.5"],
  ["removeLuaText", "removeLuaText('tag', true)", "Quita el texto", "0.5"],
  // Movimiento
  ["doTweenX", "doTweenX('tweenTag', 'tag', 100, 1, 'linear')", "Mueve en X con animación", "0.4"],
  ["doTweenY", "doTweenY('tweenTag', 'tag', 100, 1, 'linear')", "Mueve en Y con animación", "0.4"],
  ["doTweenAlpha", "doTweenAlpha('tweenTag', 'tag', 0, 1, 'linear')", "Aparece o desaparece poco a poco", "0.4"],
  ["doTweenAngle", "doTweenAngle('tweenTag', 'tag', 360, 1, 'linear')", "Gira con animación", "0.4"],
  ["doTweenZoom", "doTweenZoom('tweenTag', 'camGame', 1.2, 1, 'quadOut')", "Zoom de cámara con animación", "0.4"],
  ["doTweenColor", "doTweenColor('tweenTag', 'tag', 'FF0000', 1, 'linear')", "Cambia de color poco a poco", "0.4"],
  ["cancelTween", "cancelTween('tweenTag')", "Detiene un tween", "0.4"],
  ["noteTweenX", "noteTweenX('nt0', 0, 100, 1, 'linear')", "Mueve una flecha (0-3 rival, 4-7 jugador)", "0.4"],
  ["noteTweenY", "noteTweenY('nt0', 0, 100, 1, 'linear')", "Mueve una flecha en Y", "0.4"],
  ["noteTweenAlpha", "noteTweenAlpha('nt0', 0, 0, 1, 'linear')", "Transparencia de una flecha", "0.4"],
  ["noteTweenAngle", "noteTweenAngle('nt0', 0, 360, 1, 'linear')", "Gira una flecha", "0.4"],
  ["startTween", "startTween('tw', 'tag', {x = 100, alpha = 0}, 1, {ease = 'linear'})", "Tween de varias cosas a la vez", "0.7"],
  ["runTimer", "runTimer('timer', 1, 1)", "Espera y llama a onTimerCompleted", "0.4"],
  ["cancelTimer", "cancelTimer('timer')", "Cancela un temporizador", "0.4"],
  // Cámara y efectos
  ["cameraFlash", "cameraFlash('game', 'FFFFFF', 0.5, true)", "Destello de color", "0.4"],
  ["cameraShake", "cameraShake('game', 0.01, 0.2)", "Sacude la cámara", "0.4"],
  ["cameraFade", "cameraFade('game', '000000', 0.5, true)", "Funde la cámara a un color", "0.4"],
  ["cameraSetTarget", "cameraSetTarget('dad')", "La cámara mira a dad o boyfriend", "0.4"],
  ["setCameraScroll", "setCameraScroll(0, 0)", "Mueve la cámara a una posición", "0.7"],
  ["triggerEvent", "triggerEvent('Add Camera Zoom', '0.015', '0.03')", "Lanza un evento del chart", "0.4"],
  // Personajes y juego
  ["characterDance", "characterDance('dad')", "El personaje hace su idle", "0.4"],
  ["setHealth", "setHealth(1)", "Vida (0 a 2)", "0.4"],
  ["getHealth", "getHealth()", "Vida actual", "0.4"],
  ["addHealth", "addHealth(0.1)", "Suma o resta vida", "0.4"],
  ["setHealthBarColors", "setHealthBarColors('FF0000', '00FF00')", "Colores de la barra de vida", "0.5"],
  ["setTimeBarColors", "setTimeBarColors('FFFFFF', '000000')", "Colores de la barra de tiempo", "0.5"],
  ["setScore", "setScore(0)", "Puntaje", "0.4"],
  ["addScore", "addScore(100)", "Suma puntaje", "0.4"],
  ["setMisses", "setMisses(0)", "Fallos", "0.4"],
  ["setRatingPercent", "setRatingPercent(1)", "Porcentaje de precisión", "0.6"],
  ["endSong", "endSong()", "Termina la canción", "0.4"],
  ["restartSong", "restartSong(false)", "Reinicia la canción", "0.5"],
  ["exitSong", "exitSong(false)", "Sale de la canción", "0.5"],
  ["startCountdown", "startCountdown()", "Empieza la cuenta regresiva", "0.4"],
  ["startDialogue", "startDialogue('dialogue', 'breakfast')", "Diálogo de data/<canción>/dialogue.json", "0.4"],
  ["startVideo", "startVideo('video')", "Video de videos/", "0.4"],
  ["playSound", "playSound('sonido', 1)", "Sonido de sounds/", "0.4"],
  ["playMusic", "playMusic('musica', 1, true)", "Música de music/", "0.4"],
  ["soundFadeIn", "soundFadeIn('', 1, 0, 1)", "Sube el volumen poco a poco", "0.4"],
  ["soundFadeOut", "soundFadeOut('', 1, 0)", "Baja el volumen poco a poco", "0.4"],
  ["precacheImage", "precacheImage('imagen')", "Carga la imagen antes (evita tirones)", "0.4"],
  ["precacheSound", "precacheSound('sonido')", "Carga el sonido antes", "0.4"],
  ["addCharacterToList", "addCharacterToList('nombre', 'dad')", "Precarga un personaje para cambiarlo después", "0.4"],
  ["getMidpointX", "getMidpointX('boyfriend')", "Centro del objeto en X", "0.4"],
  ["getMidpointY", "getMidpointY('boyfriend')", "Centro del objeto en Y", "0.4"],
  ["keyJustPressed", "keyJustPressed('space')", "¿Se acaba de presionar? (left, down, up, right, accept, back, pause, reset, space)", "0.4"],
  ["keyPressed", "keyPressed('left')", "¿Está presionada?", "0.4"],
  ["mouseClicked", "mouseClicked('left')", "¿Se tocó la pantalla / dio clic?", "0.5"],
  ["getRandomInt", "getRandomInt(1, 10)", "Número al azar", "0.4"],
  ["getRandomFloat", "getRandomFloat(0, 1)", "Decimal al azar", "0.4"],
  ["getRandomBool", "getRandomBool(50)", "true o false al azar (porcentaje)", "0.4"],
  ["debugPrint", "debugPrint('hola')", "Escribe en pantalla (para pruebas)", "0.4"],
  ["close", "close()", "Apaga este script", "0.4"],
  ["setOnLuas", "setOnLuas('variable', 1)", "Comparte una variable con otros Lua", "0.5"],
  ["setOnScripts", "setOnScripts('variable', 1)", "Comparte una variable con Lua y HScript", "0.7"],
  ["callOnLuas", "callOnLuas('funcion', {})", "Llama a una función en todos los Lua", "0.5"],
  ["runHaxeCode", "runHaxeCode([[\n  game.camHUD.alpha = 0.5;\n]])", "Código de Haxe dentro del Lua", "0.6"],
  ["runHaxeFunction", "runHaxeFunction('funcion', {})", "Llama a una función de runHaxeCode", "0.7"],
  ["addHaxeLibrary", "addHaxeLibrary('FlxTween', 'flixel.tweens')", "Importa una clase para runHaxeCode", "0.6"],
  ["getTextFromFile", "getTextFromFile('data/archivo.txt')", "Lee un archivo de texto del mod", "0.6"],
  ["checkFileExists", "checkFileExists('images/imagen.png')", "¿Existe el archivo?", "0.6"],
  ["getSongPosition", "getSongPosition()", "Posición de la canción en ms", "0.4"],
];

// Funciones viejas (siguen o no según la versión, pero conviene cambiarlas).
const LUA_OLD = {
  luaSpriteMakeGraphic: "makeGraphic",
  luaSpriteAddAnimationByPrefix: "addAnimationByPrefix",
  luaSpriteAddAnimationByIndices: "addAnimationByIndices",
  luaSpritePlayAnimation: "playAnim",
  objectPlayAnimation: "playAnim",
  characterPlayAnim: "playAnim",
  setLuaSpriteCamera: "setObjectCamera",
  setLuaSpriteScrollFactor: "setScrollFactor",
  scaleLuaSprite: "scaleObject",
  getPropertyLuaSprite: "getProperty",
  setPropertyLuaSprite: "setProperty",
  musicFadeIn: "soundFadeIn",
  musicFadeOut: "soundFadeOut",
};

const LUA_CALLBACKS = [
  ["onCreate", "function onCreate()\n\t\nend", "Al cargar el script (antes de los personajes en stages)"],
  ["onCreatePost", "function onCreatePost()\n\t\nend", "Cuando ya está todo cargado"],
  ["onUpdate", "function onUpdate(elapsed)\n\t\nend", "Cada frame"],
  ["onUpdatePost", "function onUpdatePost(elapsed)\n\t\nend", "Cada frame, al final"],
  ["onBeatHit", "function onBeatHit()\n\t\nend", "En cada beat (curBeat)"],
  ["onStepHit", "function onStepHit()\n\t\nend", "En cada step (curStep, 4 por beat)"],
  ["onSectionHit", "function onSectionHit()\n\t\nend", "En cada sección"],
  ["onSongStart", "function onSongStart()\n\t\nend", "Cuando empieza a sonar"],
  ["onEndSong", "function onEndSong()\n\treturn Function_Continue\nend", "Al terminar (Function_Stop para detenerlo)"],
  ["onStartCountdown", "function onStartCountdown()\n\treturn Function_Continue\nend", "Antes del 3, 2, 1"],
  ["onCountdownTick", "function onCountdownTick(counter)\n\t\nend", "En cada número de la cuenta"],
  ["onEvent", "function onEvent(name, value1, value2)\n\tif name == 'Mi Evento' then\n\t\t\n\tend\nend", "Cuando llega un evento del chart"],
  ["onTimerCompleted", "function onTimerCompleted(tag, loops, loopsLeft)\n\t\nend", "Cuando acaba un runTimer"],
  ["onTweenCompleted", "function onTweenCompleted(tag)\n\t\nend", "Cuando acaba un tween"],
  ["goodNoteHit", "function goodNoteHit(id, direction, noteType, isSustainNote)\n\t\nend", "El jugador le atina a una nota"],
  ["opponentNoteHit", "function opponentNoteHit(id, direction, noteType, isSustainNote)\n\t\nend", "El rival canta una nota"],
  ["noteMiss", "function noteMiss(id, direction, noteType, isSustainNote)\n\t\nend", "El jugador falla una nota"],
  ["onGameOver", "function onGameOver()\n\treturn Function_Continue\nend", "Al perder"],
  ["onPause", "function onPause()\n\treturn Function_Continue\nend", "Al pausar"],
  ["onDestroy", "function onDestroy()\n\t\nend", "Al cerrar el script"],
];

const LUA_VARS = "curBeat curStep curSection songName bpm crochet stepCrochet downscroll middlescroll screenWidth screenHeight defaultCamZoom defaultBoyfriendX defaultBoyfriendY defaultOpponentX defaultOpponentY defaultGirlfriendX defaultGirlfriendY songLength difficultyName isStoryMode framerate lowQuality shadersEnabled Function_Continue Function_Stop Function_StopLua"
  .split(" ")
  .map((v) => [v, v, "Variable del juego"]);

// HScript de Psych 0.7/1.0 (.hx en scripts/ o data/<canción>/)
const HX_ITEMS = [
  ["import", "import flixel.FlxSprite;", "Importa una clase"],
  ["FlxSprite", "var spr = new FlxSprite(0, 0).loadGraphic(Paths.image('imagen'));\nadd(spr);", "Sprite con imagen"],
  ["FlxTween", "FlxTween.tween(spr, {alpha: 0}, 1, {ease: FlxEase.quadOut});", "Animación de propiedades"],
  ["FlxTimer", "new FlxTimer().start(1, function(t) {\n\t\n});", "Esperar un tiempo"],
  ["FlxText", "var txt = new FlxText(0, 0, 0, 'Texto', 24);\ntxt.cameras = [game.camHUD];\nadd(txt);", "Texto"],
  ["game", "game", "PlayState actual"],
  ["Paths.image", "Paths.image('imagen')", "Imagen de images/"],
  ["onCreate", "function onCreate() {\n\t\n}", "Al cargar"],
  ["onCreatePost", "function onCreatePost() {\n\t\n}", "Cuando ya está todo"],
  ["onUpdate", "function onUpdate(elapsed:Float) {\n\t\n}", "Cada frame"],
  ["onBeatHit", "function onBeatHit() {\n\t\n}", "En cada beat"],
  ["onStepHit", "function onStepHit() {\n\t\n}", "En cada step"],
  ["onEvent", "function onEvent(name:String, value1:String, value2:String) {\n\t\n}", "Evento del chart"],
  ["goodNoteHit", "function goodNoteHit(note:Note) {\n\t\n}", "El jugador atina"],
  ["opponentNoteHit", "function opponentNoteHit(note:Note) {\n\t\n}", "El rival canta"],
  ["FlxG.camera.shake", "FlxG.camera.shake(0.01, 0.2);", "Sacudir"],
  ["game.camHUD", "game.camHUD", "Cámara del HUD"],
  ["game.boyfriend", "game.boyfriend", "Jugador"],
  ["game.dad", "game.dad", "Rival"],
];

// V-Slice (.hxc en scripts/ de un mod de Polymod)
const HXC_ITEMS = [
  ["class Module", "import funkin.modding.module.Module;\n\nclass MiModulo extends Module {\n\tpublic function new() {\n\t\tsuper('MiModulo');\n\t}\n}", "Módulo que corre siempre"],
  ["override onUpdate", "override function onUpdate(event:UpdateScriptEvent) {\n\tsuper.onUpdate(event);\n\t\n}", "Cada frame"],
  ["override onBeatHit", "override function onBeatHit(event:SongTimeScriptEvent) {\n\tsuper.onBeatHit(event);\n\t\n}", "En cada beat"],
  ["override onStepHit", "override function onStepHit(event:SongTimeScriptEvent) {\n\tsuper.onStepHit(event);\n\t\n}", "En cada step"],
  ["override onSongStart", "override function onSongStart(event:ScriptEvent) {\n\tsuper.onSongStart(event);\n\t\n}", "Al empezar la canción"],
  ["PlayState.instance", "PlayState.instance", "La partida actual"],
  ["FunkinSprite", "var spr = FunkinSprite.create(0, 0, 'imagen');\nPlayState.instance.add(spr);", "Sprite de V-Slice"],
];

// Campos de los JSON de FNF
const JSON_KEYS = {
  character: ["animations", "anim", "name", "fps", "loop", "indices", "offsets", "image", "position", "camera_position", "scale", "sing_duration", "healthicon", "flip_x", "no_antialiasing", "healthbar_colors", "vocals_file"],
  stage: ["directory", "defaultZoom", "isPixelStage", "boyfriend", "girlfriend", "opponent", "hide_girlfriend", "camera_boyfriend", "camera_opponent", "camera_girlfriend", "camera_speed", "objects"],
  week: ["songs", "weekCharacters", "weekBackground", "weekBefore", "storyName", "weekName", "freeplayColor", "startUnlocked", "hiddenUntilUnlocked", "hideStoryMode", "hideFreeplay", "difficulties"],
  pack: ["name", "description", "color", "restart", "runsGlobally"],
  polymod: ["title", "description", "contributors", "api_version", "mod_version", "license", "dependencies", "optionalDependencies"],
  chart: ["song", "notes", "bpm", "needsVoices", "speed", "player1", "player2", "gfVersion", "stage", "events", "sectionNotes", "mustHitSection", "sectionBeats", "changeBPM"],
};

/** Qué JSON es por su ruta y contenido. */
export function jsonKind(path, text = "") {
  const p = path.toLowerCase();
  if (p.endsWith("_polymod_meta.json")) return "polymod";
  if (p.endsWith("/pack.json")) return "pack";
  if (p.includes("/characters/")) return "character";
  if (p.includes("/stages/")) return "stage";
  if (p.includes("/weeks/")) return "week";
  if (/"sectionNotes"|"notes"\s*:/.test(text.slice(0, 4000))) return "chart";
  return "";
}

/** Tipo de script: lua, hx (Psych) o hxc (V-Slice). */
export function scriptLang(path) {
  const e = (path.split(".").pop() || "").toLowerCase();
  if (e === "lua") return "lua";
  if (e === "hxc") return "hxc";
  if (e === "hx" || e === "hscript" || e === "hxs") return "hx";
  if (e === "json") return "json";
  return "";
}

const LUA_ALL = [
  ...LUA_FN.filter((f) => f[1]).map(([n, ins, d, v]) => ({ name: n, insert: ins, desc: d, since: v, kind: "fn" })),
  ...LUA_CALLBACKS.map(([n, ins, d]) => ({ name: n, insert: ins, desc: d, kind: "cb" })),
  ...LUA_VARS.map(([n, ins, d]) => ({ name: n, insert: ins, desc: d, kind: "var" })),
];

/** Sugerencias para lo que se está escribiendo (palabra antes del cursor). */
export function suggest(lang, path, before, text = "") {
  const m = before.match(/([A-Za-z_][\w.]*)$/);
  const word = m ? m[1] : "";
  if (lang === "json") {
    const kind = jsonKind(path, text);
    const keys = JSON_KEYS[kind] || [];
    const q = before.match(/"([\w]*)$/);
    if (!q) return { word: "", items: [] };
    return {
      word: q[1],
      quoted: true,
      items: keys.filter((k) => k.toLowerCase().startsWith(q[1].toLowerCase())).slice(0, 12).map((k) => ({ name: k, insert: k, desc: kind, kind: "key" })),
    };
  }
  if (word.length < 2) return { word, items: [] };
  const pool = lang === "lua" ? LUA_ALL : lang === "hxc" ? HXC_ITEMS.map(([n, i, d]) => ({ name: n, insert: i, desc: d, kind: "fn" })) : HX_ITEMS.map(([n, i, d]) => ({ name: n, insert: i, desc: d, kind: "fn" }));
  const w = word.toLowerCase();
  const starts = pool.filter((x) => x.name.toLowerCase().startsWith(w));
  const has = pool.filter((x) => !x.name.toLowerCase().startsWith(w) && x.name.toLowerCase().includes(w));
  return { word, items: [...starts, ...has].slice(0, 14) };
}

// Clases que en Psych 1.0 se movieron a paquetes.
const PSYCH1_CLASSES = {
  ClientPrefs: "backend.ClientPrefs",
  Conductor: "backend.Conductor",
  Paths: "backend.Paths",
  CoolUtil: "backend.CoolUtil",
  StageData: "backend.StageData",
  WeekData: "backend.WeekData",
  Highscore: "backend.Highscore",
  Song: "backend.Song",
  Achievements: "backend.Achievements",
  MusicBeatState: "backend.MusicBeatState",
  PlayState: "states.PlayState",
  FreeplayState: "states.FreeplayState",
  MainMenuState: "states.MainMenuState",
  StoryMenuState: "states.StoryMenuState",
  TitleState: "states.TitleState",
  GameOverSubstate: "substates.GameOverSubstate",
  PauseSubState: "substates.PauseSubState",
  Character: "objects.Character",
  Note: "objects.Note",
  StrumNote: "objects.StrumNote",
  HealthIcon: "objects.HealthIcon",
  DialogueBoxPsych: "cutscenes.DialogueBoxPsych",
};

const SINCE = Object.fromEntries(LUA_FN.map(([n, , , v]) => [n, v]));

function verNum(v) {
  const m = String(v || "").match(/(\d+)\.(\d+)/);
  return m ? Number(m[1]) * 100 + Number(m[2]) : 0;
}

/**
 * Revisa si el script jala en una base. engine: { kind, baseVersion }.
 * Devuelve [{ level: ok|warn|bad, text, line?, fix? }]
 */
export function checkScript(lang, text, engine = {}) {
  const out = [];
  const kind = engine.kind || "psych";
  const v = verNum(engine.baseVersion);
  const psych1 = kind === "pslice" || (kind === "psych" && v >= 100) || (kind === "psych" && !v);
  const lineOf = (i) => text.slice(0, i).split("\n").length;

  if (lang === "lua") {
    if (kind === "vslice") out.push({ level: "bad", text: "El FNF oficial (V-Slice) no lee scripts .lua: usa .hxc (Polymod)." });
    if (kind === "codename") out.push({ level: "bad", text: "Codename Engine no lee .lua: sus scripts son .hx con su propia API." });
    // Funciones viejas
    for (const [old, now] of Object.entries(LUA_OLD)) {
      const re = new RegExp(`\\b${old}\\s*\\(`, "g");
      let m;
      while ((m = re.exec(text))) out.push({ level: "warn", text: `${old} es vieja: usa ${now}`, line: lineOf(m.index), fix: { from: old, to: now } });
    }
    // Funciones que aún no existen en esa versión
    const re = /\b([a-zA-Z_]\w*)\s*\(/g;
    let m;
    const seen = new Set();
    while ((m = re.exec(text))) {
      const f = m[1];
      if (seen.has(f) || !SINCE[f]) continue;
      seen.add(f);
      if (v && verNum(SINCE[f]) > v && kind === "psych") out.push({ level: "bad", text: `${f} no existe en Psych ${engine.baseVersion} (llegó en la ${SINCE[f]})`, line: lineOf(m.index) });
    }
    // Clases movidas en Psych 1.0
    const cls = /(getPropertyFromClass|setPropertyFromClass|callMethodFromClass|createInstance)\s*\(\s*(['"])([\w.]+)\2/g;
    while ((m = cls.exec(text))) {
      const c = m[3];
      if (psych1 && PSYCH1_CLASSES[c]) out.push({ level: "bad", text: `En Psych 1.0 «${c}» se llama «${PSYCH1_CLASSES[c]}»`, line: lineOf(m.index), fix: { from: `${m[2]}${c}${m[2]}`, to: `${m[2]}${PSYCH1_CLASSES[c]}${m[2]}`, at: m.index } });
      if (!psych1 && Object.values(PSYCH1_CLASSES).includes(c)) out.push({ level: "bad", text: `«${c}» es de Psych 1.0; en tu versión es «${c.split(".").pop()}»`, line: lineOf(m.index), fix: { from: `${m[2]}${c}${m[2]}`, to: `${m[2]}${c.split(".").pop()}${m[2]}`, at: m.index } });
    }
    if (psych1) {
      const cp = /(['"])(?:backend\.)?ClientPrefs\1\s*,\s*(['"])(?!data\.)(\w+)\2/g;
      while ((m = cp.exec(text)))
        out.push({ level: "warn", text: `En Psych 1.0 las opciones van en ClientPrefs.data: usa 'data.${m[3]}'`, line: lineOf(m.index), fix: { from: `${m[2]}${m[3]}${m[2]}`, to: `${m[2]}data.${m[3]}${m[2]}`, at: m.index } });
    }
    // Sintaxis básica: bloques sin cerrar
    const opens = (text.match(/\b(function|if|for|while)\b/g) || []).length - (text.match(/\belseif\b/g) || []).length;
    const ends = (text.match(/\bend\b/g) || []).length;
    const repeats = (text.match(/\brepeat\b/g) || []).length;
    if (opens - repeats !== ends) out.push({ level: "bad", text: `Hay ${Math.abs(opens - repeats - ends)} ${opens - repeats > ends ? "«end» que falta" : "«end» de más"} (revisa function/if/for)` });
  }

  if (lang === "hx") {
    if (kind === "vslice") out.push({ level: "warn", text: "V-Slice usa .hxc con clases (extends Module); un .hx de Psych no lo lee." });
    if (kind === "psych" && v && v < 7) out.push({ level: "bad", text: `Psych ${engine.baseVersion} no lee archivos .hx (llegaron en la 0.7); usa runHaxeCode en un .lua.` });
    if (/\bextends\s+(Module|Song|Stage)\b/.test(text) && kind !== "vslice") out.push({ level: "bad", text: "Esto parece de V-Slice (clase que extiende Module/Song); en Psych no va." });
    const opens = (text.match(/\{/g) || []).length;
    const closes = (text.match(/\}/g) || []).length;
    if (opens !== closes) out.push({ level: "bad", text: `Llaves sin cerrar: ${opens} «{» y ${closes} «}»` });
  }

  if (lang === "hxc") {
    if (kind !== "vslice") out.push({ level: "bad", text: "Los .hxc son del FNF oficial (V-Slice); Psych y sus derivados no los leen." });
    if (!/\bclass\s+\w+/.test(text)) out.push({ level: "warn", text: "Un .hxc necesita una clase (class MiScript extends Module {…})." });
  }

  if (lang === "json") {
    try {
      JSON.parse(text);
    } catch (e) {
      const mm = String(e.message).match(/position (\d+)/);
      out.push({ level: "bad", text: "El JSON tiene un error", line: mm ? lineOf(Number(mm[1])) : undefined });
    }
  }

  if (!out.length) out.push({ level: "ok", text: "No encontré problemas para esta base." });
  return out;
}

/** Aplica todos los arreglos automáticos de la revisión. */
export function applyFixes(text, issues) {
  let t = text;
  const byPos = issues.filter((i) => i.fix?.at != null).sort((a, b) => b.fix.at - a.fix.at);
  for (const i of byPos) {
    const at = t.indexOf(i.fix.from, i.fix.at);
    if (at >= 0) t = t.slice(0, at) + i.fix.to + t.slice(at + i.fix.from.length);
  }
  for (const i of issues.filter((x) => x.fix && x.fix.at == null)) t = t.replace(new RegExp(`\\b${i.fix.from}\\s*\\(`, "g"), `${i.fix.to}(`);
  return t;
}
