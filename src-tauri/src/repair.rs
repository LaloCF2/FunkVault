//! Revisa un mod instalado: archivos dañados, JSON con errores, scripts Lua/HScript
//! con fallas simples y XML de spritesheets. Arregla solo lo seguro y guarda el original.

use crate::{library, logs};
use serde::Serialize;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Serialize, Clone, Debug)]
pub struct RepairItem {
    /// bad (dañado, no se puede arreglar) | warn (aviso) | fixable (se puede arreglar) | fixed (arreglado)
    pub level: String,
    pub path: String,
    pub text: String,
}

#[derive(Serialize, Default)]
pub struct RepairReport {
    pub files: u64,
    pub checked: u64,
    pub fixable: u32,
    pub fixed: u32,
    pub items: Vec<RepairItem>,
}

// ---------- JSON ----------

/// Quita BOM, comentarios y comas de más. Devuelve el texto nuevo y qué se cambió.
pub fn fix_json(text: &str) -> (String, Vec<&'static str>) {
    let mut changes = Vec::new();
    let src = match text.strip_prefix('\u{FEFF}') {
        Some(t) => {
            changes.push("marca BOM al inicio");
            t
        }
        None => text,
    };
    let b: Vec<char> = src.chars().collect();
    let mut out = String::with_capacity(src.len());
    let mut i = 0;
    let mut in_str = false;
    let (mut comments, mut commas) = (false, false);
    while i < b.len() {
        let c = b[i];
        if in_str {
            out.push(c);
            if c == '\\' && i + 1 < b.len() {
                out.push(b[i + 1]);
                i += 2;
                continue;
            }
            if c == '"' {
                in_str = false;
            }
            i += 1;
            continue;
        }
        match c {
            '"' => {
                in_str = true;
                out.push(c);
            }
            '/' if b.get(i + 1) == Some(&'/') => {
                while i < b.len() && b[i] != '\n' {
                    i += 1;
                }
                comments = true;
                continue;
            }
            '/' if b.get(i + 1) == Some(&'*') => {
                i += 2;
                while i + 1 < b.len() && !(b[i] == '*' && b[i + 1] == '/') {
                    i += 1;
                }
                i += 2;
                comments = true;
                continue;
            }
            '}' | ']' => {
                let trimmed = out.trim_end().len();
                if out[..trimmed].ends_with(',') {
                    out.truncate(trimmed - 1);
                    commas = true;
                }
                out.push(c);
            }
            _ => out.push(c),
        }
        i += 1;
    }
    if comments {
        changes.push("comentarios");
    }
    if commas {
        changes.push("comas de más");
    }
    (out, changes)
}

/// Línea y columna de un error de serde_json en texto entendible.
fn json_error(e: &serde_json::Error) -> String {
    format!("JSON con error en la línea {}: {}", e.line(), e)
}

// ---------- Lua ----------

#[derive(Debug, Default)]
pub struct ScriptScan {
    pub fixed: Option<String>,
    pub fixes: Vec<String>,
    pub issues: Vec<String>,
}

