//! Analiza la lista de archivos de un comprimido para encontrar los mods
//! que trae y adivinar para qué motor son. No depende de Tauri ni de zip,
//! así se puede probar por separado.

use serde::Serialize;

/// Carpetas típicas dentro de un mod (Psych, Codename, V-Slice...).
pub const MOD_DIRS: &[&str] = &[
    "data",
    "songs",
    "images",
    "weeks",
    "characters",
    "stages",
    "scripts",
    "music",
    "sounds",
    "shaders",
    "videos",
    "custom_events",
    "custom_notetypes",
    "achievements",
    "portraits",
    "fonts",
];

/// Archivos que por sí solos indican la raíz de un mod.
pub const MARKER_FILES: &[&str] = &["pack.json", "_polymod_meta.json"];

#[derive(Serialize, Debug, Clone)]
pub struct Candidate {
    /// Nombre de carpeta con el que se instalará.
    pub name: String,
    /// Prefijo dentro del comprimido ("" = raíz).
    pub prefix: String,
    /// psych | psych1 | codename | vslice | unknown
    pub kind: String,
    /// Versión de FNF/API si el mod la declara (V-Slice).
    pub api_version: Option<String>,
    /// Nombre bonito (pack.json / _polymod_meta.json).
    pub title: Option<String>,
    pub signals: Vec<String>,
    pub files: usize,
    pub size: u64,
    /// Compatibilidad que dejó el porter dentro del mod (.funkvault.json).
    pub meta: Option<serde_json::Value>,
}

pub struct Entry {
    pub name: String,
    pub size: u64,
    pub is_dir: bool,
}

/// Limpia una ruta del comprimido: barras normales y sin "./" ni "/" al inicio.
pub fn normalize(name: &str) -> String {
    let mut n = name.replace('\\', "/");
    while let Some(rest) = n.strip_prefix("./") {
        n = rest.to_string();
    }
    n.trim_start_matches('/').to_string()
}

fn is_junk(path: &str) -> bool {
    path.starts_with("__MACOSX/")
        || path.contains("/__MACOSX/")
        || path.rsplit('/').next().map(|b| b == ".DS_Store" || b == "Thumbs.db").unwrap_or(false)
}

fn last_segment(prefix: &str) -> &str {
    prefix.trim_end_matches('/').rsplit('/').next().unwrap_or("")
}

/// Devuelve (candidatos, es_juego_completo, avisos).
pub fn analyze(
    entries: &[Entry],
    archive_stem: &str,
    read_text: &mut dyn FnMut(&str) -> Option<String>,
) -> (Vec<Candidate>, bool, Vec<String>) {
    let files: Vec<(String, u64)> = entries
        .iter()
        .filter(|e| !e.is_dir)
        .map(|e| (normalize(&e.name), e.size))
        .filter(|(n, _)| !n.is_empty() && !n.ends_with('/') && !is_junk(n))
        .collect();

    let mut warnings = Vec::new();

    let full_game = files.iter().any(|(n, _)| {
        let l = n.to_lowercase();
        l.ends_with(".apk")
            || l.ends_with(".exe")
            || l.ends_with(".dll")
            || l.ends_with(".ndll")
            || l.ends_with(".so")
            || l.contains("manifest/default.json")
    });

    // 1. Prefijos que contienen carpetas o archivos de mod.
    let mut raw: Vec<String> = Vec::new();
    for (path, _) in &files {
        let parts: Vec<&str> = path.split('/').collect();
        for i in 0..parts.len() {
            let child = parts[i].to_lowercase();
            let is_last = i == parts.len() - 1;
            let hit = (!is_last && MOD_DIRS.contains(&child.as_str()))
                || (is_last && MARKER_FILES.contains(&child.as_str()));
            if hit {
                let prefix = if i == 0 {
                    String::new()
                } else {
                    format!("{}/", parts[..i].join("/"))
                };
                if !raw.contains(&prefix) {
                    raw.push(prefix);
                }
            }
        }
    }

    // 2. Quitamos carpetas que no son mods: "mods/", "assets/", "images/"...
    raw.retain(|p| {
        let last = last_segment(p).to_lowercase();
        if p.is_empty() {
            return true;
        }
        if last == "mods" || last == "addons" || MOD_DIRS.contains(&last.as_str()) {
            return false;
        }
        if full_game && (last == "assets" || p.to_lowercase().contains("assets/")) {
            return false;
        }
        true
    });

    // 3. Nos quedamos con los más externos (un mod no está dentro de otro).
    let mut cands: Vec<String> = raw
        .iter()
        .filter(|p| !raw.iter().any(|q| q != *p && p.starts_with(q.as_str())))
        .cloned()
        .collect();
    cands.sort();

    // 4. Si no encontramos estructura, ofrecemos instalar todo como una carpeta.
    if cands.is_empty() && !files.is_empty() {
        if full_game {
            warnings.push(
                "Parece un juego completo (trae .apk, .exe o archivos del motor), no un mod suelto."
                    .to_string(),
            );
        }
        warnings.push(
            "No encontré la estructura normal de un mod (data/, songs/, images/…). Se puede instalar igual como carpeta."
                .to_string(),
        );
        let first = files[0].0.split('/').next().unwrap_or("").to_string();
        let single_top = files.iter().all(|(n, _)| n.starts_with(&format!("{first}/")));
        cands.push(if single_top { format!("{first}/") } else { String::new() });
    }

    let result = cands
        .into_iter()
        .map(|prefix| describe(&prefix, &files, archive_stem, read_text))
        .collect();

    (result, full_game, warnings)
}

