// Vista previa de scripts .lua de Psych: corre el Lua de verdad (fengari) con las funciones del
// juego simuladas y dibuja en un lienzo de 1280×720 cómo se vería: sprites, animaciones (XML),
// textos, tweens, cámara, destellos, sacudidas, temporizadores, beats y flechas.
// No es el juego: personajes y HUD son siluetas; lo que no se simula se anota en "No simulado".

const W = 1280;
const H = 720;

const EASE = {
  linear: (t) => t,
  quadin: (t) => t * t,
  quadout: (t) => t * (2 - t),
  quadinout: (t) => (t < 0.5 ? 2 * t * t : -1 + (4 - 2 * t) * t),
  cubein: (t) => t * t * t,
  cubeout: (t) => --t * t * t + 1,
  cubeinout: (t) => (t < 0.5 ? 4 * t * t * t : (t - 1) * (2 * t - 2) * (2 * t - 2) + 1),
  sinein: (t) => 1 - Math.cos((t * Math.PI) / 2),
  sineout: (t) => Math.sin((t * Math.PI) / 2),
  sineinout: (t) => -(Math.cos(Math.PI * t) - 1) / 2,
  expoin: (t) => (t === 0 ? 0 : Math.pow(2, 10 * t - 10)),
  expoout: (t) => (t === 1 ? 1 : 1 - Math.pow(2, -10 * t)),
  backout: (t) => 1 + 2.70158 * Math.pow(t - 1, 3) + 1.70158 * Math.pow(t - 1, 2),
  backin: (t) => 2.70158 * t * t * t - 1.70158 * t * t,
  circout: (t) => Math.sqrt(1 - Math.pow(t - 1, 2)),
  elasticout: (t) => (t === 0 || t === 1 ? t : Math.pow(2, -10 * t) * Math.sin((t * 10 - 0.75) * ((2 * Math.PI) / 3)) + 1),
  bounceout: (t) => {
    const n = 7.5625;
    const d = 2.75;
    if (t < 1 / d) return n * t * t;
    if (t < 2 / d) return n * (t -= 1.5 / d) * t + 0.75;
    if (t < 2.5 / d) return n * (t -= 2.25 / d) * t + 0.9375;
    return n * (t -= 2.625 / d) * t + 0.984375;
  },
};
const ease = (name) => EASE[String(name || "linear").toLowerCase()] || EASE.linear;

const hexColor = (c, fallback = "#ffffff") => {
  const s = String(c ?? "").replace(/^0x/i, "").replace(/^#/, "");
  if (/^[0-9a-f]{8}$/i.test(s)) return "#" + s.slice(2);
  if (/^[0-9a-f]{6}$/i.test(s)) return "#" + s;
  const named = { white: "#ffffff", black: "#000000", red: "#ff0000", blue: "#0000ff", green: "#00ff00", yellow: "#ffff00", purple: "#800080", pink: "#ff69b4", orange: "#ffa500", gray: "#808080" };
  return named[s.toLowerCase()] || fallback;
};

/** Lee los frames de un XML de Sparrow. */
function parseSparrow(xml) {
  const frames = [];
  const re = /<SubTexture\b([^>]*)\/?>/g;
  let m;
  while ((m = re.exec(xml))) {
    const a = {};
    m[1].replace(/(\w+)\s*=\s*"([^"]*)"/g, (_, k, v) => (a[k] = v));
    frames.push({
      name: a.name || "",
      x: +a.x || 0,
      y: +a.y || 0,
      w: +a.width || 0,
      h: +a.height || 0,
      fx: +a.frameX || 0,
      fy: +a.frameY || 0,
      fw: +a.frameWidth || +a.width || 0,
      fh: +a.frameHeight || +a.height || 0,
    });
  }
  return frames;
}

/**
 * opts: { canvas, code, path, bpm, readText(path), imageUrl(path), onLog(level, text), onState(s) }
 */