fn is_ident(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// Nivel de "=" de un corchete largo de Lua ([[ o [==[) que empieza en i, si lo es.
fn long_bracket(b: &[char], i: usize) -> Option<usize> {
    if b.get(i) != Some(&'[') {
        return None;
    }
    let mut j = i + 1;
    while b.get(j) == Some(&'=') {
        j += 1;
    }
    if b.get(j) == Some(&'[') {
        Some(j - i - 1)
    } else {
        None
    }
}

fn skip_long(b: &[char], mut i: usize, level: usize, line: &mut usize) -> usize {
    let close: Vec<char> = std::iter::once(']').chain(std::iter::repeat('=').take(level)).chain(std::iter::once(']')).collect();
    while i < b.len() {
        if b[i] == '\n' {
            *line += 1;
        }
        if b[i..].starts_with(&close) {
            return i + close.len();
        }
        i += 1;
    }
    i
}

/// Revisa un script Lua de Psych: bloques sin «end», paréntesis y textos sin cerrar.
/// Arregla errores típicos de quien viene de Haxe/JS: != → ~=, && → and, || → or, ! → not, // → --.
pub fn scan_lua(text: &str) -> ScriptScan {
    let b: Vec<char> = text.chars().collect();
    let mut out = String::with_capacity(text.len());
    let mut res = ScriptScan::default();
    let mut line = 1usize;
    let mut blocks: Vec<(String, usize)> = Vec::new();
    let mut parens: Vec<usize> = Vec::new();
    let mut i = 0;
    let mut changed = false;
    let mut note = |res: &mut ScriptScan, what: String| {
        if !res.fixes.contains(&what) {
            res.fixes.push(what);
        }
    };
    while i < b.len() {
        let c = b[i];
        // Comentarios
        if c == '-' && b.get(i + 1) == Some(&'-') {
            let start = i;
            if let Some(level) = long_bracket(&b, i + 2) {
                i = skip_long(&b, i + 2 + level + 2, level, &mut line);
            } else {
                while i < b.len() && b[i] != '\n' {
                    i += 1;
                }
            }
            out.extend(&b[start..i.min(b.len())]);
            continue;
        }
        // Textos largos [[...]]
        if let Some(level) = long_bracket(&b, i) {
            let start = i;
            i = skip_long(&b, i + level + 2, level, &mut line);
            out.extend(&b[start..i.min(b.len())]);
            continue;
        }
        // Textos "..." o '...'
        if c == '"' || c == '\'' {
            let start = i;
            let start_line = line;
            i += 1;
            let mut closed = false;
            while i < b.len() {
                if b[i] == '\\' {
                    i += 2;
                    continue;
                }
                if b[i] == '\n' {
                    break;
                }
                if b[i] == c {
                    closed = true;
                    i += 1;
                    break;
                }
                i += 1;
            }
            if !closed {
                res.issues.push(format!("Texto sin cerrar (falta {c}) en la línea {start_line}"));
            }
            out.extend(&b[start..i.min(b.len())]);
            continue;
        }
        if c == '\n' {
            line += 1;
        }
        // Errores típicos
        if c == '!' && b.get(i + 1) == Some(&'=') {
            out.push_str("~=");
            note(&mut res, "!= → ~=".into());
            changed = true;
            i += 2;
            continue;
        }
        if c == '!' && b.get(i + 1).map(|n| is_ident(*n) || *n == '(').unwrap_or(false) {
            out.push_str("not ");
            note(&mut res, "! → not".into());
            changed = true;
            i += 1;
            continue;
        }
        if (c == '&' && b.get(i + 1) == Some(&'&')) || (c == '|' && b.get(i + 1) == Some(&'|')) {
            out.push_str(if c == '&' { " and " } else { " or " });
            note(&mut res, if c == '&' { "&& → and".into() } else { "|| → or".into() });
            changed = true;
            i += 2;
            continue;
        }
        if c == '/' && b.get(i + 1) == Some(&'/') {
            out.push_str("--");
            note(&mut res, "comentarios // → --".into());
            changed = true;
            i += 2;
            while i < b.len() && b[i] != '\n' {
                out.push(b[i]);
                i += 1;
            }
            continue;
        }
        // Palabras clave
        if is_ident(c) && (i == 0 || !is_ident(b[i - 1])) {
            let start = i;
            while i < b.len() && is_ident(b[i]) {
                i += 1;
            }
            let word: String = b[start..i].iter().collect();
            // a.end o a:end no son palabras clave
            let after_dot = start > 0 && (b[start - 1] == '.' || b[start - 1] == ':');
            if !after_dot {
                match word.as_str() {
                    "function" | "if" | "do" => blocks.push((word.clone(), line)),
                    "repeat" => blocks.push((word.clone(), line)),
                    "end" => match blocks.last() {
                        Some((k, _)) if k != "repeat" => {
                            blocks.pop();
                        }
                        _ => res.issues.push(format!("«end» de más en la línea {line}")),
                    },
                    "until" => match blocks.last() {
                        Some((k, _)) if k == "repeat" => {
                            blocks.pop();
                        }
                        _ => res.issues.push(format!("«until» sin «repeat» en la línea {line}")),
                    },
                    _ => {}
                }
            }
            out.push_str(&word);
            continue;
        }
        match c {
            '(' => parens.push(line),
            ')' => {
                if parens.pop().is_none() {
                    res.issues.push(format!("Paréntesis «)» de más en la línea {line}"));
                }
            }
            _ => {}
        }
        out.push(c);
        i += 1;
    }
    for (k, l) in blocks.iter().rev().take(5) {
        res.issues.push(if k == "repeat" {
            format!("Falta «until» para el «repeat» de la línea {l}")
        } else {
            format!("Falta «end» para el «{k}» de la línea {l}")
        });
    }
    if let Some(l) = parens.first() {
        res.issues.push(format!("Falta cerrar «(» abierto en la línea {l}"));
    }
    if changed {
        res.fixed = Some(out);
    }
    res
}

/// HScript (.hx): solo revisa que llaves, corchetes y paréntesis cierren.
pub fn scan_hx(text: &str) -> ScriptScan {
    let b: Vec<char> = text.chars().collect();
    let mut res = ScriptScan::default();
    let mut stack: Vec<(char, usize)> = Vec::new();
    let mut line = 1usize;
    let mut i = 0;
    while i < b.len() {
        let c = b[i];
        if c == '\n' {
            line += 1;
        }
        if c == '/' && b.get(i + 1) == Some(&'/') {
            while i < b.len() && b[i] != '\n' {
                i += 1;
            }
            continue;
        }
        if c == '/' && b.get(i + 1) == Some(&'*') {
            i += 2;
            while i + 1 < b.len() && !(b[i] == '*' && b[i + 1] == '/') {
                if b[i] == '\n' {
                    line += 1;
                }
                i += 1;
            }
            i += 2;
            continue;
        }
        if c == '"' || c == '\'' {
            let q = c;
            i += 1;
            while i < b.len() && b[i] != q {
                if b[i] == '\\' {
                    i += 1;
                }
                if i < b.len() && b[i] == '\n' {
                    line += 1;
                }
                i += 1;
            }
            i += 1;
            continue;
        }
        match c {
            '(' | '{' | '[' => stack.push((c, line)),
            ')' | '}' | ']' => {
                let want = match c {
                    ')' => '(',
                    '}' => '{',
                    _ => '[',
                };
                match stack.pop() {
                    Some((o, _)) if o == want => {}
                    Some((o, l)) => {
                        res.issues.push(format!("«{c}» en la línea {line} no cierra el «{o}» de la línea {l}"));
                        break;
                    }
                    None => {
                        res.issues.push(format!("«{c}» de más en la línea {line}"));
                        break;
                    }
                }
            }
            _ => {}
        }
        i += 1;
    }
    if res.issues.is_empty() {
        if let Some((o, l)) = stack.last() {
            res.issues.push(format!("Falta cerrar «{o}» abierto en la línea {l}"));
        }
    }
    res
}

// ---------- XML de spritesheets ----------

pub fn scan_xml(text: &str) -> (Option<String>, Vec<String>, Option<String>) {
    let mut issues = Vec::new();
    let mut fixed = None;
    if text.contains("<TextureAtlas") {
        if !text.contains("</TextureAtlas>") {
            let mut t = text.trim_end().to_string();
            t.push_str("\n</TextureAtlas>\n");
            fixed = Some(t);
        }
        if !text.contains("<SubTexture") {
            issues.push("El XML no tiene animaciones (SubTexture)".to_string());
        }
    }
    let image = text
        .find("imagePath=\"")
        .map(|i| &text[i + 11..])
        .and_then(|r| r.find('"').map(|j| r[..j].to_string()));
    (fixed, issues, image)
}

// ---------- Archivos binarios ----------

pub fn check_binary(ext: &str, head: &[u8], size: u64) -> Option<(&'static str, String)> {
    if size == 0 {
        return Some(("bad", "Archivo vacío (0 bytes)".into()));
    }
    match ext {
        "png" if !head.starts_with(b"\x89PNG\r\n\x1a\n") => {
            if head.starts_with(&[0xFF, 0xD8]) {
                Some(("warn", "Es un JPG con extensión .png; algunos motores no lo cargan".into()))
            } else {
                Some(("bad", "PNG dañado o no es una imagen".into()))
            }
        }
        "ogg" if !head.starts_with(b"OggS") => {
            if head.starts_with(b"ID3") || head.starts_with(&[0xFF, 0xFB]) || head.starts_with(&[0xFF, 0xF3]) || head.starts_with(&[0xFF, 0xF2]) {
                Some(("bad", "Es un MP3 renombrado a .ogg: no va a sonar (conviértelo a OGG)".into()))
            } else if head.starts_with(b"RIFF") {
                Some(("bad", "Es un WAV renombrado a .ogg: no va a sonar (conviértelo a OGG)".into()))
            } else {
                Some(("bad", "OGG dañado o no es audio".into()))
            }
        }
        _ => None,
    }
}

// ---------- Revisión completa ----------

fn backup(backup_dir: &Path, rel: &str, original: &Path) {
    let to = backup_dir.join(rel);
    if let Some(p) = to.parent() {
        let _ = fs::create_dir_all(p);
    }
    if !to.exists() {
        let _ = fs::copy(original, to);
    }
}

pub fn check_dir(dir: &Path, fix: bool, backup_dir: &Path) -> RepairReport {
    let mut rep = RepairReport::default();
    let mut stack = vec![(dir.to_path_buf(), String::new())];
    let mut push = |rep: &mut RepairReport, level: &str, path: &str, text: String| {
        if rep.items.len() < 300 {
            rep.items.push(RepairItem { level: level.into(), path: path.into(), text });
        }
    };
    while let Some((p, rel)) = stack.pop() {
        let Ok(rd) = fs::read_dir(&p) else { continue };
        for e in rd.flatten() {
            let name = e.file_name().to_string_lossy().to_string();
            let r = if rel.is_empty() { name.clone() } else { format!("{rel}/{name}") };
            let Ok(ft) = e.file_type() else { continue };
            if ft.is_dir() {
                stack.push((e.path(), r));
                continue;
            }
            if !ft.is_file() {
                continue;
            }
            rep.files += 1;
            let path = e.path();
            let size = e.metadata().map(|m| m.len()).unwrap_or(0);
            let ext = name.rsplit('.').next().unwrap_or("").to_lowercase();
            if name == crate::engines::META_FILE {
                continue;
            }
            match ext.as_str() {
                "png" | "ogg" => {
                    rep.checked += 1;
                    let mut head = [0u8; 12];
                    let n = fs::File::open(&path).and_then(|mut f| std::io::Read::read(&mut f, &mut head)).unwrap_or(0);
                    if let Some((lvl, t)) = check_binary(&ext, &head[..n], size) {
                        push(&mut rep, lvl, &r, t);
                    }
                }
                "json" | "lua" | "hx" | "hxs" | "hscript" | "xml" if size < 15_000_000 => {
                    rep.checked += 1;
                    if size == 0 {
                        push(&mut rep, "warn", &r, "Archivo vacío".into());
                        continue;
                    }
                    let Ok(bytes) = fs::read(&path) else { continue };
                    let text = String::from_utf8_lossy(&bytes).to_string();
                    let mut write_fix = |rep: &mut RepairReport, new_text: &str, what: String| {
                        if fix {
                            backup(backup_dir, &r, &path);
                            match fs::write(&path, new_text) {
                                Ok(()) => {
                                    rep.fixed += 1;
                                    push(rep, "fixed", &r, what);
                                }
                                Err(e) => push(rep, "bad", &r, format!("No se pudo arreglar: {e}")),
                            }
                        } else {
                            rep.fixable += 1;
                            push(rep, "fixable", &r, what);
                        }
                    };
                    match ext.as_str() {
                        "json" => {
                            if let Err(err) = serde_json::from_str::<serde_json::Value>(&text) {
                                let (fixed, changes) = fix_json(&text);
                                if !changes.is_empty() && serde_json::from_str::<serde_json::Value>(&fixed).is_ok() {
                                    write_fix(&mut rep, &fixed, format!("JSON con {}", changes.join(" y ")));
                                } else {
                                    push(&mut rep, "bad", &r, json_error(&err));
                                }
                            }
                        }
                        "lua" => {
                            let s = scan_lua(&text);
                            if let Some(fixed) = &s.fixed {
                                write_fix(&mut rep, fixed, format!("Lua: {}", s.fixes.join(", ")));
                            }
                            for i in s.issues.iter().take(4) {
                                push(&mut rep, "warn", &r, i.clone());
                            }
                        }
                        "xml" => {
                            let (fixed, issues, image) = scan_xml(&text);
                            if let Some(f) = fixed {
                                write_fix(&mut rep, &f, "XML sin cerrar (faltaba </TextureAtlas>)".into());
                            }
                            for i in issues {
                                push(&mut rep, "warn", &r, i);
                            }
                            if let Some(img) = image {
                                let sibling = path.with_file_name(&img);
                                let by_stem = path.with_extension("png");
                                if !sibling.exists() && !by_stem.exists() {
                                    push(&mut rep, "bad", &r, format!("Falta la imagen {img} de este spritesheet"));
                                }
                            }
                        }
                        _ => {
                            let s = scan_hx(&text);
                            for i in s.issues.iter().take(3) {
                                push(&mut rep, "warn", &r, format!("HScript: {i}"));
                            }
                        }
                    }
                }
                _ => {
                    if size == 0 && !name.starts_with('.') {
                        push(&mut rep, "warn", &r, "Archivo vacío (0 bytes)".into());
                    }
                }
            }
        }
    }
    let rank = |l: &str| match l {
        "bad" => 0,
        "fixable" => 1,
        "fixed" => 2,
        _ => 3,
    };
    rep.items.sort_by(|a, b| rank(&a.level).cmp(&rank(&b.level)).then(a.path.cmp(&b.path)));
    rep
}

#[tauri::command]
pub async fn check_mod(mod_path: String, fix: bool, backup_dir: String) -> Result<RepairReport, String> {
    let dir = PathBuf::from(&mod_path);
    if !dir.is_dir() || mod_path.contains("..") {
        return Err("No se encontró la carpeta del mod".into());
    }
    library::check_inside(&format!("{backup_dir}/"))?;
    let res = tauri::async_runtime::spawn_blocking(move || check_dir(&dir, fix, Path::new(&backup_dir)))
        .await
        .map_err(|e| format!("Error interno: {e}"))?;
    let bad = res.items.iter().filter(|i| i.level == "bad").count();
    logs::info(&format!(
        "Revisión de {mod_path}: {} archivos, {} arreglados, {} por arreglar, {} dañados",
        res.files, res.fixed, res.fixable, bad
    ));
    for i in res.items.iter().filter(|i| i.level == "bad").take(10) {
        logs::error(&format!("{}: {}", i.path, i.text));
    }
    Ok(res)
}