fn describe(
    prefix: &str,
    files: &[(String, u64)],
    archive_stem: &str,
    read_text: &mut dyn FnMut(&str) -> Option<String>,
) -> Candidate {
    let inside: Vec<(&str, u64)> = files
        .iter()
        .filter(|(n, _)| n.starts_with(prefix))
        .map(|(n, s)| (&n[prefix.len()..], *s))
        .collect();

    let mut psych = 0usize;
    let mut codename = 0usize;
    let mut lua = 0usize;
    let mut hx = 0usize;
    let mut xml_chars = 0usize;
    let mut has_pack = false;
    let mut polymod = false;
    let mut charts: Vec<String> = Vec::new();

    for (rel, size) in &inside {
        let l = rel.to_lowercase();
        let depth = l.matches('/').count();
        if l == "pack.json" {
            has_pack = true;
            psych += 3;
        }
        if l == "_polymod_meta.json" {
            polymod = true;
        }
        if l.ends_with(".lua") {
            lua += 1;
        }
        if l.ends_with(".hx") || l.ends_with(".hscript") || l.ends_with(".hxs") {
            hx += 1;
        }
        if (l.starts_with("data/characters/") || l.starts_with("data/stages/")) && l.ends_with(".xml") {
            xml_chars += 1;
            codename += 2;
        }
        if l.starts_with("songs/") && l.contains("/charts/") {
            codename += 2;
        }
        if l == "data/global.hx" || l.starts_with("data/states/") || l.starts_with("data/config/") {
            codename += 2;
        }
        if (l.starts_with("weeks/") || l.starts_with("characters/") || l.starts_with("stages/"))
            && l.ends_with(".json")
        {
            psych += 1;
        }
        if l.starts_with("custom_events/") || l.starts_with("custom_notetypes/") {
            psych += 1;
        }
        if l.starts_with("data/") && l.ends_with(".json") && depth == 2 && *size < 3_000_000 {
            psych += 1;
            if charts.len() < 6 {
                charts.push(format!("{prefix}{rel}"));
            }
        }
    }
    psych += lua.min(5);

    let mut signals = Vec::new();
    let mut title = None;
    let mut api_version = None;

    if has_pack {
        signals.push("Trae pack.json (formato de Psych Engine)".to_string());
        if let Some(text) = read_text(&format!("{prefix}pack.json")) {
            title = crate::util::json_string_field(&text, "name").filter(|s| !s.trim().is_empty());
        }
    }
    if polymod {
        if let Some(text) = read_text(&format!("{prefix}_polymod_meta.json")) {
            title = crate::util::json_string_field(&text, "title").or(title);
            api_version = crate::util::json_string_field(&text, "api_version");
        }
        signals.push(match &api_version {
            Some(v) => format!("Trae _polymod_meta.json (V-Slice), API {v}"),
            None => "Trae _polymod_meta.json (V-Slice)".to_string(),
        });
    }
    if lua > 0 {
        signals.push(format!("{lua} script(s) .lua (Psych y derivados)"));
    }
    if hx > 0 {
        signals.push(format!("{hx} script(s) HScript (.hx)"));
    }
    if xml_chars > 0 {
        signals.push(format!("{xml_chars} personaje(s)/escenario(s) en XML (Codename)"));
    }

    let mut v1 = false;
    for chart in &charts {
        if let Some(text) = read_text(chart) {
            if text.contains("psych_v1") {
                v1 = true;
                break;
            }
        }
    }
    if v1 {
        signals.push("Charts en formato Psych 1.0 (psych_v1)".to_string());
    } else if !charts.is_empty() {
        signals.push("Charts en formato antiguo (Psych 0.6/0.7)".to_string());
    }

    let kind = if polymod {
        "vslice"
    } else if codename >= 2 && codename > psych {
        "codename"
    } else if psych >= 1 {
        if v1 { "psych1" } else { "psych" }
    } else if codename >= 1 {
        "codename"
    } else {
        "unknown"
    };

    let name = if prefix.is_empty() {
        archive_stem.to_string()
    } else {
        last_segment(prefix).to_string()
    };

    let meta = if inside.iter().any(|(n, _)| *n == format!("{prefix}.funkvault.json")) {
        read_text(&format!("{prefix}.funkvault.json")).and_then(|t| serde_json::from_str(&t).ok())
    } else {
        None
    };
    if meta.is_some() {
        signals.push("Trae la compatibilidad marcada por su porter (.funkvault.json)".to_string());
    }
    Candidate {
        name,
        prefix: prefix.to_string(),
        kind: kind.to_string(),
        api_version,
        title,
        signals,
        files: inside.len(),
        size: inside.iter().map(|(_, s)| s).sum(),
        meta,
    }
}

/// Convierte la ruta de un archivo dentro del comprimido en una ruta segura
/// relativa a la carpeta de destino. Devuelve None si hay que saltarlo.
pub fn relative_target(name: &str, prefix: &str) -> Option<Vec<String>> {
    let n = normalize(name);
    if is_junk(&n) {
        return None;
    }
    let rel = n.strip_prefix(prefix)?;
    let parts: Vec<String> = rel
        .split('/')
        .filter(|p| !p.is_empty() && *p != ".")
        .map(|p| p.to_string())
        .collect();
    if parts.is_empty() || parts.iter().any(|p| p == "..") {
        return None;
    }
    Some(parts)
}
