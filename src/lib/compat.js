// Revisa si un mod (según su tipo detectado) es para la base elegida.
// Siempre se deja instalar; solo se avisa.

function parseVersion(v) {
  const m = String(v || "").match(/(\d+)\.(\d+)/);
  return m ? Number(m[1]) + Number(m[2]) / 100 : null;
}

/**
 * @param {string} modKind psych | psych1 | codename | vslice | unknown
 * @param {string} engineKind psych | pslice | nova | codename | js | other
 * @param {string} baseVersion versión de la app vinculada (ej. "1.0.4")
 * @returns {{ level: "ok"|"warn"|"bad"|"unknown", text: string }}
 */
export function checkCompat(modKind, engineKind, baseVersion = "") {
  const v = parseVersion(baseVersion);
  const ok = (text) => ({ level: "ok", text });
  const warn = (text) => ({ level: "warn", text });
  const bad = (text) => ({ level: "bad", text });

  if (engineKind === "other") {
    return { level: "unknown", text: "No sé qué base es esta carpeta; revisa que sea la correcta." };
  }

  // V-Slice (el juego base) solo carga mods de Polymod (_polymod_meta.json).
  // Los de Psych, P-Slice y derivados usan pack.json y no los lee.
  if (engineKind === "vslice") {
    if (modKind === "vslice") return ok("Compatible: es un mod de V-Slice (Polymod).");
    if (modKind === "psych" || modKind === "psych1")
      return bad("Es un mod de Psych (pack.json). V-Slice solo lee mods de Polymod (_polymod_meta.json).");
    if (modKind === "codename") return bad("Es un mod de Codename Engine; V-Slice no lo puede leer.");
    return { level: "unknown", text: "No trae _polymod_meta.json: V-Slice probablemente no lo cargue." };
  }

  switch (modKind) {
    case "psych":
      if (engineKind === "codename") return bad("Es un mod de Psych; Codename no lee scripts .lua ni charts de Psych.");
      if (engineKind === "psych" && v !== null && v >= 1)
        return warn("Mod de Psych 0.6/0.7: casi siempre funciona en Psych 1.0, pero algunos scripts Lua viejos pueden fallar.");
      if (engineKind === "pslice")
        return warn("P-Slice usa Psych 1.0 por dentro: la mayoría funciona, algunos scripts viejos pueden fallar.");
      return ok("Compatible con esta base.");

    case "psych1":
      if (engineKind === "codename") return bad("Es un mod de Psych 1.0; Codename no lo puede leer.");
      if (engineKind === "psych" && v !== null && v < 1)
        return bad(`Este mod usa charts de Psych 1.0 y tu Psych es ${baseVersion}. Probablemente no cargue.`);
      if (engineKind === "nova" || engineKind === "js")
        return warn("Mod de Psych 1.0: según la versión de esta base, algunos charts o scripts pueden fallar.");
      return ok("Compatible con esta base.");

    case "codename":
      if (engineKind === "codename") return ok("Compatible: es un mod de Codename Engine.");
      return bad("Este mod está hecho para Codename Engine y no funcionará en esta base.");

    case "vslice":
      if (engineKind === "pslice")
        return warn("Es un mod de V-Slice (Polymod). P-Slice puede cargar parte, pero lo normal es usarlo en V-Slice.");
      return bad("Es un mod de V-Slice (Polymod); va en el juego base, no en esta base.");

    default:
      return { level: "unknown", text: "No pude identificar el tipo de mod. Se puede instalar, pero revisa que sea para esta base." };
  }
}

export const levelIcon = { ok: "check", warn: "alert", bad: "close", unknown: "info" };

const NAMES = {
  psych: "Psych Engine",
  pslice: "P-Slice",
  nova: "NovaFlare",
  codename: "Codename",
  js: "JS Engine",
  vslice: "V-Slice",
};

/** Motores compatibles guardados en .funkvault.json (los viejos solo tenían `engine`). */
export function metaEngines(meta) {
  if (!meta) return [];
  const list = Array.isArray(meta.engines) ? meta.engines.filter(Boolean) : [];
  // Las versiones viejas guardaban `engine` al instalar (automático): solo cuenta si alguien lo eligió.
  const chosen = list.length || meta.edited || meta.fromCreator;
  if (!chosen) return [];
  if (meta.engine && !list.includes(meta.engine)) list.unshift(meta.engine);
  return list;
}

/**
 * Compatibilidad según lo que marcó el porter (motor principal + otros compatibles).
 * Devuelve null si el mod no tiene motores marcados.
 */
export function metaCompat(meta, engineKind) {
  const list = metaEngines(meta);
  if (!list.length) return null;
  const main = meta.engine || list[0];
  const mainName = NAMES[main] || main;
  if (engineKind === "other") return { level: "unknown", text: `Hecho para ${mainName}`, main };
  if (engineKind === main) return { level: "ok", text: `Motor principal: ${mainName}`, main };
  if (list.includes(engineKind)) return { level: "ok", text: `Compatible (principal: ${mainName})`, main };
  return {
    level: "bad",
    text: `No es compatible con ${NAMES[engineKind] || engineKind}: es para ${list.map((k) => NAMES[k] || k).join(", ")}`,
    main,
  };
}

/** Motores sugeridos según el tipo detectado (el primero es el principal). */
export function suggestedEngines(kind) {
  return (
    {
      psych: ["psych", "nova", "js"],
      psych1: ["psych", "pslice"],
      codename: ["codename"],
      vslice: ["vslice"],
    }[kind] || []
  );
}

export { NAMES as engineNames };
