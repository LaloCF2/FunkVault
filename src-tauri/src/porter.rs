//! Herramientas para porters (Modo creador):
//! - Revisor de mayúsculas/minúsculas: lo que pide el mod vs. cómo se llama el archivo.
//! - Detector de cosas de PC: comandos, teclado/mouse, ventanas, shaders y videos que fallan en móvil.
//! - Archivos sin usar: imágenes, audios y videos que nada parece cargar.
//! - Comprimir audio .ogg (opcional, feature "ogg").
//! - Registros de crasheo del motor y revisión de rutas.

use crate::{files, logs, util};
use serde::Serialize;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use tauri::{AppHandle, Emitter, Runtime};

const TEXT_EXT: &[&str] = &["lua", "hx", "hxs", "hxc", "hscript", "json", "xml", "txt", "frag", "vert", "glsl"];

/// Todos los archivos del mod: ruta relativa (con "/") → (ruta, tamaño).
fn walk(dir: &Path) -> BTreeMap<String, (PathBuf, u64)> {
    let mut out = BTreeMap::new();
    let mut stack = vec![(dir.to_path_buf(), String::new())];
    while let Some((p, rel)) = stack.pop() {
        let Ok(rd) = fs::read_dir(&p) else { continue };
        for e in rd.flatten() {
            let name = e.file_name().to_string_lossy().to_string();
            if name == crate::engines::META_FILE {
                continue;
            }
            let r = if rel.is_empty() { name.clone() } else { format!("{rel}/{name}") };
            let Ok(ft) = e.file_type() else { continue };
            if ft.is_dir() {
                stack.push((e.path(), r));
            } else if ft.is_file() {
                out.insert(r, (e.path(), e.metadata().map(|m| m.len()).unwrap_or(0)));
            }
            if out.len() > 60_000 {
                return out;
            }
        }
    }
    out
}

fn ext_of(rel: &str) -> String {
    rel.rsplit('/').next().and_then(|n| n.rsplit_once('.')).map(|(_, e)| e.to_lowercase()).unwrap_or_default()
}

fn is_text(rel: &str) -> bool {
    TEXT_EXT.contains(&ext_of(rel).as_str())
}

/// Un texto entre comillas dentro de un archivo.
struct Lit {
    file: String,
    line: usize,
    text: String,
}

/// Saca los textos entre comillas ('…', "…" y [[…]] no) de un archivo.
fn literals(text: &str, file: &str, out: &mut Vec<Lit>) {
    let mut line = 1;
    let mut chars = text.chars().peekable();
    let mut in_line_comment = false;
    let mut prev = '\0';
    while let Some(c) = chars.next() {
        if c == '\n' {
            line += 1;
            in_line_comment = false;
            prev = c;
            continue;
        }
        if in_line_comment {
            continue;
        }
        // Comentarios de Lua (--) y de Haxe (//) no cuentan.
        if (c == '-' && prev == '-') || (c == '/' && prev == '/' && !file.ends_with(".json") && !file.ends_with(".xml")) {
            in_line_comment = true;
            prev = c;
            continue;
        }
        if c == '"' || c == '\'' {
            let q = c;
            let mut s = String::new();
            let mut ok = false;
            while let Some(&d) = chars.peek() {
                chars.next();
                if d == '\\' {
                    if let Some(&e) = chars.peek() {
                        chars.next();
                        s.push(if e == '\\' { '\\' } else { e });
                    }
                    continue;
                }
                if d == q {
                    ok = true;
                    break;
                }
                if d == '\n' {
                    line += 1;
                    break;
                }
                s.push(d);
                if s.len() > 200 {
                    break;
                }
            }
            if ok && !s.is_empty() && s.len() <= 200 {
                out.push(Lit { file: file.to_string(), line, text: s });
            }
            prev = q;
            continue;
        }
        prev = c;
    }
}

/// ¿Parece una ruta o nombre de archivo (y no una frase)?
fn path_like(s: &str) -> bool {
    let t = s.trim();
    if t.len() < 2 || t.len() > 150 || !t.chars().any(|c| c.is_alphabetic()) {
        return false;
    }
    if t.split_whitespace().count() > 3 {
        return false;
    }
    t.chars().all(|c| c.is_alphanumeric() || " _-./()'!&+,\\".contains(c))
}

fn norm_ref(s: &str) -> String {
    let mut t = s.trim().replace('\\', "/");
    while let Some(r) = t.strip_prefix("./") {
        t = r.to_string();
    }
    // "assets/shared/images/x.png" o "shared:assets/..." → como dentro del mod.
    if let Some((_, r)) = t.split_once(':') {
        if !r.is_empty() && !r.contains(':') {
            t = r.to_string();
        }
    }
    for p in ["assets/shared/", "assets/preload/", "assets/week_assets/", "assets/"] {
        if let Some(r) = t.strip_prefix(p) {
            t = r.to_string();
            break;
        }
    }
    t.trim_start_matches('/').to_string()
}

/// Archivos que podría pedir un texto (como lo hacen los Paths de Psych).
fn candidates(lit: &str, from_file: &str) -> Vec<String> {
    let r = norm_ref(lit);
    if r.is_empty() {
        return vec![];
    }
    let mut c = vec![r.clone()];
    let has_ext = r.rsplit('/').next().map(|n| n.contains('.')).unwrap_or(false);
    // Relativo al archivo que lo pide (imagePath de un XML de Sparrow).
    if let Some((dir, _)) = from_file.rsplit_once('/') {
        if has_ext {
            c.push(format!("{dir}/{r}"));
        }
    }
    if has_ext {
        for root in ["images", "sounds", "music", "data", "videos", "fonts", "shaders", "scripts"] {
            c.push(format!("{root}/{r}"));
        }
    } else {
        c.push(format!("images/{r}.png"));
        c.push(format!("images/{r}.xml"));
        c.push(format!("sounds/{r}.ogg"));
        c.push(format!("music/{r}.ogg"));
        c.push(format!("characters/{r}.json"));
        c.push(format!("data/{r}.json"));
        c.push(format!("stages/{r}.json"));
        c.push(format!("shaders/{r}.frag"));
        c.push(format!("videos/{r}.mp4"));
        c.push(format!("images/icons/icon-{r}.png"));
        c.push(format!("images/icons/{r}.png"));
        c.push(format!("images/characters/{r}.png"));
    }
    c
}

#[derive(Serialize, Clone)]
pub struct Issue {
    /// bad | warn | info | fixable | fixed
    pub level: String,
    /// Archivo donde está el problema (o el archivo afectado).
    pub path: String,
    pub line: usize,
    pub text: String,
    /// Para mayúsculas: cómo lo pide el mod y cómo se llama de verdad.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub wanted: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub actual: String,
}

fn issue(level: &str, path: &str, line: usize, text: impl Into<String>) -> Issue {
    Issue { level: level.into(), path: path.into(), line, text: text.into(), wanted: String::new(), actual: String::new() }
}

fn check_mod_dir(p: &str) -> Result<PathBuf, String> {
    let path = files::check(p)?;
    if !path.is_dir() {
        return Err("No se encontró la carpeta".into());
    }
    Ok(path)
}

fn read_text(p: &Path) -> Option<String> {
    if fs::metadata(p).map(|m| m.len() > 3_000_000).unwrap_or(true) {
        return None;
    }
    fs::read(p).ok().map(|b| String::from_utf8_lossy(&b).to_string())
}

// ---------- Mayúsculas y minúsculas ----------

