// Plantillas completas para crear archivos desde cero (Psych Engine, P-Slice y V-Slice).
// Cada una funciona tal cual; los comentarios dicen qué cambiar.

export const TEMPLATES = [
  // ---------------- Lua (Psych / P-Slice / NovaFlare) ----------------
  {
    id: "lua-stage",
    lang: "lua",
    folder: "stages",
    name: "mi-escenario.lua",
    title: "Escenario",
    desc: "Fondo con capas que se mueven distinto con la cámara (va en stages/, junto a su .json)",
    code: `-- Escenario: cada capa es una imagen de images/ (sin .png).
-- setScrollFactor: 1 = se mueve igual que la cámara, 0.5 = la mitad (se ve lejos), 0 = fija.

function onCreate()
	-- Cielo (lo más lejano)
	makeLuaSprite('cielo', 'stageback', -600, -200)
	setScrollFactor('cielo', 0.6, 0.6)
	addLuaSprite('cielo', false)

	-- Piso
	makeLuaSprite('piso', 'stagefront', -650, 600)
	setScrollFactor('piso', 0.95, 0.95)
	scaleObject('piso', 1.1, 1.1)
	addLuaSprite('piso', false)

	-- Cortinas (delante de los personajes)
	if not lowQuality then
		makeLuaSprite('cortinas', 'stagecurtains', -500, -300)
		setScrollFactor('cortinas', 1.3, 1.3)
		scaleObject('cortinas', 0.9, 0.9)
		addLuaSprite('cortinas', true)
	end
end
`,
  },
  {
    id: "lua-song",
    lang: "lua",
    folder: "data",
    name: "script.lua",
    title: "Script de canción",
    desc: "Zoom en cada compás, destello en un paso y texto al empezar (va en data/<canción>/)",
    code: `-- Script de canción: se pone en data/<canción>/ y solo corre en esa canción.

local zoomCadaBeat = 4 -- cada cuántos beats hace zoom

function onCreatePost()
	-- Texto con el nombre de la canción (aparece y se va)
	makeLuaText('titulo', songName, 0, 0, 120)
	setTextSize('titulo', 40)
	setTextBorder('titulo', 3, '000000')
	setObjectCamera('titulo', 'hud')
	screenCenter('titulo', 'x')
	setProperty('titulo.alpha', 0)
	addLuaText('titulo')
end

function onSongStart()
	doTweenAlpha('tituloEntra', 'titulo', 1, 0.6, 'quadOut')
	runTimer('quitarTitulo', 3)
end

function onTimerCompleted(tag)
	if tag == 'quitarTitulo' then
		doTweenAlpha('tituloSale', 'titulo', 0, 1, 'quadIn')
	end
end

function onBeatHit()
	if curBeat % zoomCadaBeat == 0 then
		triggerEvent('Add Camera Zoom', '0.015', '0.03')
	end
end

function onStepHit()
	-- Cambia 128 por el paso donde quieras el destello
	if curStep == 128 then
		cameraFlash('game', 'FFFFFF', 0.6, true)
	end
end
`,
  },
  {
    id: "lua-event",
    lang: "lua",
    folder: "custom_events",
    name: "Mi Evento.lua",
    title: "Evento personalizado",
    desc: "Evento para el editor de charts: destello y sacudida con valores (va en custom_events/)",
    code: `-- Evento: el nombre del archivo es el nombre del evento en el editor de charts.
-- Valor 1: color del destello (ej. FF0000). Valor 2: fuerza de la sacudida (ej. 0.02).

function onEvent(name, value1, value2)
	if name == 'Mi Evento' then
		local color = value1 ~= '' and value1 or 'FFFFFF'
		local fuerza = tonumber(value2) or 0.01
		cameraFlash('game', color, 0.5, true)
		cameraShake('game', fuerza, 0.25)
		cameraShake('hud', fuerza / 2, 0.25)
	end
end
`,
  },
  {
    id: "lua-notetype",
    lang: "lua",
    folder: "custom_notetypes",
    name: "Nota Peligro.lua",
    title: "Tipo de nota",
    desc: "Nota que quita vida si la tocas y no se falla al dejarla pasar (va en custom_notetypes/)",
    code: `-- Tipo de nota: el nombre del archivo es el que eliges en el editor de charts.
local tipo = 'Nota Peligro'

function onCreate()
	for i = 0, getProperty('unspawnNotes.length') - 1 do
		if getPropertyFromGroup('unspawnNotes', i, 'noteType') == tipo then
			-- Textura de la nota (images/NOTE_assets si no tienes una propia)
			setPropertyFromGroup('unspawnNotes', i, 'texture', 'NOTE_assets')
			setPropertyFromGroup('unspawnNotes', i, 'colorTransform.redOffset', 120)
			-- No cuenta como fallo si no la tocas
			setPropertyFromGroup('unspawnNotes', i, 'ignoreNote', true)
			setPropertyFromGroup('unspawnNotes', i, 'hitCausesMiss', true)
		end
	end
end

function goodNoteHit(id, direction, noteType, isSustainNote)
	if noteType == tipo then
		addHealth(-0.3)
		cameraShake('game', 0.01, 0.2)
		playSound('missnote1', 0.6)
	end
end
`,
  },
  {
    id: "lua-hud",
    lang: "lua",
    folder: "scripts",
    name: "hud.lua",
    title: "HUD y barra de vida",
    desc: "Colores de la barra de vida, flechas del rival transparentes y texto de puntaje (va en scripts/)",
    code: `-- HUD: corre en todas las canciones si está en scripts/.

function onCreatePost()
	setHealthBarColors('FF3366', '33CCFF') -- rival, jugador

	-- Flechas del rival medio transparentes
	for i = 0, 3 do
		setPropertyFromGroup('opponentStrums', i, 'alpha', 0.4)
	end

	makeLuaText('info', '', 0, 20, screenHeight - 40)
	setTextSize('info', 18)
	setObjectCamera('info', 'hud')
	addLuaText('info')
end

function onUpdatePost(elapsed)
	setTextString('info', 'Puntos: ' .. getProperty('songScore') .. '  ·  Fallos: ' .. getProperty('songMisses'))
end
`,
  },
  {
    id: "lua-cutscene",
    lang: "lua",
    folder: "data",
    name: "script.lua",
    title: "Video o diálogo antes de empezar",
    desc: "Muestra un video (videos/) o el diálogo antes de la cuenta, solo en modo historia",
    code: `-- Antes de la cuenta regresiva: video o diálogo (solo en modo historia y la primera vez).
local yaSeVio = false

function onStartCountdown()
	if isStoryMode and not yaSeVio then
		yaSeVio = true
		-- Video: pon el nombre de videos/<nombre>.mp4
		startVideo('intro')
		-- O diálogo de data/<canción>/dialogue.json:
		-- startDialogue('dialogue', 'breakfast')
		return Function_Stop
	end
	return Function_Continue
end
`,
  },

  // ---------------- HScript de Psych (.hx, Psych 0.7+ / 1.0 / P-Slice) ----------------
  {
    id: "hx-song",
    lang: "hx",
    folder: "scripts",
    name: "script.hx",
    title: "Script HScript (Psych)",
    desc: "Lo mismo que un .lua pero en Haxe: sprite, tween y zoom en el beat",
    code: `import flixel.FlxSprite;
import flixel.tweens.FlxTween;
import flixel.tweens.FlxEase;

var luz:FlxSprite;

function onCreatePost() {
	luz = new FlxSprite(0, 0).makeGraphic(FlxG.width, FlxG.height, 0xFFFFFFFF);
	luz.cameras = [game.camHUD];
	luz.alpha = 0;
	add(luz);
}

function onBeatHit() {
	if (curBeat % 4 == 0) {
		luz.alpha = 0.25;
		FlxTween.tween(luz, {alpha: 0}, 0.4, {ease: FlxEase.quadOut});
		FlxG.camera.zoom += 0.015;
	}
}
`,
  },
  {
    id: "hx-stage",
    lang: "hx",
    folder: "stages",
    name: "mi-escenario.hx",
    title: "Escenario HScript (Psych)",
    desc: "Escenario con capas en Haxe (va en stages/, junto a su .json)",
    code: `import flixel.FlxSprite;

function onCreate() {
	var cielo = new FlxSprite(-600, -200).loadGraphic(Paths.image('stageback'));
	cielo.scrollFactor.set(0.6, 0.6);
	addBehindGF(cielo);

	var piso = new FlxSprite(-650, 600).loadGraphic(Paths.image('stagefront'));
	piso.scale.set(1.1, 1.1);
	piso.updateHitbox();
	addBehindGF(piso);
}
`,
  },

  // ---------------- V-Slice (.hxc) ----------------
  {
    id: "hxc-module",
    lang: "hxc",
    folder: "scripts",
    name: "MiModulo.hxc",
    title: "Módulo (FNF oficial)",
    desc: "Script de V-Slice que corre en todo el juego: zoom en cada compás",
    code: `import funkin.modding.module.Module;
import funkin.play.PlayState;
import funkin.modding.events.ScriptEvent;

class MiModulo extends Module {
	public function new() {
		super('MiModulo');
	}

	override function onBeatHit(event:SongTimeScriptEvent) {
		super.onBeatHit(event);
		if (PlayState.instance == null) return;
		if (event.beat % 4 == 0) {
			PlayState.instance.camGame.zoom += 0.015;
		}
	}
}
`,
  },
  {
    id: "hxc-song",
    lang: "hxc",
    folder: "scripts/songs",
    name: "MiCancion.hxc",
    title: "Script de canción (FNF oficial)",
    desc: "Script de V-Slice para una canción (cambia el id por el de tu canción)",
    code: `import funkin.play.song.Song;
import funkin.play.PlayState;
import funkin.modding.events.ScriptEvent;

class MiCancion extends Song {
	public function new() {
		super('mi-cancion'); // id de la canción (carpeta en data/songs/)
	}

	override function onSongStart(event:ScriptEvent) {
		super.onSongStart(event);
		PlayState.instance.camHUD.flash(0xFFFFFFFF, 0.5);
	}
}
`,
  },

  // ---------------- JSON ----------------
  {
    id: "json-character",
    lang: "json",
    folder: "characters",
    name: "mi-personaje.json",
    title: "Personaje (Psych)",
    desc: "Idle y las 4 direcciones; cambia los prefijos por los de tu XML",
    code: JSON.stringify(
      {
        animations: [
          { anim: "idle", name: "Idle", fps: 24, loop: false, indices: [], offsets: [0, 0] },
          { anim: "singLEFT", name: "Left", fps: 24, loop: false, indices: [], offsets: [0, 0] },
          { anim: "singDOWN", name: "Down", fps: 24, loop: false, indices: [], offsets: [0, 0] },
          { anim: "singUP", name: "Up", fps: 24, loop: false, indices: [], offsets: [0, 0] },
          { anim: "singRIGHT", name: "Right", fps: 24, loop: false, indices: [], offsets: [0, 0] },
        ],
        image: "characters/mi-personaje",
        position: [0, 0],
        camera_position: [0, 0],
        scale: 1,
        sing_duration: 4,
        healthicon: "face",
        flip_x: false,
        no_antialiasing: false,
        healthbar_colors: [161, 161, 161],
      },
      null,
      2
    ),
  },
  {
    id: "json-stage",
    lang: "json",
    folder: "stages",
    name: "mi-escenario.json",
    title: "Escenario (posiciones)",
    desc: "Dónde se paran los personajes y el zoom de la cámara",
    code: JSON.stringify(
      {
        directory: "",
        defaultZoom: 0.9,
        isPixelStage: false,
        boyfriend: [770, 100],
        girlfriend: [400, 130],
        opponent: [100, 100],
        hide_girlfriend: false,
        camera_boyfriend: [0, 0],
        camera_opponent: [0, 0],
        camera_girlfriend: [0, 0],
        camera_speed: 1,
      },
      null,
      2
    ),
  },
  {
    id: "json-week",
    lang: "json",
    folder: "weeks",
    name: "mi-semana.json",
    title: "Semana",
    desc: "Canciones del modo historia y freeplay",
    code: JSON.stringify(
      {
        songs: [["Mi Cancion", "face", [146, 113, 253]]],
        hiddenUntilUnlocked: false,
        hideFreeplay: false,
        weekBackground: "stage",
        difficulties: "",
        weekCharacters: ["dad", "bf", "gf"],
        storyName: "Mi Semana",
        weekName: "Mi Semana",
        freeplayColor: [146, 113, 253],
        hideStoryMode: false,
        weekBefore: "tutorial",
        startUnlocked: true,
      },
      null,
      2
    ),
  },
  {
    id: "json-pack",
    lang: "json",
    folder: "",
    name: "pack.json",
    title: "pack.json (Psych)",
    desc: "Nombre, descripción y color del mod en el menú de mods",
    code: JSON.stringify({ name: "Mi Mod", description: "Port por LaloCF", color: [170, 0, 255], restart: false, runsGlobally: false }, null, 2),
  },
  {
    id: "json-polymod",
    lang: "json",
    folder: "",
    name: "_polymod_meta.json",
    title: "_polymod_meta.json (FNF oficial)",
    desc: "Sin este archivo el FNF oficial no carga el mod",
    code: JSON.stringify(
      { title: "Mi Mod", description: "Port por LaloCF", contributors: [{ name: "LaloCF", role: "Port" }], api_version: "0.6.3", mod_version: "1.0.0", license: "Apache-2.0" },
      null,
      2
    ),
  },
  {
    id: "json-chart",
    lang: "json",
    folder: "data",
    name: "mi-cancion-hard.json",
    title: "Chart vacío (Psych)",
    desc: "Chart sin notas para empezar en el editor",
    code: JSON.stringify(
      {
        song: {
          song: "Mi Cancion",
          notes: [{ sectionNotes: [], sectionBeats: 4, mustHitSection: true, gfSection: false, altAnim: false, changeBPM: false, bpm: 120 }],
          events: [],
          bpm: 120,
          needsVoices: true,
          speed: 2.5,
          player1: "bf",
          player2: "dad",
          gfVersion: "gf",
          stage: "stage",
        },
      },
      null,
      2
    ),
  },
];

/** Plantillas que sirven para un tipo de archivo (por extensión). */
export function templatesFor(ext) {
  const lang = { lua: "lua", hx: "hx", hscript: "hx", hxs: "hx", hxc: "hxc", json: "json" }[ext] || "";
  return lang ? TEMPLATES.filter((t) => t.lang === lang) : TEMPLATES;
}