export async function createRunner(opts) {
  const F = await import("fengari-web");
  const fengari = F.default || F;
  const { lua, lauxlib, lualib, to_luastring } = fengari;
  const ctx = opts.canvas.getContext("2d");
  const log = (level, text) => opts.onLog?.(level, text);

  // ---------- Carpeta del mod ----------
  const modRoot = (() => {
    const m = opts.path.match(/^(.*\/mods\/[^/]+)\//);
    if (m) return m[1];
    const parts = opts.path.split("/");
    const i = parts.findIndex((p) => ["stages", "scripts", "data", "custom_events", "custom_notetypes"].includes(p));
    return i > 0 ? parts.slice(0, i).join("/") : parts.slice(0, -1).join("/");
  })();

  // ---------- Estado del "juego" ----------
  const S = {
    objs: new Map(),
    order: [], // tags de la cámara del juego, en orden de dibujo
    hudOrder: [],
    cam: { zoom: 0.9, def: 0.9, x: 640, y: 360, angle: 0, alpha: 1, shake: null, flash: null, fade: null },
    hud: { zoom: 1, angle: 0, alpha: 1, shake: null, flash: null },
    camZooming: true,
    tweens: [],
    timers: [],
    health: 1,
    score: 0,
    misses: 0,
    songPos: 0,
    step: -1,
    playing: false,
    bpm: opts.bpm || 120,
    downscroll: false,
    unknown: new Set(),
    strums: [],
  };
  const imgCache = new Map();

  function loadImage(name) {
    if (imgCache.has(name)) return imgCache.get(name);
    const entry = { img: null, frames: null, ok: false, name };
    imgCache.set(name, entry);
    const url = opts.imageUrl(`${modRoot}/images/${name}.png`);
    if (url) {
      const im = new Image();
      im.onload = () => {
        entry.img = im;
        entry.ok = true;
      };
      im.onerror = () => log("warn", `No encontré images/${name}.png (se ve un cuadro gris)`);
      im.src = url;
    } else log("info", `images/${name}.png: en esta vista se ve un cuadro (la imagen real sale en el celular)`);
    return entry;
  }

  async function loadXml(name, entry) {
    try {
      const xml = await opts.readText(`${modRoot}/images/${name}.xml`);
      entry.frames = parseSparrow(xml);
    } catch {
      log("warn", `No encontré images/${name}.xml para la animación`);
      entry.frames = [];
    }
  }

  function newObj(tag, extra = {}) {
    return {
      tag, x: 0, y: 0, scaleX: 1, scaleY: 1, sfX: 1, sfY: 1, alpha: 1, angle: 0, visible: true, flipX: false,
      cam: "game", front: false, hb: false, color: null, blend: null, w: 0, h: 0, src: null, fill: null,
      anims: {}, anim: null, frame: 0, animT: 0, text: null, size: 16, textColor: "#ffffff", border: 0, borderColor: "#000000", align: "left", width: 0,
      ...extra,
    };
  }

  // Personajes y flechas de mentira (siluetas)
  const chars = { boyfriend: [770, 100], gf: [400, 130], dad: [100, 100] };
  try {
    const name = opts.path.split("/").pop().replace(/\.(lua|hx)$/i, "");
    if (/\/stages\//.test(opts.path)) {
      const j = JSON.parse(await opts.readText(opts.path.replace(/\.(lua|hx)$/i, ".json")));
      if (j.boyfriend) chars.boyfriend = j.boyfriend;
      if (j.girlfriend) chars.gf = j.girlfriend;
      if (j.opponent) chars.dad = j.opponent;
      if (j.defaultZoom) S.cam.zoom = S.cam.def = j.defaultZoom;
      if (j.hide_girlfriend) chars.gf = null;
      log("info", `Usando posiciones de stages/${name}.json`);
    }
  } catch {
    /* sin json: posiciones normales */
  }
  const CH_SIZE = { boyfriend: [380, 400], gf: [420, 440], dad: [380, 460] };
  for (const [tag, pos] of Object.entries(chars)) {
    if (!pos) continue;
    const o = newObj(tag, { x: pos[0], y: pos[1], w: CH_SIZE[tag][0], h: CH_SIZE[tag][1], ghost: tag, sfX: tag === "gf" ? 0.95 : 1, sfY: tag === "gf" ? 0.95 : 1 });
    S.objs.set(tag, o);
  }
  const charTags = ["gf", "dad", "boyfriend"].filter((t) => S.objs.has(t));
  // Cámara entre el rival y el jugador
  const mid = (t) => (S.objs.get(t) ? [S.objs.get(t).x + S.objs.get(t).w / 2, S.objs.get(t).y + S.objs.get(t).h / 2] : [640, 360]);
  {
    const a = mid("dad");
    const b = mid("boyfriend");
    S.cam.x = (a[0] + b[0]) / 2;
    S.cam.y = (a[1] + b[1]) / 2 - 50;
  }
  for (let i = 0; i < 8; i++) S.strums.push({ x: (i < 4 ? 92 : 732) + (i % 4) * 112, y: 50, alpha: 1, angle: 0 });

  // ---------- Propiedades ("tag.x", "camGame.zoom", "boyfriend.alpha"…) ----------
  const camProxy = (c) => ({ get: (k) => (k === "zoom" ? c.zoom : k === "alpha" ? c.alpha : k === "angle" ? c.angle : k === "x" ? 0 : undefined), set: (k, v) => (c[k === "zoom" ? "zoom" : k] = v) });
  function getProp(path) {
    const p = path.split(".");
    if (p[0] === "camGame") return camProxy(S.cam).get(p[1]);
    if (p[0] === "camHUD") return camProxy(S.hud).get(p[1]);
    if (p[0] === "defaultCamZoom") return S.cam.def;
    if (p[0] === "camZooming") return S.camZooming;
    if (p[0] === "health") return S.health;
    if (p[0] === "songScore") return S.score;
    if (p[0] === "songMisses") return S.misses;
    if (p[0] === "unspawnNotes" || p[0] === "notes") return p[1] === "length" ? 0 : undefined;
    if (/^(strumLineNotes|playerStrums|opponentStrums)$/.test(p[0])) return p[1] === "length" ? (p[0] === "strumLineNotes" ? 8 : 4) : undefined;
    const o = S.objs.get(p[0]);
    if (!o) return undefined;
    const k = p.slice(1).join(".");
    const map = { "scale.x": "scaleX", "scale.y": "scaleY", "scrollFactor.x": "sfX", "scrollFactor.y": "sfY", width: "w", height: "h" };
    const key = map[k] || k;
    if (key === "w") return o.w * Math.abs(o.scaleX);
    if (key === "h") return o.h * Math.abs(o.scaleY);
    if (key === "animation.curAnim.name") return o.anim;
    return o[key];
  }
  function setProp(path, v) {
    const p = path.split(".");
    if (p[0] === "camGame") return camProxy(S.cam).set(p[1], v);
    if (p[0] === "camHUD") return camProxy(S.hud).set(p[1], v);
    if (p[0] === "defaultCamZoom") return (S.cam.def = v);
    if (p[0] === "camZooming") return (S.camZooming = v);
    if (p[0] === "health") return (S.health = v);
    if (p[0] === "camFollow") return p[1] === "x" ? (S.cam.x = v) : (S.cam.y = v);
    const o = S.objs.get(p[0]);
    if (!o) {
      S.unknown.add(`setProperty('${path}')`);
      return;
    }
    const k = p.slice(1).join(".");
    const map = { "scale.x": "scaleX", "scale.y": "scaleY", "scrollFactor.x": "sfX", "scrollFactor.y": "sfY" };
    o[map[k] || k] = v;
  }

  // ---------- Tweens y temporizadores ----------
  function tween(name, target, props, dur, easeName) {
    S.tweens = S.tweens.filter((t) => t.name !== name);
    const from = {};
    for (const k of Object.keys(props)) from[k] = target.get(k);
    S.tweens.push({ name, target, from, to: props, dur: Math.max(0.0001, dur), t: 0, ease: ease(easeName) });
  }
  const objTarget = (tag) => ({ get: (k) => getProp(`${tag}.${k}`) ?? 0, set: (k, v) => setProp(`${tag}.${k}`, v) });
  const strumTarget = (i) => ({ get: (k) => S.strums[i]?.[k] ?? 0, set: (k, v) => S.strums[i] && (S.strums[i][k] = v) });

  // ---------- Lua ----------
  const L = lauxlib.luaL_newstate();
  lualib.luaL_openlibs(L);
  const arg = (i) => {
    const t = lua.lua_type(L, i);
    if (t === lua.LUA_TNUMBER) return lua.lua_tonumber(L, i);
    if (t === lua.LUA_TSTRING) return lua.lua_tojsstring(L, i);
    if (t === lua.LUA_TBOOLEAN) return lua.lua_toboolean(L, i);
    if (t === lua.LUA_TTABLE) {
      const out = {};
      lua.lua_pushnil(L);
      const idx = i < 0 ? i - 1 : i;
      while (lua.lua_next(L, idx) !== 0) {
        const k = lua.lua_type(L, -2) === lua.LUA_TSTRING ? lua.lua_tojsstring(L, -2) : lua.lua_tonumber(L, -2);
        out[k] = arg(-1);
        lua.lua_pop(L, 1);
      }
      return out;
    }
    return null;
  };
  const push = (v) => {
    if (v === undefined || v === null) lua.lua_pushnil(L);
    else if (typeof v === "number") lua.lua_pushnumber(L, v);
    else if (typeof v === "boolean") lua.lua_pushboolean(L, v);
    else lua.lua_pushstring(L, to_luastring(String(v)));
    return 1;
  };
  const def = (name, fn) => {
    lua.lua_pushjsfunction(L, (Ls) => {
      const n = lua.lua_gettop(Ls);
      const a = [];
      for (let i = 1; i <= n; i++) a.push(arg(i));
      try {
        const r = fn(...a);
        return r === undefined ? 0 : push(r);
      } catch (e) {
        log("error", `${name}: ${e.message || e}`);
        return 0;
      }
    });
    lua.lua_setglobal(L, to_luastring(name));
  };
  const setVar = (name, v) => {
    push(v);
    lua.lua_setglobal(L, to_luastring(name));
  };

  function addTo(tag, front, cam = "game") {
    const o = S.objs.get(tag);
    if (!o) return log("warn", `addLuaSprite: no existe «${tag}» (créalo antes con makeLuaSprite)`);
    o.front = front;
    o.cam = o.cam === "hud" || o.cam === "other" ? o.cam : cam;
    S.order = S.order.filter((t) => t !== tag);
    S.hudOrder = S.hudOrder.filter((t) => t !== tag);
    if (o.cam === "game") S.order.push(tag);
    else S.hudOrder.push(tag);
  }
  function setCam(tag, cam) {
    const o = S.objs.get(tag);
    if (!o) return;
    o.cam = String(cam).toLowerCase().includes("hud") || String(cam).toLowerCase().includes("other") ? "hud" : "game";
    const was = S.order.includes(tag) || S.hudOrder.includes(tag);
    if (was) addTo(tag, o.front);
  }

  // Sprites
  def("makeLuaSprite", (tag, image, x = 0, y = 0) => {
    const o = newObj(tag, { x, y });
    if (image) {
      const e = loadImage(image);
      o.src = e;
      o.w = 300;
      o.h = 200;
    }
    S.objs.set(tag, o);
  });
  def("makeAnimatedLuaSprite", (tag, image, x = 0, y = 0) => {
    const e = loadImage(image);
    const o = newObj(tag, { x, y, src: e, w: 300, h: 300 });
    S.objs.set(tag, o);
    if (!e.frames) loadXml(image, e);
  });
  const addAnim = (tag, name, prefix, fps = 24, loop = true, indices = null) => {
    const o = S.objs.get(tag);
    if (!o) return;
    o.anims[name] = { prefix: String(prefix), fps: fps || 24, loop: loop !== false, indices };
    if (!o.anim) o.anim = name;
  };
  def("addAnimationByPrefix", (tag, name, prefix, fps, loop) => addAnim(tag, name, prefix, fps, loop));
  def("addAnimationByIndices", (tag, name, prefix, ind, fps, loop) => addAnim(tag, name, prefix, fps, loop ?? false, String(ind || "").split(",").map((n) => +n.trim()).filter((n) => !isNaN(n))));
  def("addAnimationByIndicesLoop", (tag, name, prefix, ind, fps) => addAnim(tag, name, prefix, fps, true, String(ind || "").split(",").map((n) => +n.trim())));
  const play = (tag, name) => {
    const o = S.objs.get(tag);
    if (!o) return;
    o.anim = name;
    o.frame = 0;
    o.animT = 0;
    if (o.ghost) o.flashT = 0.25;
  };
  def("playAnim", (tag, name) => play(tag, name));
  def("objectPlayAnimation", (tag, name) => play(tag, name));
  def("characterPlayAnim", (tag, name) => play(tag, name));
  def("makeGraphic", (tag, w = 100, h = 100, color = "FFFFFF") => {
    const o = S.objs.get(tag) || newObj(tag);
    o.src = null;
    o.fill = hexColor(color);
    o.w = w;
    o.h = h;
    S.objs.set(tag, o);
  });
  def("addLuaSprite", (tag, front = false) => addTo(tag, Boolean(front)));
  def("addLuaText", (tag) => addTo(tag, true, "hud"));
  def("removeLuaSprite", (tag) => {
    S.order = S.order.filter((t) => t !== tag);
    S.hudOrder = S.hudOrder.filter((t) => t !== tag);
  });
  def("removeLuaText", (tag) => {
    S.hudOrder = S.hudOrder.filter((t) => t !== tag);
    S.order = S.order.filter((t) => t !== tag);
  });
  def("luaSpriteExists", (tag) => S.objs.has(tag));
  def("luaTextExists", (tag) => S.objs.has(tag));
  def("scaleObject", (tag, x = 1, y) => {
    const o = S.objs.get(tag);
    if (!o) return;
    o.scaleX = x;
    o.scaleY = y ?? x;
    o.hb = true;
  });
  def("setGraphicSize", (tag, w = 0, h = 0) => {
    const o = S.objs.get(tag);
    if (!o) return;
    const bw = o.src?.img?.width || o.w || 1;
    const bh = o.src?.img?.height || o.h || 1;
    o.scaleX = w / bw;
    o.scaleY = h ? h / bh : o.scaleX;
    o.fitW = w;
    o.fitH = h;
  });
  def("updateHitbox", (tag) => {
    const o = S.objs.get(tag);
    if (o) o.hb = true;
  });
  def("setScrollFactor", (tag, x = 1, y) => {
    const o = S.objs.get(tag);
    if (!o) return;
    o.sfX = x;
    o.sfY = y ?? x;
  });
  def("screenCenter", (tag, axis = "xy") => {
    const o = S.objs.get(tag);
    if (!o) return;
    if (o.text != null && !o.width) {
      // El ancho de un texto depende de lo que dice
      ctx.save();
      ctx.font = `bold ${o.size}px "VCR OSD Mono", monospace`;
      o.w = Math.max(...String(o.text).split("\n").map((l) => ctx.measureText(l).width));
      o.h = String(o.text).split("\n").length * o.size * 1.15;
      ctx.restore();
    }
    const w = (o.text != null ? o.w : o.src?.img?.width || o.w) * Math.abs(o.text != null ? 1 : o.scaleX);
    const h = (o.text != null ? o.h : o.src?.img?.height || o.h) * Math.abs(o.text != null ? 1 : o.scaleY);
    const a = String(axis).toLowerCase();
    if (a.includes("x")) o.x = (W - w) / 2;
    if (a.includes("y")) o.y = (H - h) / 2;
  });
  def("setObjectCamera", (tag, cam = "game") => setCam(tag, cam));
  def("setObjectOrder", (tag, pos = 0) => {
    const list = S.order.includes(tag) ? S.order : S.hudOrder;
    const i = list.indexOf(tag);
    if (i >= 0) list.splice(i, 1);
    list.splice(Math.max(0, Math.min(list.length, pos)), 0, tag);
  });
  def("getObjectOrder", (tag) => Math.max(S.order.indexOf(tag), S.hudOrder.indexOf(tag)));
  def("setBlendMode", (tag, mode) => {
    const o = S.objs.get(tag);
    const m = { add: "lighter", multiply: "multiply", screen: "screen", overlay: "overlay", darken: "darken", lighten: "lighten", difference: "difference" };
    if (o) o.blend = m[String(mode).toLowerCase()] || null;
  });
  def("setProperty", (path, v) => setProp(String(path), v));
  def("getProperty", (path) => getProp(String(path)));
  def("setPropertyFromClass", (cls, path, v) => {
    if (/downScroll/i.test(path)) S.downscroll = Boolean(v);
    else S.unknown.add(`setPropertyFromClass('${cls}', '${path}')`);
  });
  def("getPropertyFromClass", (cls, path) => {
    if (/downScroll/i.test(path)) return S.downscroll;
    if (/middleScroll|lowQuality|flashing|shaders/i.test(path)) return /flashing|shaders/i.test(path);
    if (/FlxG/.test(cls) && /width/.test(path)) return W;
    if (/FlxG/.test(cls) && /height/.test(path)) return H;
    S.unknown.add(`getPropertyFromClass('${cls}', '${path}')`);
    return null;
  });
  def("setPropertyFromGroup", (group, i, prop, v) => {
    if (/strum/i.test(group)) {
      const idx = /player/i.test(group) ? 4 + i : i;
      if (S.strums[idx]) S.strums[idx][prop] = v;
    }
  });
  def("getPropertyFromGroup", (group, i, prop) => {
    if (/strum/i.test(group)) {
      const idx = /player/i.test(group) ? 4 + i : i;
      return S.strums[idx]?.[prop];
    }
    return null;
  });

  // Texto
  def("makeLuaText", (tag, text = "", width = 0, x = 0, y = 0) => {
    S.objs.set(tag, newObj(tag, { text: String(text), width, x, y, size: 16, cam: "hud", w: width || 200, h: 20 }));
  });
  def("setTextString", (tag, text) => {
    const o = S.objs.get(tag);
    if (o) o.text = String(text);
  });
  def("setTextSize", (tag, size) => {
    const o = S.objs.get(tag);
    if (o) o.size = size;
  });
  def("setTextColor", (tag, c) => {
    const o = S.objs.get(tag);
    if (o) o.textColor = hexColor(c);
  });
  def("setTextBorder", (tag, size, c) => {
    const o = S.objs.get(tag);
    if (o) {
      o.border = size;
      o.borderColor = hexColor(c, "#000000");
    }
  });
  def("setTextAlignment", (tag, a) => {
    const o = S.objs.get(tag);
    if (o) o.align = String(a).toLowerCase();
  });
  def("setTextFont", () => {});
  def("getTextString", (tag) => S.objs.get(tag)?.text ?? "");

  // Tweens
  const tw = (name, tag, key, v, d, e) => tween(name, objTarget(tag), { [key]: v }, d, e);
  def("doTweenX", (n, tag, v, d, e) => tw(n, tag, "x", v, d, e));
  def("doTweenY", (n, tag, v, d, e) => tw(n, tag, "y", v, d, e));
  def("doTweenAlpha", (n, tag, v, d, e) => tw(n, tag, "alpha", v, d, e));
  def("doTweenAngle", (n, tag, v, d, e) => tw(n, tag, "angle", v, d, e));
  def("doTweenZoom", (n, tag, v, d, e) => tween(n, /hud/i.test(tag) ? camProxy(S.hud) : camProxy(S.cam), { zoom: v }, d, e));
  def("doTweenColor", (n, tag, c, d) => {
    const o = S.objs.get(tag);
    if (o) o.color = hexColor(c);
    S.timers.push({ tag: "__tween:" + n, time: d, loops: 1, left: 1, acc: 0, tween: n });
  });
  def("startTween", (n, tag, props, d, o2) => tween(n, objTarget(tag), props || {}, d, o2?.ease));
  def("cancelTween", (n) => (S.tweens = S.tweens.filter((t) => t.name !== n)));
  const ntw = (key) => (n, i, v, d, e) => tween(n, strumTarget(i), { [key]: v }, d, e);
  def("noteTweenX", ntw("x"));
  def("noteTweenY", ntw("y"));
  def("noteTweenAlpha", ntw("alpha"));
  def("noteTweenAngle", ntw("angle"));
  def("runTimer", (tag, time = 1, loops = 1) => {
    S.timers = S.timers.filter((t) => t.tag !== tag);
    S.timers.push({ tag, time: Math.max(0.0001, time), loops, left: loops || Infinity, acc: 0 });
  });
  def("cancelTimer", (tag) => (S.timers = S.timers.filter((t) => t.tag !== tag)));

  // Cámara y efectos
  const camOf = (c) => (/hud|other/i.test(c || "") ? S.hud : S.cam);
  def("cameraFlash", (cam, color = "FFFFFF", dur = 1) => (camOf(cam).flash = { color: hexColor(color), dur: Math.max(0.01, dur), t: 0 }));
  def("cameraShake", (cam, i = 0.05, dur = 0.5) => (camOf(cam).shake = { i, dur, t: 0 }));
  def("cameraFade", (cam, color = "000000", dur = 1) => (S.cam.fade = { color: hexColor(color), dur, t: 0 }));
  def("cameraSetTarget", (who) => {
    const m = mid(/dad|opponent/i.test(who) ? "dad" : "boyfriend");
    S.cam.x = m[0];
    S.cam.y = m[1] - 50;
  });
  def("setCameraScroll", (x, y) => {
    S.cam.x = x + W / 2;
    S.cam.y = y + H / 2;
  });
  def("triggerEvent", (name, v1, v2) => {
    if (/add camera zoom/i.test(name)) {
      S.cam.zoom += Number(v1) || 0.015;
      S.hud.zoom += Number(v2) || 0.03;
    } else if (/camera follow pos/i.test(name)) {
      if (v1 !== "") S.cam.x = Number(v1);
      if (v2 !== "") S.cam.y = Number(v2);
    } else if (/screen shake/i.test(name)) S.cam.shake = { i: 0.01, dur: 0.3, t: 0 };
    else log("info", `Evento «${name}» (${v1}, ${v2})`);
    call("onEvent", name, v1 ?? "", v2 ?? "");
  });

  // Juego
  def("characterDance", (tag) => play(tag, "idle"));
  def("setHealth", (v) => (S.health = Math.max(0, Math.min(2, v))));
  def("getHealth", () => S.health);
  def("addHealth", (v) => (S.health = Math.max(0, Math.min(2, S.health + v))));
  def("setHealthBarColors", (a, b) => {
    S.hbA = hexColor(a, "#ff0000");
    S.hbB = hexColor(b, "#66ff33");
  });
  def("setTimeBarColors", () => {});
  def("setScore", (v) => (S.score = v));
  def("addScore", (v) => (S.score += v));
  def("setMisses", (v) => (S.misses = v));
  def("getMidpointX", (tag) => mid(tag)[0]);
  def("getMidpointY", (tag) => mid(tag)[1]);
  def("getRandomInt", (a = 0, b = 1) => Math.floor(a + Math.random() * (b - a + 1)));
  def("getRandomFloat", (a = 0, b = 1) => a + Math.random() * (b - a));
  def("getRandomBool", (c = 50) => Math.random() * 100 < c);
  def("getSongPosition", () => S.songPos);
  def("keyJustPressed", () => false);
  def("keyPressed", () => false);
  def("mouseClicked", () => false);
  def("debugPrint", (...a) => log("print", a.map((x) => (x == null ? "nil" : typeof x === "object" ? JSON.stringify(x) : String(x))).join(" ")));
  def("playSound", (s) => log("info", `Sonaría sounds/${s}.ogg`));
  def("playMusic", (s) => log("info", `Sonaría music/${s}.ogg`));
  def("precacheImage", (n) => void loadImage(n));
  def("precacheSound", () => {});
  def("addCharacterToList", () => {});
  def("startVideo", (v) => log("info", `Aquí se vería el video videos/${v}.mp4`));
  def("startDialogue", (d) => log("info", `Aquí saldría el diálogo ${d}`));
  def("startCountdown", () => {});
  def("endSong", () => log("info", "Aquí terminaría la canción"));
  def("close", () => log("info", "El script se cerró con close()"));
  def("setOnLuas", (k, v) => setVar(k, v));
  def("setOnScripts", (k, v) => setVar(k, v));
  def("callOnLuas", (f) => call(f));
  def("runHaxeCode", () => S.unknown.add("runHaxeCode (Haxe no se simula)"));
  def("addHaxeLibrary", () => {});
  def("checkFileExists", () => true);
  def("initLuaShader", (s) => S.unknown.add(`shader ${s}`));
  def("setSpriteShader", () => {});
  def("setShaderFloat", () => {});
  def("__fvUnknown", (name) => S.unknown.add(String(name)));

  // Variables del juego
  const vars = {
    screenWidth: W, screenHeight: H, curBeat: 0, curStep: 0, curSection: 0, bpm: S.bpm, crochet: 60000 / S.bpm, stepCrochet: 15000 / S.bpm,
    songName: "Mi Cancion", downscroll: false, middlescroll: false, lowQuality: false, shadersEnabled: true, flashingLights: true,
    defaultCamZoom: S.cam.def, isStoryMode: false, difficultyName: "Hard", framerate: 60, songLength: 120000,
    defaultBoyfriendX: chars.boyfriend[0], defaultBoyfriendY: chars.boyfriend[1], defaultOpponentX: chars.dad[0], defaultOpponentY: chars.dad[1],
    defaultGirlfriendX: chars.gf?.[0] || 400, defaultGirlfriendY: chars.gf?.[1] || 130,
    Function_Continue: 0, Function_Stop: 1, Function_StopLua: 2, buildTarget: "android", version: "1.0.4", mustHitSection: false,
  };
  for (const [k, v] of Object.entries(vars)) setVar(k, v);
  // Lo que no existe: se anota y no truena.
  lauxlib.luaL_dostring(
    L,
    to_luastring(
      "setmetatable(_G, {__index = function(t, k) if type(k) == 'string' and k:sub(1,2) ~= '__' then return function(...) __fvUnknown(k) return nil end end end})"
    )
  );

  function callLua(name, ...args) {
    lua.lua_getglobal(L, to_luastring(name));
    if (lua.lua_type(L, -1) !== lua.LUA_TFUNCTION) {
      lua.lua_pop(L, 1);
      return;
    }
    // ¿Es de verdad del script o el comodín de "no existe"?
    for (const a of args) push(a);
    if (lua.lua_pcall(L, args.length, 1, 0) !== 0) {
      log("error", lua.lua_tojsstring(L, -1).replace(/^\[string "[^"]*"\]:/, "línea "));
    }
    lua.lua_pop(L, 1);
  }
  // Lee la tabla de globales sin pasar por el comodín de "no existe".
  const has = (name) => {
    lua.lua_rawgeti(L, lua.LUA_REGISTRYINDEX, lua.LUA_RIDX_GLOBALS);
    lua.lua_pushstring(L, to_luastring(name));
    lua.lua_rawget(L, -2);
    const ok = lua.lua_type(L, -1) === lua.LUA_TFUNCTION;
    lua.lua_pop(L, 2);
    return ok;
  };
  const call = (name, ...a) => has(name) && callLua(name, ...a);

  // Cargar el script
  if (lauxlib.luaL_loadbuffer(L, to_luastring(opts.code), null, to_luastring("script")) !== 0) {
    log("error", "No se pudo leer el script: " + lua.lua_tojsstring(L, -1).replace(/^\[string "[^"]*"\]:/, "línea "));
    return { start() {}, pause() {}, destroy() {}, state: S, broken: true };
  }
  if (lua.lua_pcall(L, 0, 0, 0) !== 0) log("error", lua.lua_tojsstring(L, -1).replace(/^\[string "[^"]*"\]:/, "línea "));
  call("onCreate");
  call("onCreatePost");

  // ---------- Dibujo ----------
  function frameOf(o) {
    const e = o.src;
    if (!e?.frames?.length || !o.anim || !o.anims[o.anim]) return null;
    const a = o.anims[o.anim];
    if (!a.list) {
      let list = e.frames.filter((f) => f.name.startsWith(a.prefix));
      list.sort((x, y) => (x.name < y.name ? -1 : 1));
      if (a.indices?.length) list = a.indices.map((i) => list[i]).filter(Boolean);
      a.list = list;
      if (!list.length) log("warn", `En el XML no hay frames que empiecen con «${a.prefix}»`);
    }
    if (!a.list.length) return null;
    const i = a.loop ? o.frame % a.list.length : Math.min(o.frame, a.list.length - 1);
    return a.list[i];
  }

  function drawObj(o) {
    if (!o.visible || o.alpha <= 0) return;
    ctx.save();
    ctx.globalAlpha *= Math.max(0, Math.min(1, o.alpha));
    if (o.blend) ctx.globalCompositeOperation = o.blend;
    if (o.text != null) {
      ctx.font = `bold ${o.size}px "VCR OSD Mono", monospace`;
      const lines = String(o.text).split("\n");
      ctx.textBaseline = "top";
      const tw0 = Math.max(...lines.map((l) => ctx.measureText(l).width));
      o.w = o.width || tw0;
      o.h = lines.length * o.size * 1.15;
      lines.forEach((l, i) => {
        const lw = ctx.measureText(l).width;
        const x = o.x + (o.align === "center" ? (o.w - lw) / 2 : o.align === "right" ? o.w - lw : 0);
        const y = o.y + i * o.size * 1.15;
        if (o.border) {
          ctx.lineWidth = o.border * 2;
          ctx.strokeStyle = o.borderColor;
          ctx.strokeText(l, x, y);
        }
        ctx.fillStyle = o.textColor;
        ctx.fillText(l, x, y);
      });
      ctx.restore();
      return;
    }
    const f = frameOf(o);
    const img = o.src?.img;
    const fw = f ? f.fw : img ? img.width : o.w;
    const fh = f ? f.fh : img ? img.height : o.h;
    o.w = fw;
    o.h = fh;
    const dw = fw * o.scaleX;
    const dh = fh * o.scaleY;
    // Sin updateHitbox, Flixel escala desde el centro.
    const ox = o.hb || o.fitW ? 0 : (fw - dw) / 2;
    const oy = o.hb || o.fitW ? 0 : (fh - dh) / 2;
    ctx.translate(o.x + ox + dw / 2, o.y + oy + dh / 2);
    if (o.angle) ctx.rotate((o.angle * Math.PI) / 180);
    if (o.flipX) ctx.scale(-1, 1);
    const x0 = -dw / 2;
    const y0 = -dh / 2;
    if (f && img) {
      ctx.drawImage(img, f.x, f.y, f.w, f.h, x0 - f.fx * o.scaleX, y0 - f.fy * o.scaleY, f.w * o.scaleX, f.h * o.scaleY);
    } else if (img) ctx.drawImage(img, x0, y0, dw, dh);
    else if (o.fill) {
      ctx.fillStyle = o.fill;
      ctx.fillRect(x0, y0, dw, dh);
    } else if (o.ghost) {
      ctx.fillStyle = o.flashT > 0 ? "rgba(255,255,255,0.35)" : o.ghost === "boyfriend" ? "rgba(49,176,209,0.28)" : o.ghost === "dad" ? "rgba(175,102,206,0.28)" : "rgba(165,0,77,0.22)";
      ctx.strokeStyle = "rgba(255,255,255,0.35)";
      ctx.lineWidth = 3;
      ctx.beginPath();
      ctx.roundRect(x0, y0, dw, dh, 40);
      ctx.fill();
      ctx.stroke();
      ctx.fillStyle = "rgba(255,255,255,0.8)";
      ctx.font = "bold 28px sans-serif";
      ctx.textAlign = "center";
      ctx.fillText(o.ghost === "boyfriend" ? "BF" : o.ghost === "dad" ? "RIVAL" : "GF", 0, 10);
    } else {
      // Imagen que no cargó: cuadro con su nombre
      ctx.fillStyle = "rgba(128,128,128,0.35)";
      ctx.fillRect(x0, y0, dw, dh);
      ctx.strokeStyle = "rgba(255,255,255,0.4)";
      ctx.setLineDash([10, 8]);
      ctx.strokeRect(x0, y0, dw, dh);
      ctx.fillStyle = "rgba(255,255,255,0.8)";
      ctx.font = "22px sans-serif";
      ctx.textAlign = "center";
      ctx.fillText(o.src?.name || o.tag, 0, 8);
    }
    if (o.color && !o.ghost) {
      ctx.globalCompositeOperation = "multiply";
      ctx.fillStyle = o.color;
      ctx.fillRect(x0, y0, dw, dh);
    }
    ctx.restore();
  }

  function applyCam(c, sx = 0, sy = 0) {
    let dx = 0;
    let dy = 0;
    if (c.shake) {
      dx = (Math.random() * 2 - 1) * c.shake.i * W;
      dy = (Math.random() * 2 - 1) * c.shake.i * H;
    }
    ctx.translate(W / 2 + dx, H / 2 + dy);
    ctx.rotate(((c.angle || 0) * Math.PI) / 180);
    ctx.scale(c.zoom, c.zoom);
    ctx.translate(-W / 2 - sx, -H / 2 - sy);
  }

  function drawCamOverlay(c) {
    if (c.flash) {
      ctx.globalAlpha = Math.max(0, 1 - c.flash.t / c.flash.dur);
      ctx.fillStyle = c.flash.color;
      ctx.fillRect(0, 0, W, H);
      ctx.globalAlpha = 1;
    }
    if (c.fade) {
      ctx.globalAlpha = Math.min(1, c.fade.t / Math.max(0.01, c.fade.dur));
      ctx.fillStyle = c.fade.color;
      ctx.fillRect(0, 0, W, H);
      ctx.globalAlpha = 1;
    }
  }

  function draw() {
    ctx.setTransform(1, 0, 0, 1, 0, 0);
    ctx.fillStyle = "#000";
    ctx.fillRect(0, 0, W, H);
    // Cámara del juego
    ctx.save();
    ctx.globalAlpha = S.cam.alpha;
    const scrollX = S.cam.x - W / 2;
    const scrollY = S.cam.y - H / 2;
    applyCam(S.cam);
    const back = S.order.filter((t) => !S.objs.get(t)?.front);
    const front = S.order.filter((t) => S.objs.get(t)?.front);
    for (const t of [...back, ...charTags, ...front]) {
      const o = S.objs.get(t);
      if (!o) continue;
      ctx.save();
      ctx.translate(-scrollX * o.sfX, -scrollY * o.sfY);
      drawObj(o);
      ctx.restore();
    }
    ctx.restore();
    ctx.save();
    drawCamOverlay(S.cam);
    ctx.restore();
    // HUD
    ctx.save();
    ctx.globalAlpha = S.hud.alpha;
    applyCam(S.hud);
    const sy = S.downscroll ? H - 150 : 0;
    S.strums.forEach((s, i) => {
      ctx.save();
      ctx.globalAlpha *= Math.max(0, Math.min(1, s.alpha));
      ctx.translate(s.x + 56, s.y + sy + 56);
      ctx.rotate((s.angle * Math.PI) / 180 + [-Math.PI / 2, Math.PI, 0, Math.PI / 2][i % 4]);
      ctx.fillStyle = ["#c24b99", "#00ffff", "#12fa05", "#f9393f"][i % 4];
      ctx.globalAlpha *= 0.55;
      ctx.beginPath();
      ctx.moveTo(-36, 0);
      ctx.lineTo(0, -36);
      ctx.lineTo(36, 0);
      ctx.lineTo(14, 0);
      ctx.lineTo(14, 34);
      ctx.lineTo(-14, 34);
      ctx.lineTo(-14, 0);
      ctx.closePath();
      ctx.fill();
      ctx.restore();
    });
    const hbY = S.downscroll ? 70 : H - 80;
    ctx.fillStyle = "#000";
    ctx.fillRect(338, hbY - 4, 604, 22);
    const split = 340 + 600 * (1 - S.health / 2);
    ctx.fillStyle = S.hbA || "#ff0000";
    ctx.fillRect(340, hbY, split - 340, 14);
    ctx.fillStyle = S.hbB || "#66ff33";
    ctx.fillRect(split, hbY, 940 - split, 14);
    ctx.fillStyle = "#fff";
    ctx.font = "18px sans-serif";
    ctx.textAlign = "center";
    ctx.fillText(`Score: ${S.score} | Misses: ${S.misses}`, W / 2, hbY + 44);
    ctx.textAlign = "left";
    for (const t of S.hudOrder) {
      const o = S.objs.get(t);
      if (o) drawObj(o);
    }
    ctx.restore();
    ctx.save();
    drawCamOverlay(S.hud);
    ctx.restore();
  }

  // ---------- Bucle ----------
  let raf = 0;
  let last = 0;
  let started = false;
  function update(dt) {
    if (S.playing) {
      if (!started) {
        started = true;
        call("onSongStart");
      }
      S.songPos += dt * 1000;
      const stepMs = 15000 / S.bpm;
      const step = Math.floor(S.songPos / stepMs);
      while (S.step < step) {
        S.step++;
        setVar("curStep", S.step);
        call("onStepHit");
        if (S.step % 4 === 0) {
          setVar("curBeat", S.step / 4);
          // Personajes bailan en cada beat (parpadeo de la silueta)
          for (const t of charTags) if (S.step % 8 === 0) S.objs.get(t).flashT = 0.12;
          call("onBeatHit");
        }
        if (S.step % 16 === 0) {
          setVar("curSection", S.step / 16);
          call("onSectionHit");
        }
      }
    }
    // Tweens
    for (const t of [...S.tweens]) {
      t.t += dt;
      const k = t.ease(Math.min(1, t.t / t.dur));
      for (const [p, v] of Object.entries(t.to)) t.target.set(p, t.from[p] + (v - t.from[p]) * k);
      if (t.t >= t.dur) {
        S.tweens = S.tweens.filter((x) => x !== t);
        call("onTweenCompleted", t.name);
      }
    }
    // Temporizadores
    for (const t of [...S.timers]) {
      t.acc += dt;
      if (t.acc >= t.time) {
        t.acc -= t.time;
        t.left--;
        if (t.tween) {
          S.timers = S.timers.filter((x) => x !== t);
          call("onTweenCompleted", t.tween);
          continue;
        }
        call("onTimerCompleted", t.tag, t.loops, Math.max(0, t.left));
        if (t.left <= 0) S.timers = S.timers.filter((x) => x !== t);
      }
    }
    // Animaciones
    for (const o of S.objs.values()) {
      if (o.flashT > 0) o.flashT -= dt;
      const a = o.anim && o.anims[o.anim];
      if (!a) continue;
      o.animT += dt;
      const fr = 1 / (a.fps || 24);
      while (o.animT >= fr) {
        o.animT -= fr;
        o.frame++;
      }
    }
    // Cámara: el zoom regresa solo (como en Psych)
    if (S.camZooming) {
      const k = Math.exp(-dt * 3.125);
      S.cam.zoom = S.cam.def + (S.cam.zoom - S.cam.def) * k;
      S.hud.zoom = 1 + (S.hud.zoom - 1) * k;
    }
    for (const c of [S.cam, S.hud]) {
      if (c.shake && (c.shake.t += dt) >= c.shake.dur) c.shake = null;
      if (c.flash && (c.flash.t += dt) >= c.flash.dur) c.flash = null;
      if (c.fade) c.fade.t += dt;
    }
    if (S.playing) {
      call("onUpdate", dt);
      call("onUpdatePost", dt);
    }
  }
  function loop(ts) {
    const dt = last ? Math.min(0.1, (ts - last) / 1000) : 0;
    last = ts;
    update(dt);
    draw();
    opts.onState?.({ step: Math.max(0, S.step), beat: Math.max(0, Math.floor(S.step / 4)), playing: S.playing, unknown: [...S.unknown] });
    raf = requestAnimationFrame(loop);
  }
  raf = requestAnimationFrame(loop);

  return {
    state: S,
    play() {
      S.playing = true;
    },
    pause() {
      S.playing = false;
    },
    setBpm(b) {
      S.bpm = Math.max(30, Math.min(400, Number(b) || 120));
      setVar("bpm", S.bpm);
      setVar("crochet", 60000 / S.bpm);
      setVar("stepCrochet", 15000 / S.bpm);
    },
    /** Salta a un paso (para ver qué pasa en el 128 sin esperar). */
    seek(step) {
      const target = Math.max(0, Math.floor(step)) * (15000 / S.bpm);
      const was = S.playing;
      S.playing = true;
      let left = (target - S.songPos) / 1000;
      while (left > 0) {
        const d = Math.min(0.05, left);
        update(d);
        left -= d;
      }
      S.playing = was;
    },
    destroy() {
      cancelAnimationFrame(raf);
    },
  };
}