#[derive(Serialize, Default)]
pub struct CaseReport {
    pub files: usize,
    pub refs: usize,
    pub items: Vec<Issue>,
    pub fixed: usize,
}

/// Cómo nombra Psych las carpetas de canciones: minúsculas y guiones.
fn song_path(name: &str) -> String {
    name.trim().to_lowercase().replace(' ', "-")
}

pub fn case_impl(dir: &Path, fix: bool) -> CaseReport {
    let all = walk(dir);
    let mut lower: HashMap<String, String> = HashMap::new();
    for k in all.keys() {
        lower.entry(k.to_lowercase()).or_insert_with(|| k.clone());
    }
    let mut lits = Vec::new();
    for (rel, (p, _)) in &all {
        if is_text(rel) {
            if let Some(t) = read_text(p) {
                literals(&t, rel, &mut lits);
            }
        }
    }
    let mut rep = CaseReport { files: all.len(), ..Default::default() };
    // archivo real → nombres con que lo piden
    let mut wanted: BTreeMap<String, Vec<(String, String, usize)>> = BTreeMap::new();
    for l in &lits {
        if !path_like(&l.text) {
            continue;
        }
        let cands = candidates(&l.text, &l.file);
        if cands.iter().any(|c| all.contains_key(c)) {
            rep.refs += 1;
            continue;
        }
        // Todos los que coinciden sin mayúsculas (así el PNG y su XML se arreglan juntos).
        let mut hit = false;
        for c in &cands {
            if let Some(actual) = lower.get(&c.to_lowercase()) {
                hit = true;
                wanted.entry(actual.clone()).or_default().push((c.clone(), l.file.clone(), l.line));
            }
        }
        if hit {
            rep.refs += 1;
        }
    }
    for (actual, asks) in &wanted {
        let names: HashSet<&String> = asks.iter().map(|(c, _, _)| c).collect();
        let (cand, file, line) = &asks[0];
        if names.len() > 1 {
            let mut it = issue("bad", file, *line, format!("Lo piden con mayúsculas distintas en {} lugares; elige un nombre y corrige los scripts", asks.len()));
            it.wanted = names.iter().map(|s| s.as_str()).collect::<Vec<_>>().join(" / ");
            it.actual = actual.clone();
            rep.items.push(it);
            continue;
        }
        let mut it = issue(if fix { "fixable" } else { "fixable" }, file, *line, format!("Lo pide como «{cand}» pero el archivo se llama «{actual}»"));
        it.wanted = cand.clone();
        it.actual = actual.clone();
        if fix && rename_like(dir, actual, cand) {
            it.level = "fixed".into();
            it.text = format!("Renombrado a «{cand}»");
            rep.fixed += 1;
        }
        rep.items.push(it);
    }
    // Carpetas de canciones (Psych las busca en minúsculas y con guiones).
    for root in ["songs", "data"] {
        let Ok(rd) = fs::read_dir(dir.join(root)) else { continue };
        for e in rd.flatten() {
            if !e.path().is_dir() {
                continue;
            }
            let name = e.file_name().to_string_lossy().to_string();
            let want = song_path(&name);
            if root == "data" && !e.path().read_dir().map(|r| r.flatten().any(|f| f.file_name().to_string_lossy().ends_with(".json"))).unwrap_or(false) {
                continue;
            }
            if name != want {
                let rel = format!("{root}/{name}");
                let mut it = issue("fixable", &rel, 0, format!("Psych busca «{root}/{want}» (minúsculas y guiones)"));
                it.wanted = format!("{root}/{want}");
                it.actual = rel.clone();
                if fix && files::rename_impl(&e.path(), &want).is_ok() {
                    it.level = "fixed".into();
                    it.text = format!("Renombrado a «{want}»");
                    rep.fixed += 1;
                }
                rep.items.push(it);
            }
        }
    }
    rep
}

/// Renombra cada parte de `actual` que cambia solo de mayúsculas para que quede como `wanted`.
fn rename_like(dir: &Path, actual: &str, wanted: &str) -> bool {
    let a: Vec<&str> = actual.split('/').collect();
    let w: Vec<&str> = wanted.split('/').collect();
    if a.len() != w.len() {
        return false;
    }
    let mut cur = dir.to_path_buf();
    for (x, y) in a.iter().zip(w.iter()) {
        if x != y {
            if x.to_lowercase() != y.to_lowercase() {
                return false;
            }
            match files::rename_impl(&cur.join(x), y) {
                Ok(p) => cur = p,
                Err(_) => return false,
            }
        } else {
            cur = cur.join(x);
        }
    }
    true
}

#[tauri::command]
pub async fn case_check(mod_path: String, fix: bool) -> Result<CaseReport, String> {
    let dir = check_mod_dir(&mod_path)?;
    let r = tauri::async_runtime::spawn_blocking(move || case_impl(&dir, fix)).await.map_err(|e| format!("Error interno: {e}"))?;
    if fix {
        logs::info(&format!("Mayúsculas corregidas en {mod_path}: {}", r.fixed));
    }
    Ok(r)
}

// ---------- Cosas de PC ----------

struct Rule {
    pat: &'static str,
    exts: &'static [&'static str],
    level: &'static str,
    text: &'static str,
}

const SCRIPT: &[&str] = &["lua", "hx", "hxs", "hxc", "hscript"];
const SHADER: &[&str] = &["frag", "vert", "glsl"];

