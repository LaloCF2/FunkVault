// Colores para el editor de código (Lua, HScript/Haxe, JSON, XML, GLSL).
// Ligero y hecho a mano: un recorrido con expresiones por lenguaje.

const esc = (s) => s.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;");

const words = (s) => new Set(s.split(/\s+/).filter(Boolean));

const LUA_KW = words("and break do else elseif end false for function goto if in local nil not or repeat return then true until while");
// Funciones y callbacks comunes de Psych Engine.
const LUA_FN = words(
  "onCreate onCreatePost onUpdate onUpdatePost onBeatHit onStepHit onSectionHit onSongStart onEndSong onDestroy onEvent onCountdownTick onCountdownStarted onTimerCompleted onTweenCompleted onSoundFinished onGameOver onPause onResume goodNoteHit opponentNoteHit noteMiss noteMissPress onSpawnNote onKeyPress onKeyRelease onStartCountdown onMoveCamera " +
    "makeLuaSprite makeAnimatedLuaSprite addLuaSprite removeLuaSprite makeLuaText addLuaText setTextString setTextSize setTextColor setTextFont setProperty getProperty setPropertyFromClass getPropertyFromClass setPropertyFromGroup getPropertyFromGroup setObjectCamera setScrollFactor scaleObject setGraphicSize updateHitbox screenCenter " +
    "addAnimationByPrefix addAnimationByIndices objectPlayAnimation playAnim addOffset doTweenX doTweenY doTweenAlpha doTweenAngle doTweenZoom doTweenColor noteTweenX noteTweenY noteTweenAlpha cancelTween runTimer cancelTimer cameraShake cameraFlash cameraFade " +
    "playSound playMusic stopSound debugPrint triggerEvent characterPlayAnim characterDance setHealth getHealth addHealth setScore addScore getRandomInt getRandomFloat getRandomBool precacheImage precacheSound luaSpriteExists setShaderFloat initLuaShader setSpriteShader " +
    "print require pairs ipairs tostring tonumber type math string table os io"
);
const HX_KW = words(
  "abstract break case cast catch class continue default do dynamic else enum extends extern false final for function if implements import in inline interface macro new null override package private public return static super switch this throw true try typedef untyped using var while"
);
const HX_FN = words(
  "create createPost update updatePost beatHit stepHit sectionHit onCreate onUpdate onBeatHit onStepHit onSongStart onEndSong goodNoteHit opponentNoteHit noteMiss trace FlxG FlxSprite FlxTween FlxEase FlxTimer FlxText FlxColor FlxMath PlayState Paths Conductor game add remove insert"
);
const GLSL_KW = words(
  "attribute const uniform varying in out inout break continue do for while if else discard return true false void bool int float vec2 vec3 vec4 bvec2 bvec3 bvec4 ivec2 ivec3 ivec4 mat2 mat3 mat4 sampler2D precision highp mediump lowp struct"
);
const GLSL_FN = words(
  "main texture2D texture flixel_texture2D gl_FragColor gl_FragCoord gl_Position openfl_TextureCoordv bitmap mix clamp smoothstep step sin cos tan abs floor ceil fract mod pow sqrt length distance dot cross normalize min max"
);

/** [regex con grupos, clases]: el primer grupo que coincide decide la clase. */
function tokenizer(rules) {
  // Cada regla es un grupo; adentro solo hay grupos (?:…) para que los números cuadren.
  const source = rules.map((r) => `(${r[0].source})`).join("|");
  return (src, word) => {
    let out = "";
    let last = 0;
    const g = new RegExp(source, "g");
    let m;
    while ((m = g.exec(src))) {
      if (m[0] === "") {
        g.lastIndex++;
        continue;
      }
      let k = 1;
      while (k <= rules.length && m[k] === undefined) k++;
      let cls = rules[k - 1]?.[1];
      if (cls === "word") cls = word(m[0]);
      out += esc(src.slice(last, m.index));
      out += cls ? `<span class="t-${cls}">${esc(m[0])}</span>` : esc(m[0]);
      last = g.lastIndex;
    }
    return out + esc(src.slice(last));
  };
}

const NUM = /\b(?:0x[0-9a-fA-F]+|\d+(?:\.\d+)?(?:[eE][+-]?\d+)?)\b/;
const WORD = /[A-Za-z_][A-Za-z0-9_]*/;

const lua = tokenizer([
  [/--\[=*\[[\s\S]*?\]=*\]|--[^\n]*/, "com"],
  [/\[=*\[[\s\S]*?\]=*\]|"(?:\\.|[^"\\\n])*"|'(?:\\.|[^'\\\n])*'/, "str"],
  [NUM, "num"],
  [WORD, "word"],
]);

const hx = tokenizer([
  [/\/\*[\s\S]*?\*\/|\/\/[^\n]*/, "com"],
  [/"(?:\\.|[^"\\])*"|'(?:\\.|[^'\\])*'/, "str"],
  [NUM, "num"],
  [/@:?[A-Za-z_]+/, "meta"],
  [WORD, "word"],
]);

const glsl = tokenizer([
  [/\/\*[\s\S]*?\*\/|\/\/[^\n]*/, "com"],
  [/#[a-z]+[^\n]*/, "meta"],
  [NUM, "num"],
  [WORD, "word"],
]);

const json = tokenizer([
  [/"(?:\\.|[^"\\])*"(?=\s*:)/, "key"],
  [/"(?:\\.|[^"\\])*"/, "str"],
  [/-?\b\d+(?:\.\d+)?(?:[eE][+-]?\d+)?\b/, "num"],
  [/\b(?:true|false|null)\b/, "kw"],
  [/[{}[\]]/, "pun"],
]);

const xml = tokenizer([
  [/<!--[\s\S]*?-->/, "com"],
  [/<\?[\s\S]*?\?>/, "meta"],
  [/<\/?[A-Za-z_][\w:.-]*|\/?>/, "tag"],
  [/[A-Za-z_][\w:.-]*(?==)/, "attr"],
  [/"[^"]*"|'[^']*'/, "str"],
]);

const LANG = {
  lua: [lua, (w) => (LUA_KW.has(w) ? "kw" : LUA_FN.has(w) ? "fn" : null)],
  hx: [hx, (w) => (HX_KW.has(w) ? "kw" : HX_FN.has(w) ? "fn" : /^[A-Z]/.test(w) ? "type" : null)],
  glsl: [glsl, (w) => (GLSL_KW.has(w) ? "kw" : GLSL_FN.has(w) ? "fn" : null)],
  json: [json, () => null],
  xml: [xml, () => null],
};

const BY_EXT = { lua: "lua", hx: "hx", hxs: "hx", hxc: "hx", hscript: "hx", json: "json", xml: "xml", frag: "glsl", vert: "glsl", glsl: "glsl", fsh: "glsl", vsh: "glsl" };

export function langOf(ext) {
  return BY_EXT[String(ext || "").toLowerCase()] || null;
}

/** Texto → HTML con colores. null si el lenguaje no tiene colores. */
export function highlight(text, lang) {
  const l = LANG[lang];
  if (!l) return null;
  // El salto final hace que la última línea vacía también ocupe espacio (igual que el textarea).
  return l[0](text, l[1]) + "\n";
}