const RULES: &[Rule] = &[
    Rule { pat: "os.execute", exts: &["lua"], level: "bad", text: "os.execute: corre comandos de la PC, en el celular no existe" },
    Rule { pat: "io.popen", exts: &["lua"], level: "bad", text: "io.popen: abre programas de la PC, en el celular falla" },
    Rule { pat: "sys.command", exts: SCRIPT, level: "bad", text: "Sys.command: corre comandos de la PC, en el celular falla" },
    Rule { pat: "sys.io.process", exts: SCRIPT, level: "bad", text: "sys.io.Process: abre programas de la PC" },
    Rule { pat: "sys.getenv", exts: SCRIPT, level: "warn", text: "Sys.getEnv: variables de Windows (como USERNAME) no existen en Android" },
    Rule { pat: "sys.setcwd", exts: SCRIPT, level: "bad", text: "Sys.setCwd: cambia la carpeta de trabajo, en móvil rompe las rutas" },
    Rule { pat: "windowsapi", exts: SCRIPT, level: "bad", text: "WindowsAPI: solo existe en Windows" },
    Rule { pat: "cppapi", exts: SCRIPT, level: "bad", text: "CppAPI: funciones de Windows, en móvil no existen" },
    Rule { pat: "winapi", exts: SCRIPT, level: "bad", text: "winapi: solo existe en Windows" },
    Rule { pat: "application.current.window", exts: SCRIPT, level: "warn", text: "Mueve o cambia la ventana: en el celular no hace nada o puede cerrar el juego" },
    Rule { pat: "lib.application.window", exts: SCRIPT, level: "warn", text: "Mueve o cambia la ventana: en el celular no hace nada o puede cerrar el juego" },
    Rule { pat: "window.move", exts: SCRIPT, level: "warn", text: "Mueve la ventana (no existe en móvil)" },
    Rule { pat: "windowtitle", exts: SCRIPT, level: "info", text: "Cambia el título de la ventana (en móvil no se ve)" },
    Rule { pat: "application.window", exts: &["lua"], level: "warn", text: "Mueve o cambia la ventana desde Lua: en el celular no hace nada o falla" },
    Rule { pat: "keyboardjustpressed", exts: &["lua"], level: "warn", text: "Tecla del teclado: en el celular no hay teclado; usa keyJustPressed('accept') u otro control táctil" },
    Rule { pat: "keyboardpressed", exts: &["lua"], level: "warn", text: "Tecla del teclado: en el celular no hay teclado; usa keyPressed con controles" },
    Rule { pat: "keyboardreleased", exts: &["lua"], level: "warn", text: "Tecla del teclado: en el celular no hay teclado" },
    Rule { pat: "flxg.keys", exts: SCRIPT, level: "warn", text: "FlxG.keys: teclado; en el celular no funciona sin controles táctiles" },
    Rule { pat: "flxg.mouse", exts: SCRIPT, level: "warn", text: "FlxG.mouse: mouse; en el celular usa toques (FlxG.touches)" },
    Rule { pat: "mouseclicked", exts: &["lua"], level: "warn", text: "Clic de mouse: en el celular cambia por toque" },
    Rule { pat: "mousepressed", exts: &["lua"], level: "warn", text: "Mouse presionado: en el celular cambia por toque" },
    Rule { pat: "getmousex", exts: &["lua"], level: "info", text: "Posición del mouse: en el celular solo sirve mientras tocas" },
    Rule { pat: "discord", exts: SCRIPT, level: "info", text: "Discord Rich Presence: en el celular no hay" },
    Rule { pat: "mp4handler", exts: SCRIPT, level: "warn", text: "MP4Handler (hxCodec viejo): en ports de móvil se usa otro reproductor (hxvlc)" },
    Rule { pat: "c:\\\\", exts: SCRIPT, level: "bad", text: "Ruta de Windows (C:\\): en el celular no existe" },
    Rule { pat: "#version", exts: SHADER, level: "warn", text: "#version en el shader: los celulares usan GLSL ES y puede no compilar" },
    Rule { pat: "texturelod", exts: SHADER, level: "warn", text: "textureLod: muchos celulares no lo soportan" },
    Rule { pat: "dfdx", exts: SHADER, level: "warn", text: "dFdx/dFdy: necesita una extensión que algunos celulares no tienen" },
    Rule { pat: "fwidth", exts: SHADER, level: "warn", text: "fwidth: necesita una extensión que algunos celulares no tienen" },
    Rule { pat: "texture(", exts: SHADER, level: "warn", text: "texture(): es de GLSL nuevo; en móvil usa texture2D / flixel_texture2D" },
];

fn bad_name(name: &str) -> bool {
    name.chars().any(|c| ":*?\"<>|".contains(c)) || name.ends_with(' ') || name.ends_with('.')
}

/// ¿El mp4 viene en HEVC (H.265)? Algunos celulares no lo reproducen.
fn is_hevc(p: &Path) -> bool {
    use std::io::Read;
    let Ok(mut f) = fs::File::open(p) else { return false };
    let mut buf = vec![0u8; 2_000_000];
    let n = f.read(&mut buf).unwrap_or(0);
    let b = &buf[..n];
    b.windows(4).any(|w| w == b"hvc1" || w == b"hev1")
}

pub fn pc_impl(dir: &Path) -> Vec<Issue> {
    let all = walk(dir);
    let mut out = Vec::new();
    for (rel, (p, size)) in &all {
        let ext = ext_of(rel);
        let name = rel.rsplit('/').next().unwrap_or(rel);
        if bad_name(name) {
            out.push(issue("bad", rel, 0, "El nombre trae caracteres que Android no acepta (: * ? \" < > |) o termina en espacio/punto"));
        }
        match ext.as_str() {
            "mov" | "avi" | "mkv" | "wmv" | "flv" => out.push(issue("warn", rel, 0, "Video en formato de PC: pásalo a .mp4 (H.264)")),
            "mp4" => {
                if is_hevc(p) {
                    out.push(issue("warn", rel, 0, "Video en HEVC/H.265: varios celulares no lo reproducen; mejor H.264"));
                }
                if *size > 80_000_000 {
                    out.push(issue("info", rel, 0, format!("Video pesado ({:.0} MB): en gama baja puede trabarse", *size as f64 / 1e6)));
                }
            }
            "mp3" | "wav" | "flac" | "m4a" => {
                let top = rel.split('/').next().unwrap_or("");
                if ["songs", "music", "sounds"].contains(&top) {
                    out.push(issue("warn", rel, 0, "En Android el juego carga audio .ogg; este no se va a escuchar"));
                }
            }
            "exe" | "dll" | "bat" | "ps1" => out.push(issue("info", rel, 0, "Archivo de Windows: en el celular no sirve y ocupa espacio")),
            _ => {}
        }
        if !(SCRIPT.contains(&ext.as_str()) || SHADER.contains(&ext.as_str())) {
            continue;
        }
        let Some(text) = read_text(p) else { continue };
        let mut seen: HashSet<&str> = HashSet::new();
        for (i, raw) in text.lines().enumerate() {
            let l = raw.trim();
            if l.starts_with("--") || l.starts_with("//") {
                continue;
            }
            let low = l.to_lowercase();
            for r in RULES {
                if r.exts.contains(&ext.as_str()) && low.contains(r.pat) && seen.insert(r.text) {
                    out.push(issue(r.level, rel, i + 1, r.text));
                }
            }
            // Ciclos con límite que no es constante: GLSL ES no los permite.
            let for_at = low.find("for (").or_else(|| low.find("for("));
            if let (true, Some(at)) = (SHADER.contains(&ext.as_str()), for_at) {
                if let Some(cond) = low[at..].split(';').nth(1) {
                    let bound = cond.split(['<', '>']).nth(1).unwrap_or("").trim().trim_start_matches('=').trim();
                    let is_const = bound.chars().all(|c| c.is_ascii_digit() || c == '.') || bound.chars().all(|c| c.is_ascii_uppercase() || c == '_' || c.is_ascii_digit());
                    if !bound.is_empty() && !is_const && seen.insert("for-bound") {
                        out.push(issue("warn", rel, i + 1, "Ciclo for con límite variable: en GLSL ES de celular no compila; usa un número fijo"));
                    }
                }
            }
        }
    }
    out.sort_by(|a, b| lvl(&a.level).cmp(&lvl(&b.level)).then_with(|| a.path.cmp(&b.path)));
    out
}

fn lvl(l: &str) -> u8 {
    match l {
        "bad" => 0,
        "warn" => 1,
        _ => 2,
    }
}

#[tauri::command]
pub async fn pc_check(mod_path: String) -> Result<Vec<Issue>, String> {
    let dir = check_mod_dir(&mod_path)?;
    tauri::async_runtime::spawn_blocking(move || pc_impl(&dir)).await.map_err(|e| format!("Error interno: {e}"))
}

// ---------- Archivos sin usar ----------

#[derive(Serialize)]
pub struct Orphan {
    pub path: String,
    pub size: u64,
}

#[derive(Serialize)]
pub struct OrphanReport {
    pub items: Vec<Orphan>,
    pub total: u64,
    pub checked: usize,
}

const ASSET_ROOTS: &[&str] = &["images", "sounds", "music", "videos", "shaders"];

pub fn orphans_impl(dir: &Path) -> OrphanReport {
    let all = walk(dir);
    let mut tokens: HashSet<String> = HashSet::new();
    let mut lits = Vec::new();
    for (rel, (p, _)) in &all {
        // El nombre de cada archivo de datos también cuenta (semanas, personajes, escenarios…).
        if let Some(stem) = rel.rsplit('/').next().and_then(|n| n.rsplit_once('.').map(|(s, _)| s.to_lowercase())) {
            if !ASSET_ROOTS.contains(&rel.split('/').next().unwrap_or("")) {
                tokens.insert(stem);
            }
        }
        if is_text(rel) {
            if let Some(t) = read_text(p) {
                literals(&t, rel, &mut lits);
                // credits.txt: Nombre::icono::…
                if rel.ends_with("credits.txt") {
                    for line in t.lines() {
                        for part in line.split("::") {
                            tokens.insert(part.trim().to_lowercase());
                        }
                    }
                }
            }
        }
    }
    for l in &lits {
        let n = norm_ref(&l.text).to_lowercase();
        if n.is_empty() {
            continue;
        }
        let no_ext = n.rsplit_once('.').map(|(a, b)| if b.len() <= 4 { a.to_string() } else { n.clone() }).unwrap_or_else(|| n.clone());
        for part in no_ext.split('/') {
            tokens.insert(part.to_string());
        }
        tokens.insert(no_ext.clone());
        tokens.insert(n);
    }
    let mut items = Vec::new();
    let mut checked = 0;
    for (rel, (_, size)) in &all {
        let top = rel.split('/').next().unwrap_or("");
        if !ASSET_ROOTS.contains(&top) {
            continue;
        }
        let ext = ext_of(rel);
        if !["png", "xml", "ogg", "mp4", "webm", "frag", "vert", "json", "txt"].contains(&ext.as_str()) {
            continue;
        }
        checked += 1;
        let inner = rel[top.len() + 1..].to_lowercase();
        let key = inner.rsplit_once('.').map(|(a, _)| a.to_string()).unwrap_or(inner.clone());
        let stem = key.rsplit('/').next().unwrap_or(&key).to_string();
        let base = stem.trim_start_matches("icon-").to_string();
        let used = tokens.contains(&key)
            || tokens.contains(&format!("{top}/{key}"))
            || tokens.contains(&stem)
            || tokens.contains(&base)
            // Animaciones con número al final (frame0001): se usan por prefijo.
            || tokens.contains(stem.trim_end_matches(|c: char| c.is_ascii_digit()));
        if !used {
            items.push(Orphan { path: rel.clone(), size: *size });
        }
    }
    items.sort_by(|a, b| b.size.cmp(&a.size));
    let total = items.iter().map(|o| o.size).sum();
    OrphanReport { items, total, checked }
}

#[tauri::command]
pub async fn find_orphans(mod_path: String) -> Result<OrphanReport, String> {
    let dir = check_mod_dir(&mod_path)?;
    tauri::async_runtime::spawn_blocking(move || orphans_impl(&dir)).await.map_err(|e| format!("Error interno: {e}"))
}

/// Saca del mod los archivos elegidos y los guarda en `backup_dir` (con su misma ruta).
#[tauri::command]
pub async fn move_orphans(mod_path: String, rels: Vec<String>, backup_dir: String) -> Result<usize, String> {
    let dir = check_mod_dir(&mod_path)?;
    let backup = files::check(&backup_dir)?;
    tauri::async_runtime::spawn_blocking(move || {
        let mut n = 0;
        for rel in rels {
            if rel.contains("..") {
                continue;
            }
            let from = dir.join(&rel);
            if !from.is_file() {
                continue;
            }
            let to = backup.join(&rel);
            if let Some(p) = to.parent() {
                let _ = fs::create_dir_all(p);
            }
            if fs::rename(&from, &to).is_err() {
                if fs::copy(&from, &to).is_err() {
                    continue;
                }
                let _ = fs::remove_file(&from);
            }
            n += 1;
        }
        logs::info(&format!("Archivos sin usar apartados: {n} → {}", backup.display()));
        Ok(n)
    })
    .await
    .map_err(|e| format!("Error interno: {e}"))?
}

// ---------- Comprimir audio .ogg ----------

#[derive(Serialize, Default)]
pub struct OggResult {
    pub available: bool,
    pub files: u32,
    pub improved: u32,
    pub before: u64,
    pub after: u64,
}

#[tauri::command]
pub fn ogg_available() -> bool {
    cfg!(feature = "ogg")
}

/// Recomprime los .ogg del mod con la calidad elegida (0.0 fuerte … 0.5 ligera).
/// Solo reemplaza si queda al menos 5 % más chico; los originales van a `backup_dir`.
#[tauri::command]
pub async fn optimize_oggs<R: Runtime>(app: AppHandle<R>, id: String, mod_path: String, backup_dir: String, quality: f32) -> Result<OggResult, String> {
    let dir = check_mod_dir(&mod_path)?;
    let backup = files::check(&backup_dir)?;
    tauri::async_runtime::spawn_blocking(move || {
        let mut res = OggResult { available: cfg!(feature = "ogg"), ..Default::default() };
        if !res.available {
            return Ok(res);
        }
        let oggs: Vec<(String, PathBuf, u64)> = walk(&dir).into_iter().filter(|(k, _)| ext_of(k) == "ogg").map(|(k, (p, s))| (k, p, s)).collect();
        let total = oggs.len() as u64;
        let q = quality.clamp(-0.1, 0.8);
        for (n, (rel, path, size)) in oggs.into_iter().enumerate() {
            let _ = app.emit("fv-progress", crate::archive::Progress { id: id.clone(), stage: "ogg".into(), done: n as u64, total });
            res.files += 1;
            res.before += size;
            let mut after = size;
            if let Some(data) = reencode(&path, q) {
                if (data.len() as u64) * 100 < size * 95 {
                    let to = backup.join(&rel);
                    if let Some(p) = to.parent() {
                        let _ = fs::create_dir_all(p);
                    }
                    if !to.exists() {
                        let _ = fs::copy(&path, &to);
                    }
                    let tmp = path.with_extension("ogg.fvtmp");
                    if fs::write(&tmp, &data).is_ok() && fs::rename(&tmp, &path).is_ok() {
                        res.improved += 1;
                        after = data.len() as u64;
                    } else {
                        let _ = fs::remove_file(&tmp);
                    }
                }
            }
            res.after += after;
        }
        let _ = app.emit("fv-progress", crate::archive::Progress { id: id.clone(), stage: "ogg".into(), done: total, total });
        logs::info(&format!(
            "Audio comprimido en {}: {} de {}, {:.1} MB → {:.1} MB",
            dir.display(),
            res.improved,
            res.files,
            res.before as f64 / 1_048_576.0,
            res.after as f64 / 1_048_576.0
        ));
        Ok(res)
    })
    .await
    .map_err(|e| format!("Error interno: {e}"))?
}

#[cfg(feature = "ogg")]
fn reencode(path: &Path, quality: f32) -> Option<Vec<u8>> {
    use std::num::{NonZeroU32, NonZeroU8};
    use vorbis_rs::{VorbisBitrateManagementStrategy, VorbisDecoder, VorbisEncoderBuilder};
    let size = fs::metadata(path).ok()?.len();
    if size < 20_000 || size > 120_000_000 {
        return None;
    }
    let file = fs::File::open(path).ok()?;
    let mut dec = VorbisDecoder::new(std::io::BufReader::new(file)).ok()?;
    let rate: NonZeroU32 = dec.sampling_frequency();
    let channels: NonZeroU8 = dec.channels();
    let mut out = Vec::with_capacity(size as usize / 2);
    let mut enc = VorbisEncoderBuilder::new_with_serial(rate, channels, &mut out, 0x46_56_00_01)
        .bitrate_management_strategy(VorbisBitrateManagementStrategy::QualityVbr { target_quality: quality })
        .build()
        .ok()?;
    while let Some(block) = dec.decode_audio_block().ok()? {
        enc.encode_audio_block(block.samples()).ok()?;
    }
    enc.finish().ok()?;
    Some(out)
}

#[cfg(not(feature = "ogg"))]
fn reencode(_path: &Path, _quality: f32) -> Option<Vec<u8>> {
    None
}

// ---------- Registros de crasheo ----------

#[derive(Serialize)]
pub struct LogFile {
    pub path: String,
    pub name: String,
    pub modified: u64,
    pub size: u64,
}

/// Registros de crasheo y logs que dejan los motores (crash/, logs/…), del más nuevo al más viejo.
#[tauri::command]
pub async fn crash_logs(engine_path: String) -> Result<Vec<LogFile>, String> {
    let base = files::check(&engine_path)?;
    tauri::async_runtime::spawn_blocking(move || {
        let mut out = Vec::new();
        let mut roots = Vec::new();
        for name in ["crash", "crashes", "crashlogs", "logs", "log"] {
            roots.push(base.join(name));
            if let Some(parent) = base.parent() {
                // En Android/data/<paquete>/files los logs a veces quedan un nivel arriba.
                roots.push(parent.join(name));
            }
        }
        for root in roots {
            let mut stack = vec![(root, 0)];
            while let Some((d, depth)) = stack.pop() {
                let Ok(rd) = fs::read_dir(&d) else { continue };
                for e in rd.flatten() {
                    let p = e.path();
                    if p.is_dir() {
                        if depth < 2 {
                            stack.push((p, depth + 1));
                        }
                        continue;
                    }
                    let name = e.file_name().to_string_lossy().to_string();
                    let low = name.to_lowercase();
                    if !(low.ends_with(".txt") || low.ends_with(".log") || low.ends_with(".json")) {
                        continue;
                    }
                    let meta = e.metadata().ok();
                    out.push(LogFile {
                        path: p.to_string_lossy().to_string(),
                        name,
                        size: meta.as_ref().map(|m| m.len()).unwrap_or(0),
                        modified: meta
                            .and_then(|m| m.modified().ok())
                            .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                            .map(|d| d.as_millis() as u64)
                            .unwrap_or(0),
                    });
                }
            }
        }
        out.sort_by(|a, b| b.modified.cmp(&a.modified));
        out.dedup_by(|a, b| a.path == b.path);
        out.truncate(30);
        Ok(out)
    })
    .await
    .map_err(|e| format!("Error interno: {e}"))?
}

#[derive(Serialize)]
pub struct PathCheck {
    pub rel: String,
    pub exists: bool,
    /// Si existe pero con otras mayúsculas.
    pub actual: String,
}

/// ¿Existen estas rutas dentro de `base`? (para revisar lo que dice un crasheo)
#[tauri::command]
pub async fn paths_exist(base: String, rels: Vec<String>) -> Result<Vec<PathCheck>, String> {
    let base = files::check(&base)?;
    tauri::async_runtime::spawn_blocking(move || {
        let mut out = Vec::new();
        for rel in rels.into_iter().take(200) {
            if rel.contains("..") {
                continue;
            }
            let p = base.join(&rel);
            let exists = p.exists();
            let mut actual = String::new();
            if !exists {
                // Buscar con otras mayúsculas, parte por parte.
                let mut cur = base.clone();
                let mut ok = true;
                let mut parts = Vec::new();
                for part in rel.split('/') {
                    let found = fs::read_dir(&cur)
                        .ok()
                        .and_then(|rd| rd.flatten().find(|e| e.file_name().to_string_lossy().to_lowercase() == part.to_lowercase()));
                    match found {
                        Some(e) => {
                            parts.push(e.file_name().to_string_lossy().to_string());
                            cur = e.path();
                        }
                        None => {
                            ok = false;
                            break;
                        }
                    }
                }
                if ok {
                    actual = parts.join("/");
                }
            }
            out.push(PathCheck { rel, exists, actual });
        }
        Ok(out)
    })
    .await
    .map_err(|e| format!("Error interno: {e}"))?
}

// ---------- Buscar y reemplazar en todo el mod ----------

#[derive(Serialize)]
pub struct ReplaceHit {
    pub path: String,
    pub count: usize,
    /// Primera línea donde aparece (para mostrarla).
    pub line: usize,
    pub sample: String,
}

#[derive(Serialize)]
pub struct ReplaceReport {
    pub files: Vec<ReplaceHit>,
    pub total: usize,
    pub applied: bool,
}

fn find_all(hay: &str, needle: &str, case: bool) -> Vec<usize> {
    if needle.is_empty() {
        return vec![];
    }
    let (h, n) = if case { (hay.to_string(), needle.to_string()) } else { (hay.to_lowercase(), needle.to_lowercase()) };
    // to_lowercase puede cambiar largos con letras raras: si pasa, se busca exacto.
    if !case && (h.len() != hay.len() || n.len() != needle.len()) {
        return hay.match_indices(needle).map(|(i, _)| i).collect();
    }
    h.match_indices(&n).map(|(i, _)| i).collect()
}

pub fn replace_impl(dir: &Path, find: &str, repl: &str, case: bool, apply: bool, backup: Option<&Path>) -> ReplaceReport {
    let mut files = Vec::new();
    let mut total = 0;
    for (rel, (p, _)) in walk(dir) {
        if !is_text(&rel) {
            continue;
        }
        let Some(text) = read_text(&p) else { continue };
        let hits = find_all(&text, find, case);
        if hits.is_empty() {
            continue;
        }
        let first = hits[0];
        let line = text[..first].matches('\n').count() + 1;
        let sample = text.lines().nth(line - 1).unwrap_or("").trim().chars().take(140).collect();
        total += hits.len();
        if apply {
            if let Some(b) = backup {
                let to = b.join(&rel);
                if let Some(par) = to.parent() {
                    let _ = fs::create_dir_all(par);
                }
                let _ = fs::copy(&p, &to);
            }
            let mut out = String::with_capacity(text.len());
            let mut last = 0;
            for i in &hits {
                out.push_str(&text[last..*i]);
                out.push_str(repl);
                last = i + find.len();
            }
            out.push_str(&text[last..]);
            let _ = fs::write(&p, out);
        }
        files.push(ReplaceHit { path: rel, count: hits.len(), line, sample });
    }
    files.sort_by(|a, b| b.count.cmp(&a.count));
    ReplaceReport { files, total, applied: apply }
}

#[tauri::command]
pub async fn mod_replace(mod_path: String, find: String, replace: String, case_sensitive: bool, apply: bool, backup_dir: Option<String>) -> Result<ReplaceReport, String> {
    let dir = check_mod_dir(&mod_path)?;
    if find.is_empty() {
        return Err("Escribe qué buscar".into());
    }
    let backup = match backup_dir.filter(|b| !b.is_empty()) {
        Some(b) => Some(files::check(&b)?),
        None => None,
    };
    let r = tauri::async_runtime::spawn_blocking(move || replace_impl(&dir, &find, &replace, case_sensitive, apply, backup.as_deref()))
        .await
        .map_err(|e| format!("Error interno: {e}"))?;
    if apply {
        logs::info(&format!("Reemplazo en {mod_path}: {} cambio(s) en {} archivo(s)", r.total, r.files.len()));
    }
    Ok(r)
}

// ---------- Revisor de spritesheets ----------

/// Atributos de una etiqueta XML sencilla: name="x" width="10"…
fn attrs(tag: &str) -> HashMap<String, String> {
    let mut out = HashMap::new();
    let b = tag.as_bytes();
    let mut i = 0;
    while i < b.len() {
        // nombre
        while i < b.len() && !(b[i].is_ascii_alphabetic() || b[i] == b'_') {
            i += 1;
        }
        let s = i;
        while i < b.len() && (b[i].is_ascii_alphanumeric() || b[i] == b'_' || b[i] == b'-' || b[i] == b':') {
            i += 1;
        }
        let key = &tag[s..i];
        while i < b.len() && b[i] == b' ' {
            i += 1;
        }
        if i >= b.len() || b[i] != b'=' {
            continue;
        }
        i += 1;
        while i < b.len() && b[i] == b' ' {
            i += 1;
        }
        if i >= b.len() || (b[i] != b'"' && b[i] != b'\'') {
            continue;
        }
        let q = b[i];
        i += 1;
        let vs = i;
        while i < b.len() && b[i] != q {
            i += 1;
        }
        out.insert(key.to_lowercase(), tag[vs..i.min(b.len())].to_string());
        i += 1;
    }
    out
}

/// Ancho y alto de un PNG leyendo solo su encabezado.
fn png_size(p: &Path) -> Option<(u32, u32)> {
    use std::io::Read;
    let mut f = fs::File::open(p).ok()?;
    let mut h = [0u8; 24];
    f.read_exact(&mut h).ok()?;
    if &h[..8] != b"\x89PNG\r\n\x1a\n" {
        return None;
    }
    Some((u32::from_be_bytes([h[16], h[17], h[18], h[19]]), u32::from_be_bytes([h[20], h[21], h[22], h[23]])))
}

struct Atlas {
    image: String,
    frames: Vec<(String, i64, i64, i64, i64)>,
}

fn read_atlas(text: &str) -> Atlas {
    let mut image = String::new();
    if let Some(i) = text.find("<TextureAtlas") {
        let end = text[i..].find('>').map(|e| i + e).unwrap_or(text.len());
        image = attrs(&text[i + 13..end]).get("imagepath").cloned().unwrap_or_default();
    }
    let mut frames = Vec::new();
    let mut rest = text;
    while let Some(i) = rest.find("<SubTexture") {
        let tail = &rest[i + 11..];
        let end = tail.find('>').unwrap_or(tail.len());
        let a = attrs(&tail[..end]);
        let num = |k: &str| a.get(k).and_then(|v| v.trim().parse::<f64>().ok()).map(|v| v as i64).unwrap_or(0);
        frames.push((a.get("name").cloned().unwrap_or_default(), num("x"), num("y"), num("width"), num("height")));
        rest = &tail[end.min(tail.len())..];
    }
    Atlas { image, frames }
}

pub fn sprites_impl(dir: &Path) -> (usize, Vec<Issue>) {
    let all = walk(dir);
    let mut lower: HashMap<String, String> = HashMap::new();
    for k in all.keys() {
        lower.insert(k.to_lowercase(), k.clone());
    }
    let mut out = Vec::new();
    let mut atlases: HashMap<String, Vec<String>> = HashMap::new(); // xml (sin extensión, minúsculas) → nombres de frames
    let mut checked = 0;
    for (rel, (p, _)) in &all {
        if ext_of(rel) != "xml" {
            continue;
        }
        let Some(text) = read_text(p) else { continue };
        if !text.contains("<SubTexture") {
            continue;
        }
        checked += 1;
        let at = read_atlas(&text);
        let dir_rel = rel.rsplit_once('/').map(|(d, _)| d.to_string()).unwrap_or_default();
        let png_rel = if at.image.is_empty() {
            rel.trim_end_matches(".xml").trim_end_matches(".XML").to_string() + ".png"
        } else if dir_rel.is_empty() {
            at.image.clone()
        } else {
            format!("{dir_rel}/{}", at.image)
        };
        let base = rel[..rel.len() - 4].to_lowercase();
        atlases.insert(base.clone(), at.frames.iter().map(|f| f.0.clone()).collect());
        // ¿Existe el PNG? (también con el mismo nombre que el XML)
        let same_png = format!("{}.png", &rel[..rel.len() - 4]);
        let png_path = all
            .get(&png_rel)
            .or_else(|| lower.get(&png_rel.to_lowercase()).and_then(|k| all.get(k)))
            .or_else(|| all.get(&same_png))
            .map(|(p, _)| p.clone());
        let Some(png) = png_path else {
            out.push(issue("bad", rel, 0, format!("Falta la imagen «{}» de este XML", png_rel.rsplit('/').next().unwrap_or(&png_rel))));
            continue;
        };
        let size = png_size(&png);
        let mut zero = 0;
        let mut outside = 0;
        let mut first_out = String::new();
        for (name, x, y, w, h) in &at.frames {
            if *w <= 0 || *h <= 0 {
                zero += 1;
            }
            if let Some((pw, ph)) = size {
                if x + w > pw as i64 + 1 || y + h > ph as i64 + 1 || *x < 0 || *y < 0 {
                    outside += 1;
                    if first_out.is_empty() {
                        first_out = name.clone();
                    }
                }
            }
        }
        if outside > 0 {
            out.push(issue("bad", rel, 0, format!("{outside} frame(s) se salen del PNG (por ejemplo «{first_out}»): el PNG no corresponde a este XML o se recortó")));
        }
        if zero > 0 {
            out.push(issue("warn", rel, 0, format!("{zero} frame(s) miden 0 de ancho o alto")));
        }
        if let Some((pw, ph)) = size {
            if pw > 4096 || ph > 4096 {
                out.push(issue("warn", rel, 0, format!("El PNG mide {pw}×{ph}: pasa de 4096 × 4096, puede ser un poco pesado (hasta 4096 está bien)")));
            }
        }
    }
    // Personajes de Psych: cada animación debe existir en su XML.
    for (rel, (p, _)) in &all {
        if !(rel.starts_with("characters/") && rel.ends_with(".json")) {
            continue;
        }
        let Some(text) = read_text(p) else { continue };
        let Ok(v) = serde_json::from_str::<serde_json::Value>(&text) else { continue };
        let image = v.get("image").and_then(|x| x.as_str()).unwrap_or("");
        if image.is_empty() {
            continue;
        }
        let mut names: Vec<String> = Vec::new();
        let mut found_any = false;
        for img in image.split(',') {
            let key = format!("images/{}", img.trim()).to_lowercase();
            if let Some(n) = atlases.get(&key) {
                found_any = true;
                names.extend(n.iter().cloned());
            } else if lower.contains_key(&format!("{key}/animation.json")) {
                found_any = true; // Animate atlas: no se revisa
                names.clear();
                break;
            }
        }
        if !found_any {
            if !lower.contains_key(&format!("images/{}.png", image.split(',').next().unwrap_or("").trim()).to_lowercase()) {
                out.push(issue("bad", rel, 0, format!("Pide la imagen «images/{image}» y no está en el mod (puede venir del juego base)")));
            }
            continue;
        }
        if names.is_empty() {
            continue;
        }
        for a in v.get("animations").and_then(|x| x.as_array()).into_iter().flatten() {
            let prefix = a.get("name").and_then(|x| x.as_str()).unwrap_or("");
            let anim = a.get("anim").and_then(|x| x.as_str()).unwrap_or(prefix);
            if prefix.is_empty() {
                continue;
            }
            if !names.iter().any(|n| n.starts_with(prefix)) {
                let mut it = issue("bad", rel, 0, format!("La animación «{anim}» busca «{prefix}» y no existe en el XML (el personaje se queda trabado o desaparece)"));
                it.wanted = prefix.to_string();
                out.push(it);
            }
        }
    }
    out.sort_by(|a, b| lvl(&a.level).cmp(&lvl(&b.level)).then_with(|| a.path.cmp(&b.path)));
    (checked, out)
}

#[derive(Serialize)]
pub struct CheckReport {
    pub checked: usize,
    pub items: Vec<Issue>,
}

#[tauri::command]
pub async fn sprite_check(mod_path: String) -> Result<CheckReport, String> {
    let dir = check_mod_dir(&mod_path)?;
    let (checked, items) = tauri::async_runtime::spawn_blocking(move || sprites_impl(&dir)).await.map_err(|e| format!("Error interno: {e}"))?;
    Ok(CheckReport { checked, items })
}

// ---------- Revisor de canciones (Psych) ----------

pub fn songs_impl(dir: &Path) -> (usize, Vec<Issue>) {
    let all = walk(dir);
    let mut lower: HashSet<String> = HashSet::new();
    for k in all.keys() {
        lower.insert(k.to_lowercase());
    }
    let has = |p: &str| lower.contains(&p.to_lowercase());
    let mut out = Vec::new();
    let mut songs: Vec<String> = Vec::new();
    // Canciones con chart en data/<canción>/<canción>*.json
    let Ok(rd) = fs::read_dir(dir.join("data")) else { return (0, out) };
    for e in rd.flatten() {
        if !e.path().is_dir() {
            continue;
        }
        let name = e.file_name().to_string_lossy().to_string();
        let charts: Vec<PathBuf> = fs::read_dir(e.path())
            .map(|r| {
                r.flatten()
                    .map(|f| f.path())
                    .filter(|p| p.extension().map(|x| x == "json").unwrap_or(false) && !p.file_name().map(|n| n.to_string_lossy().starts_with("events")).unwrap_or(false))
                    .collect()
            })
            .unwrap_or_default();
        if charts.is_empty() {
            continue;
        }
        songs.push(name.clone());
        let song_dir = format!("songs/{}", song_path(&name));
        let mut needs_voices = false;
        let mut broken = Vec::new();
        for c in &charts {
            match read_text(c).map(|t| serde_json::from_str::<serde_json::Value>(&t)) {
                Some(Ok(v)) => {
                    let song = v.get("song").filter(|s| s.is_object()).unwrap_or(&v);
                    if song.get("needsVoices").and_then(|x| x.as_bool()).unwrap_or(false) {
                        needs_voices = true;
                    }
                }
                _ => broken.push(c.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default()),
            }
        }
        for b in broken {
            out.push(issue("bad", &format!("data/{name}/{b}"), 0, "El chart no es un JSON válido (la canción no va a abrir)"));
        }
        if !has(&format!("{song_dir}/Inst.ogg")) {
            out.push(issue("bad", &format!("data/{name}"), 0, format!("Falta {song_dir}/Inst.ogg")));
        }
        let voices = has(&format!("{song_dir}/Voices.ogg")) || has(&format!("{song_dir}/Voices-Player.ogg")) || has(&format!("{song_dir}/Voices-Opponent.ogg"));
        if needs_voices && !voices {
            out.push(issue("warn", &format!("data/{name}"), 0, format!("El chart pide voces y no hay {song_dir}/Voices.ogg")));
        }
    }
    // Semanas que piden canciones que no están.
    let known: HashSet<String> = songs.iter().map(|s| song_path(s)).collect();
    for (rel, (p, _)) in &all {
        if !(rel.starts_with("weeks/") && rel.ends_with(".json")) {
            continue;
        }
        let Some(text) = read_text(p) else { continue };
        let Ok(v) = serde_json::from_str::<serde_json::Value>(&text) else {
            out.push(issue("bad", rel, 0, "La semana no es un JSON válido (no sale en el menú)"));
            continue;
        };
        for s in v.get("songs").and_then(|x| x.as_array()).into_iter().flatten() {
            let Some(name) = s.get(0).and_then(|x| x.as_str()) else { continue };
            if !known.contains(&song_path(name)) && !songs.is_empty() {
                out.push(issue("warn", rel, 0, format!("Pide la canción «{name}» y no tiene chart en data/ (si es del juego base, ignóralo)")));
            }
            if let Some(icon) = s.get(1).and_then(|x| x.as_str()) {
                let ok = has(&format!("images/icons/icon-{icon}.png")) || has(&format!("images/icons/{icon}.png"));
                if !ok && !icon.is_empty() && !["bf", "dad", "gf", "face"].contains(&icon) {
                    out.push(issue("info", rel, 0, format!("Ícono «{icon}» no está en el mod (si es del juego base, ignóralo)")));
                }
            }
        }
    }
    out.sort_by(|a, b| lvl(&a.level).cmp(&lvl(&b.level)).then_with(|| a.path.cmp(&b.path)));
    (songs.len(), out)
}

#[tauri::command]
pub async fn song_check(mod_path: String) -> Result<CheckReport, String> {
    let dir = check_mod_dir(&mod_path)?;
    let (checked, items) = tauri::async_runtime::spawn_blocking(move || songs_impl(&dir)).await.map_err(|e| format!("Error interno: {e}"))?;
    Ok(CheckReport { checked, items })
}

// ---------- Archivos repetidos ----------

#[derive(Serialize)]
pub struct DupGroup {
    pub size: u64,
    pub paths: Vec<String>,
}

#[derive(Serialize)]
pub struct DupReport {
    pub groups: Vec<DupGroup>,
    pub wasted: u64,
}

pub fn dups_impl(dir: &Path) -> DupReport {
    use std::hash::{Hash, Hasher};
    let mut by_size: HashMap<u64, Vec<(String, PathBuf)>> = HashMap::new();
    for (rel, (p, size)) in walk(dir) {
        if size >= 2048 {
            by_size.entry(size).or_default().push((rel, p));
        }
    }
    let mut groups = Vec::new();
    for (size, list) in by_size {
        if list.len() < 2 {
            continue;
        }
        let mut by_hash: HashMap<u64, Vec<String>> = HashMap::new();
        for (rel, p) in list {
            let Ok(bytes) = fs::read(&p) else { continue };
            let mut h = std::collections::hash_map::DefaultHasher::new();
            bytes.hash(&mut h);
            by_hash.entry(h.finish()).or_default().push(rel);
        }
        for (_, mut paths) in by_hash {
            if paths.len() > 1 {
                paths.sort();
                groups.push(DupGroup { size, paths });
            }
        }
    }
    groups.sort_by(|a, b| (b.size * (b.paths.len() as u64 - 1)).cmp(&(a.size * (a.paths.len() as u64 - 1))));
    let wasted = groups.iter().map(|g| g.size * (g.paths.len() as u64 - 1)).sum();
    DupReport { groups, wasted }
}

#[tauri::command]
pub async fn dup_files(mod_path: String) -> Result<DupReport, String> {
    let dir = check_mod_dir(&mod_path)?;
    tauri::async_runtime::spawn_blocking(move || dups_impl(&dir)).await.map_err(|e| format!("Error interno: {e}"))
}

#[allow(dead_code)]
fn _unused() -> u64 {
    util::now_ms()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("fvporter-{name}-{}", util::now_ms()));
        fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn finds_and_fixes_case() {
        let d = tmp("case");
        fs::create_dir_all(d.join("images/characters")).unwrap();
        fs::create_dir_all(d.join("characters")).unwrap();
        fs::write(d.join("images/characters/BOYFRIEND.png"), b"x").unwrap();
        fs::write(d.join("images/characters/BOYFRIEND.xml"), b"x").unwrap();
        fs::write(d.join("characters/bf.json"), r#"{"image": "characters/Boyfriend", "healthicon": "bf"}"#).unwrap();
        fs::create_dir_all(d.join("songs/Blammed")).unwrap();
        let r = case_impl(&d, false);
        assert!(r.items.iter().any(|i| i.actual == "images/characters/BOYFRIEND.png" && i.wanted == "images/characters/Boyfriend.png"), "{:?}", r.items.iter().map(|i| (&i.wanted, &i.actual)).collect::<Vec<_>>());
        assert!(r.items.iter().any(|i| i.wanted == "songs/blammed"));
        let r = case_impl(&d, true);
        assert!(r.fixed >= 2);
        assert!(d.join("images/characters/Boyfriend.png").is_file());
        assert!(d.join("songs/blammed").is_dir());
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn pc_rules() {
        let d = tmp("pc");
        fs::create_dir_all(d.join("scripts")).unwrap();
        fs::write(d.join("scripts/a.lua"), "function onCreate()\n  os.execute('cls')\n  if keyboardJustPressed('SPACE') then end\n  -- os.execute en comentario no cuenta\nend\n").unwrap();
        fs::create_dir_all(d.join("shaders")).unwrap();
        fs::write(d.join("shaders/b.frag"), "#version 330\nuniform int steps;\nvoid main(){ for (int i = 0; i < steps; i++) {} }\n").unwrap();
        let r = pc_impl(&d);
        assert!(r.iter().any(|i| i.text.contains("os.execute") && i.line == 2));
        assert_eq!(r.iter().filter(|i| i.text.contains("os.execute")).count(), 1);
        assert!(r.iter().any(|i| i.text.contains("teclado")));
        assert!(r.iter().any(|i| i.text.contains("#version")));
        assert!(r.iter().any(|i| i.text.contains("Ciclo for")));
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn orphans_found() {
        let d = tmp("orph");
        fs::create_dir_all(d.join("images/bg")).unwrap();
        fs::create_dir_all(d.join("stages")).unwrap();
        fs::write(d.join("images/bg/sky.png"), vec![0u8; 10]).unwrap();
        fs::write(d.join("images/bg/old_unused.png"), vec![0u8; 50]).unwrap();
        fs::write(d.join("stages/stage.lua"), "makeLuaSprite('sky', 'bg/sky', 0, 0)").unwrap();
        let r = orphans_impl(&d);
        assert_eq!(r.items.len(), 1);
        assert_eq!(r.items[0].path, "images/bg/old_unused.png");
        let _ = fs::remove_dir_all(&d);
    }

    #[cfg(feature = "ogg")]
    #[test]
    fn ogg_reencode_smaller() {
        use std::num::{NonZeroU32, NonZeroU8};
        use vorbis_rs::{VorbisBitrateManagementStrategy, VorbisEncoderBuilder};
        let d = tmp("ogg");
        let mut buf = Vec::new();
        {
            let mut enc = VorbisEncoderBuilder::new_with_serial(NonZeroU32::new(44100).unwrap(), NonZeroU8::new(2).unwrap(), &mut buf, 7)
                .bitrate_management_strategy(VorbisBitrateManagementStrategy::QualityVbr { target_quality: 1.0 })
                .build()
                .unwrap();
            // 4 segundos de ruido con tono (difícil de comprimir).
            let mut seed = 1u32;
            for blk in 0..172 {
                let mut l = vec![0f32; 1024];
                let mut r = vec![0f32; 1024];
                for i in 0..1024 {
                    seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
                    let noise = (seed >> 9) as f32 / (1u32 << 23) as f32 - 0.5;
                    let t = (blk * 1024 + i) as f32 / 44100.0;
                    l[i] = (t * 440.0 * 6.283).sin() * 0.3 + noise * 0.2;
                    r[i] = (t * 660.0 * 6.283).sin() * 0.3 + noise * 0.2;
                }
                enc.encode_audio_block([l, r]).unwrap();
            }
            enc.finish().unwrap();
        }
        let p = d.join("Inst.ogg");
        fs::write(&p, &buf).unwrap();
        let out = reencode(&p, 0.0).expect("debe recodificar");
        assert!(out.len() < buf.len(), "{} vs {}", out.len(), buf.len());
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn replace_and_sprites_and_songs() {
        let d = tmp("more");
        fs::create_dir_all(d.join("scripts")).unwrap();
        fs::write(d.join("scripts/a.lua"), "makeLuaSprite('x', 'OldBG', 0, 0)\nprecacheImage('oldbg')\n").unwrap();
        let r = replace_impl(&d, "oldbg", "newBG", false, false, None);
        assert_eq!(r.total, 2);
        let r = replace_impl(&d, "OldBG", "newBG", true, true, None);
        assert_eq!(r.total, 1);
        assert!(fs::read_to_string(d.join("scripts/a.lua")).unwrap().contains("'newBG'"));

        // Spritesheet: PNG 10x10, un frame se sale.
        fs::create_dir_all(d.join("images/characters")).unwrap();
        let mut png = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR".to_vec();
        png.extend_from_slice(&10u32.to_be_bytes());
        png.extend_from_slice(&10u32.to_be_bytes());
        png.extend_from_slice(&[8, 6, 0, 0, 0]);
        fs::write(d.join("images/characters/hex.png"), &png).unwrap();
        fs::write(d.join("images/characters/hex.xml"), r#"<?xml version="1.0"?><TextureAtlas imagePath="hex.png"><SubTexture name="hex idle0000" x="0" y="0" width="8" height="8"/><SubTexture name="hex idle0001" x="5" y="5" width="20" height="8"/></TextureAtlas>"#).unwrap();
        fs::create_dir_all(d.join("characters")).unwrap();
        fs::write(d.join("characters/hex.json"), r#"{"image":"characters/hex","animations":[{"anim":"idle","name":"hex idle"},{"anim":"singLEFT","name":"hex left"}]}"#).unwrap();
        let (n, it) = sprites_impl(&d);
        assert_eq!(n, 1);
        assert!(it.iter().any(|i| i.text.contains("se salen")));
        assert!(it.iter().any(|i| i.text.contains("singLEFT")));
        assert!(!it.iter().any(|i| i.text.contains("«idle»")));

        // Canciones
        fs::create_dir_all(d.join("data/Hex Song")).unwrap();
        fs::write(d.join("data/Hex Song/hex-song-hard.json"), r#"{"song":{"song":"Hex Song","needsVoices":true}}"#).unwrap();
        fs::create_dir_all(d.join("songs/hex-song")).unwrap();
        fs::write(d.join("songs/hex-song/Inst.ogg"), b"x").unwrap();
        fs::create_dir_all(d.join("weeks")).unwrap();
        fs::write(d.join("weeks/w.json"), r#"{"songs":[["Hex Song","hex",[0,0,0]],["Falta","hex",[0,0,0]]]}"#).unwrap();
        let (n, it) = songs_impl(&d);
        assert_eq!(n, 1);
        assert!(it.iter().any(|i| i.text.contains("voces")));
        assert!(it.iter().any(|i| i.text.contains("«Falta»")));
        assert!(!it.iter().any(|i| i.text.contains("Inst.ogg")));

        // Repetidos
        fs::write(d.join("images/a.png"), vec![7u8; 4000]).unwrap();
        fs::write(d.join("images/b.png"), vec![7u8; 4000]).unwrap();
        let r = dups_impl(&d);
        assert_eq!(r.groups.len(), 1);
        assert_eq!(r.wasted, 4000);
        let _ = fs::remove_dir_all(&d);
    }
}
