//! Revisa un mod instalado: archivos dañados, JSON con errores, scripts Lua/HScript
//! con fallas comunes y XML de spritesheets. Arregla solo lo seguro y guarda el original.
//!
//! Regla de oro: un arreglo solo se guarda si el archivo queda válido de verdad
//! (Lua se revisa con un analizador real de LuaJIT, JSON con serde). Si un archivo ya
//! funciona, no se toca.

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

/// Quita BOM, comentarios y comas de más; pone comas que faltan entre líneas.
/// Devuelve el texto nuevo y qué se cambió.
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
    let mut out = String::with_capacity(src.len() + 16);
    let mut i = 0;
    let mut in_str = false;
    let (mut comments, mut commas, mut missing) = (false, false, false);
    // ¿Lo último escrito (fuera de texto) fue un valor completo?
    let mut after_value = false;
    let mut saw_newline = false;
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
                after_value = true;
                saw_newline = false;
            }
            i += 1;
            continue;
        }
        match c {
            '"' | '{' | '[' => {
                // Falta la coma entre dos valores que están en líneas distintas.
                if after_value && saw_newline {
                    let trimmed = out.trim_end().len();
                    out.insert(trimmed, ',');
                    missing = true;
                }
                if c == '"' {
                    in_str = true;
                }
                after_value = false;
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
                    if b[i] == '\n' {
                        saw_newline = true;
                    }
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
                after_value = true;
                saw_newline = false;
            }
            '\n' => {
                saw_newline = true;
                out.push(c);
            }
            ',' | ':' => {
                after_value = false;
                saw_newline = false;
                out.push(c);
            }
            c if c.is_whitespace() => out.push(c),
            _ => {
                // números, true, false, null
                if after_value && saw_newline && (c.is_ascii_digit() || c == '-' || c == 't' || c == 'f' || c == 'n') {
                    let trimmed = out.trim_end().len();
                    out.insert(trimmed, ',');
                    missing = true;
                    after_value = false;
                }
                out.push(c);
                if c.is_ascii_alphanumeric() || c == '.' || c == '-' || c == '+' {
                    let next = b.get(i + 1).copied().unwrap_or(' ');
                    let ends = !(next.is_ascii_alphanumeric() || next == '.' || next == '-' || next == '+');
                    if ends {
                        after_value = true;
                        saw_newline = false;
                    }
                }
            }
        }
        i += 1;
    }
    if comments {
        changes.push("comentarios");
    }
    if commas {
        changes.push("comas de más");
    }
    if missing {
        changes.push("comas que faltaban");
    }
    (out, changes)
}

/// Línea y columna de un error de serde_json en texto entendible.
fn json_error(e: &serde_json::Error) -> String {
    let what = match e.classify() {
        serde_json::error::Category::Eof => "el archivo se corta antes de tiempo (falta cerrar } o ])".to_string(),
        _ => {
            let m = e.to_string();
            let m = m.split(" at line").next().unwrap_or(&m).to_string();
            translate_json(&m)
        }
    };
    format!("JSON con error en la línea {}, columna {}: {what}", e.line(), e.column())
}

fn translate_json(m: &str) -> String {
    let l = m.to_lowercase();
    if l.contains("trailing comma") {
        "coma de más".into()
    } else if l.contains("expected `,` or `}`") || l.contains("expected `,` or `]`") {
        "falta una coma o cerrar }".into()
    } else if l.contains("key must be a string") {
        "las claves van entre comillas dobles".into()
    } else if l.contains("expected value") {
        "falta un valor (o sobra algo)".into()
    } else if l.contains("control character") {
        "hay un salto de línea dentro de un texto".into()
    } else if l.contains("trailing characters") {
        "sobra texto después del final".into()
    } else if l.contains("invalid escape") {
        "una \\ dentro de un texto (usa / o \\\\)".into()
    } else if l.contains("expected `:`") {
        "falta «:» después de la clave".into()
    } else {
        m.to_string()
    }
}

// ---------- Lua ----------

#[derive(Debug, Default)]
pub struct ScriptScan {
    /// Texto arreglado (solo si queda válido).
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

fn skip_long(b: &[char], mut i: usize, level: usize) -> usize {
    let close: Vec<char> = std::iter::once(']').chain(std::iter::repeat('=').take(level)).chain(std::iter::once(']')).collect();
    while i < b.len() {
        if b[i..].starts_with(&close) {
            return i + close.len();
        }
        i += 1;
    }
    i
}

/// Errores de sintaxis según LuaJIT (lo que usa Psych Engine). Vacío = el script es válido.
pub fn lua_errors(text: &str) -> Vec<(usize, String)> {
    let src = text.strip_prefix('\u{FEFF}').unwrap_or(text);
    // Algunas veces el script empieza con "#!" (no pasa en mods, pero por si acaso).
    let src = if src.starts_with("#!") { &src[src.find('\n').unwrap_or(src.len())..] } else { src };
    match std::panic::catch_unwind(|| full_moon::parse_fallible(src, full_moon::LuaVersion::luajit()).into_result()) {
        Ok(Ok(_)) => Vec::new(),
        Ok(Err(errs)) => errs
            .iter()
            .take(3)
            .map(|e| {
                let line = e.range().0.line();
                (line, translate_lua(&e.error_message()))
            })
            .collect(),
        // Si el analizador falla por algo raro, no inventamos errores.
        Err(_) => Vec::new(),
    }
}

fn translate_lua(m: &str) -> String {
    let m = m.split(" (").next().unwrap_or(m).trim();
    let l = m.to_lowercase();
    if let Some(ch) = l.strip_prefix("unexpected character ") {
        return format!("Carácter que no existe en Lua: {ch}");
    }
    if l.contains("expected 'end'") || l.contains("expected `end`") {
        return "Falta un «end»".into();
    }
    if l.contains("expected 'then'") || l.contains("expected `then`") {
        return "Falta «then» después del «if»".into();
    }
    if l.contains("expected 'do'") || l.contains("expected `do`") {
        return "Falta «do» en el «for» o «while»".into();
    }
    if l.contains("expected ')'") || l.contains("expected `)`") {
        return "Falta cerrar un paréntesis «)»".into();
    }
    if l.contains("expected '}'") || l.contains("expected `}`") {
        return "Falta cerrar una tabla «}»".into();
    }
    if l.contains("expected ']'") || l.contains("expected `]`") {
        return "Falta cerrar un corchete «]»".into();
    }
    if l.contains("unclosed string") || l.contains("unfinished string") {
        return "Texto sin cerrar (faltan comillas)".into();
    }
    if l.contains("unclosed comment") {
        return "Comentario largo sin cerrar (falta ]])".into();
    }
    if l.contains("expected expression after binary operator") {
        return "Falta algo después de un operador (+, -, ==, ..)".into();
    }
    if l.contains("this needs to be a statement") || l.contains("unexpected expression when looking for a statement") {
        return "Hay algo que no es una instrucción válida (¿falta un «=» o un paréntesis?)".into();
    }
    if l.contains("expected expression") {
        return "Falta un valor o una expresión".into();
    }
    if l.contains("unexpected token") {
        return "Algo está de más o fuera de lugar".into();
    }
    m.to_string()
}

/// Bloques sin cerrar (para decir en qué línea empieza el «if»/«function» al que le falta «end»).
fn lua_blocks(b: &[char]) -> (Vec<(String, usize)>, Vec<usize>) {
    let mut blocks: Vec<(String, usize)> = Vec::new();
    let mut extra_end = Vec::new();
    let mut line = 1usize;
    let mut i = 0;
    while i < b.len() {
        let c = b[i];
        if c == '\n' {
            line += 1;
            i += 1;
            continue;
        }
        if c == '-' && b.get(i + 1) == Some(&'-') {
            if let Some(level) = long_bracket(b, i + 2) {
                let end = skip_long(b, i + 2 + level + 2, level);
                line += b[i..end.min(b.len())].iter().filter(|c| **c == '\n').count();
                i = end;
            } else {
                while i < b.len() && b[i] != '\n' {
                    i += 1;
                }
            }
            continue;
        }
        if let Some(level) = long_bracket(b, i) {
            let end = skip_long(b, i + level + 2, level);
            line += b[i..end.min(b.len())].iter().filter(|c| **c == '\n').count();
            i = end;
            continue;
        }
        if c == '"' || c == '\'' {
            i += 1;
            while i < b.len() && b[i] != c && b[i] != '\n' {
                if b[i] == '\\' {
                    i += 1;
                }
                i += 1;
            }
            i += 1;
            continue;
        }
        if is_ident(c) && (i == 0 || !is_ident(b[i - 1])) {
            let start = i;
            while i < b.len() && is_ident(b[i]) {
                i += 1;
            }
            let after_dot = start > 0 && (b[start - 1] == '.' || b[start - 1] == ':');
            if !after_dot {
                let word: String = b[start..i].iter().collect();
                match word.as_str() {
                    "function" | "if" | "do" | "repeat" => blocks.push((word, line)),
                    "end" => match blocks.last() {
                        Some((k, _)) if k != "repeat" => {
                            blocks.pop();
                        }
                        _ => extra_end.push(line),
                    },
                    "until" => {
                        if blocks.last().map(|(k, _)| k == "repeat").unwrap_or(false) {
                            blocks.pop();
                        }
                    }
                    _ => {}
                }
            }
            continue;
        }
        i += 1;
    }
    (blocks, extra_end)
}

/// Lo que viene después de «//» en la línea: ¿parece comentario (texto) y no una división?
/// `all` es el script completo: si lo de después es una sola palabra que no se usa en
/// ningún otro lado del script, es texto (un comentario), no una variable.
fn looks_like_comment(rest: &[char], at_line_start: bool, all: &str) -> bool {
    if at_line_start {
        return true;
    }
    let s: String = rest.iter().take_while(|c| **c != '\n').collect();
    let t = s.trim();
    if t.is_empty() {
        return true;
    }
    let first = t.chars().next().unwrap();
    if !(first.is_alphanumeric() || first == '_' || first == '(') {
        return true;
    }
    // Dos o más palabras separadas por espacios sin operadores = texto.
    let words: Vec<&str> = t.split_whitespace().collect();
    if words.len() >= 2 {
        return !t.contains(|c: char| "+-*/%^=<>(),[]{}".contains(c));
    }
    let w = words[0];
    if !w.chars().all(is_ident) || w.chars().next().map(|c| c.is_ascii_digit()).unwrap_or(false) {
        return false;
    }
    if !w.is_ascii() {
        return true;
    }
    // ¿La palabra aparece en otro lado como variable?
    let mut uses = 0;
    let bytes = all.as_bytes();
    let mut from = 0;
    while let Some(p) = all[from..].find(w) {
        let s = from + p;
        let e = s + w.len();
        let before_ok = s == 0 || !is_ident(bytes[s - 1] as char);
        let after_ok = e >= bytes.len() || !is_ident(bytes[e] as char);
        if before_ok && after_ok {
            uses += 1;
        }
        from = e;
    }
    uses <= 1
}

/// Pasa de Haxe/JS a Lua las cosas que nunca son válidas en Lua:
/// != → ~=, && → and, || → or, !x → not x, // comentario → --, var → local,
/// x += y → x = x + (y), x++ → x = x + 1. No toca textos ni comentarios.
fn lua_rewrite(text: &str, else_if: bool) -> (String, Vec<String>) {
    let b: Vec<char> = text.chars().collect();
    let mut out = String::with_capacity(text.len() + 32);
    let mut fixes: Vec<String> = Vec::new();
    let mut note = |what: &str| {
        if !fixes.iter().any(|f| f == what) {
            fixes.push(what.to_string());
        }
    };
    let mut i = 0;
    let space_before = |out: &String| out.ends_with(|c: char| c.is_whitespace() || c == '(') || out.is_empty();
    while i < b.len() {
        let c = b[i];
        // Comentarios
        if c == '-' && b.get(i + 1) == Some(&'-') {
            let start = i;
            if let Some(level) = long_bracket(&b, i + 2) {
                i = skip_long(&b, i + 2 + level + 2, level);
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
            i = skip_long(&b, i + level + 2, level);
            out.extend(&b[start..i.min(b.len())]);
            continue;
        }
        // Textos "..." o '...'
        if c == '"' || c == '\'' {
            let start = i;
            i += 1;
            while i < b.len() && b[i] != '\n' {
                if b[i] == '\\' {
                    i += 2;
                    continue;
                }
                if b[i] == c {
                    i += 1;
                    break;
                }
                i += 1;
            }
            out.extend(&b[start..i.min(b.len())]);
            continue;
        }
        if c == '!' && b.get(i + 1) == Some(&'=') {
            out.push_str("~=");
            note("!= → ~=");
            i += 2;
            continue;
        }
        if c == '!' {
            out.push_str("not ");
            note("! → not");
            i += 1;
            while b.get(i) == Some(&' ') {
                i += 1;
            }
            continue;
        }
        if (c == '&' && b.get(i + 1) == Some(&'&')) || (c == '|' && b.get(i + 1) == Some(&'|')) {
            if !space_before(&out) {
                out.push(' ');
            }
            out.push_str(if c == '&' { "and" } else { "or" });
            if !b.get(i + 2).map(|n| n.is_whitespace()).unwrap_or(true) {
                out.push(' ');
            }
            note(if c == '&' { "&& → and" } else { "|| → or" });
            i += 2;
            continue;
        }
        if c == '/' && b.get(i + 1) == Some(&'/') {
            let line_start = out.rsplit('\n').next().map(|l| l.trim().is_empty()).unwrap_or(true);
            if looks_like_comment(&b[i + 2..], line_start, text) {
                out.push_str("--");
                note("comentarios // → --");
                i += 2;
                while i < b.len() && b[i] != '\n' {
                    out.push(b[i]);
                    i += 1;
                }
                continue;
            }
        }
        // x += y  /  x -= y  /  x *= y  /  x /= y
        if "+-*/".contains(c) && b.get(i + 1) == Some(&'=') && b.get(i + 2) != Some(&'=') {
            let line_prefix = out.rsplit(['\n', ';']).next().unwrap_or("").to_string();
            let lv = line_prefix.trim();
            let simple = !lv.is_empty()
                && lv.chars().next().map(|f| f.is_alphabetic() || f == '_').unwrap_or(false)
                && lv.chars().all(|ch| is_ident(ch) || ch == '.' || ch == '[' || ch == ']' || ch == '"' || ch == '\'')
                && !["local", "return", "if", "then", "else", "do"].contains(&lv);
            if simple {
                // Lo de la derecha hasta el fin de la línea (sin comentario).
                let mut j = i + 2;
                let mut rhs = String::new();
                let mut q: Option<char> = None;
                while j < b.len() && b[j] != '\n' {
                    let ch = b[j];
                    if let Some(qq) = q {
                        if ch == '\\' && j + 1 < b.len() {
                            rhs.push(ch);
                            rhs.push(b[j + 1]);
                            j += 2;
                            continue;
                        }
                        if ch == qq {
                            q = None;
                        }
                    } else if ch == '"' || ch == '\'' {
                        q = Some(ch);
                    } else if ch == ';'
                        || (ch == '-' && b.get(j + 1) == Some(&'-'))
                        || (ch == '/' && b.get(j + 1) == Some(&'/') && looks_like_comment(&b[j + 2..], false, text))
                    {
                        break;
                    }
                    rhs.push(ch);
                    j += 1;
                }
                let r = rhs.trim();
                if !r.is_empty() && q.is_none() {
                    let keep = out.len() - line_prefix.len() + line_prefix.trim_end().len();
                    out.truncate(keep);
                    let simple_r = r.chars().all(|ch| is_ident(ch) || ch == '.');
                    let r = if simple_r { r.to_string() } else { format!("({r})") };
                    out.push_str(&format!(" = {lv} {c} {r}"));
                    // Respeta el espacio antes de un comentario que siga.
                    if rhs.ends_with(char::is_whitespace) {
                        out.push(' ');
                    }
                    note("+= → x = x + …");
                    i = j;
                    continue;
                }
            }
        }
        // x++
        if c == '+' && b.get(i + 1) == Some(&'+') {
            let line_prefix = out.rsplit(['\n', ';']).next().unwrap_or("").to_string();
            let lv = line_prefix.trim();
            let mut j = i + 2;
            while j < b.len() && (b[j] == ' ' || b[j] == '\t' || b[j] == ';') {
                j += 1;
            }
            let at_end = j >= b.len() || b[j] == '\n' || (b[j] == '-' && b.get(j + 1) == Some(&'-'));
            let simple = !lv.is_empty() && lv.chars().all(|ch| is_ident(ch) || ch == '.') && !lv.starts_with(|ch: char| ch.is_ascii_digit());
            if simple && at_end {
                let keep = out.len() - line_prefix.len() + line_prefix.trim_end().len();
                out.truncate(keep);
                out.push_str(&format!(" = {lv} + 1"));
                note("x++ → x = x + 1");
                i += 2;
                continue;
            }
        }
        // Palabras
        if is_ident(c) && (i == 0 || !is_ident(b[i - 1])) {
            let start = i;
            while i < b.len() && is_ident(b[i]) {
                i += 1;
            }
            let word: String = b[start..i].iter().collect();
            let after_dot = start > 0 && (b[start - 1] == '.' || b[start - 1] == ':');
            if !after_dot && word == "var" {
                // «var x» nunca es Lua válido; «var = 1» sí (es una variable), ese no se toca.
                let mut j = i;
                while j < b.len() && (b[j] == ' ' || b[j] == '\t') {
                    j += 1;
                }
                if j > i && b.get(j).map(|n| n.is_alphabetic() || *n == '_').unwrap_or(false) {
                    out.push_str("local");
                    note("var → local");
                    continue;
                }
            }
            if else_if && !after_dot && word == "else" {
                let mut j = i;
                while j < b.len() && (b[j] == ' ' || b[j] == '\t') {
                    j += 1;
                }
                if j > i && b[j..].starts_with(&['i', 'f']) && !b.get(j + 2).map(|n| is_ident(*n)).unwrap_or(false) {
                    out.push_str("elseif");
                    note("else if → elseif");
                    i = j + 2;
                    continue;
                }
            }
            out.push_str(&word);
            continue;
        }
        out.push(c);
        i += 1;
    }
    (out, fixes)
}

/// Revisa un script Lua de Psych con un analizador real de LuaJIT.
/// Si tiene errores comunes de Haxe/JS los arregla, pero solo si el resultado queda válido.
pub fn scan_lua(text: &str) -> ScriptScan {
    let mut res = ScriptScan::default();
    let errors = lua_errors(text);
    if errors.is_empty() {
        return res; // Funciona: no se toca.
    }
    // Primero sin «else if → elseif» (puede ser correcto con dos «end»), luego con él.
    for else_if in [false, true] {
        let (fixed, fixes) = lua_rewrite(text, else_if);
        if !fixes.is_empty() && fixed != text && lua_errors(&fixed).is_empty() {
            res.fixed = Some(fixed);
            res.fixes = fixes;
            return res;
        }
    }
    // No se pudo arreglar solo: decimos dónde está el problema.
    for (line, msg) in &errors {
        res.issues.push(format!("Línea {line}: {msg}"));
    }
    let chars: Vec<char> = text.chars().collect();
    let (open, extra) = lua_blocks(&chars);
    if errors.iter().any(|(_, m)| m.contains("end")) || !open.is_empty() {
        for (k, l) in open.iter().rev().take(2) {
            let hint = if k == "repeat" {
                format!("Pista: el «repeat» de la línea {l} no tiene «until»")
            } else {
                format!("Pista: el «{k}» de la línea {l} no tiene su «end»")
            };
            if !res.issues.contains(&hint) {
                res.issues.push(hint);
            }
        }
    }
    if let Some(l) = extra.first() {
        res.issues.push(format!("Pista: «end» de más en la línea {l}"));
    }
    // ¿Qué arreglos ayudarían aunque no basten?
    let (_, fixes) = lua_rewrite(text, false);
    if !fixes.is_empty() {
        res.issues.push(format!("También tiene: {} (se arregla cuando lo demás esté bien)", fixes.join(", ")));
    }
    res
}

// ---------- HScript ----------

/// Revisa llaves/paréntesis de HScript (.hx) y arregla cosas de Lua que se colaron
/// (~= → !=, elseif → else if, local → var, nil → null, -- → //) y «;» que faltan al final de línea.
pub fn scan_hx(text: &str) -> ScriptScan {
    let mut res = ScriptScan::default();
    let (fixed, fixes) = hx_rewrite(text);
    let issues_before = hx_brackets(text);
    if !fixes.is_empty() && fixed != text {
        let issues_after = hx_brackets(&fixed);
        // Solo se guarda si no empeora (las llaves siguen igual de bien).
        if issues_after.len() <= issues_before.len() {
            res.fixes = fixes;
            res.issues = issues_after;
            res.fixed = Some(fixed);
            return res;
        }
    }
    res.issues = issues_before;
    res
}

/// Cuenta líneas y dice si una posición está dentro de texto o comentario (marca por carácter).
fn hx_mask(b: &[char]) -> Vec<u8> {
    // 0 código, 1 texto, 2 comentario
    let mut m = vec![0u8; b.len()];
    let mut i = 0;
    while i < b.len() {
        let c = b[i];
        if c == '/' && b.get(i + 1) == Some(&'/') {
            while i < b.len() && b[i] != '\n' {
                m[i] = 2;
                i += 1;
            }
            continue;
        }
        if c == '/' && b.get(i + 1) == Some(&'*') {
            let s = i;
            i += 2;
            while i + 1 < b.len() && !(b[i] == '*' && b[i + 1] == '/') {
                i += 1;
            }
            i = (i + 2).min(b.len());
            for k in s..i {
                m[k] = 2;
            }
            continue;
        }
        if c == '"' || c == '\'' {
            let s = i;
            i += 1;
            while i < b.len() && b[i] != c {
                if b[i] == '\\' {
                    i += 1;
                }
                i += 1;
            }
            i = (i + 1).min(b.len());
            for k in s..i {
                m[k] = 1;
            }
            continue;
        }
        i += 1;
    }
    m
}

fn hx_brackets(text: &str) -> Vec<String> {
    let b: Vec<char> = text.chars().collect();
    let mask = hx_mask(&b);
    let mut issues = Vec::new();
    let mut stack: Vec<(char, usize)> = Vec::new();
    let mut line = 1usize;
    for (i, c) in b.iter().enumerate() {
        if *c == '\n' {
            line += 1;
        }
        if mask[i] != 0 {
            continue;
        }
        match c {
            '(' | '{' | '[' => stack.push((*c, line)),
            ')' | '}' | ']' => {
                let want = match c {
                    ')' => '(',
                    '}' => '{',
                    _ => '[',
                };
                match stack.pop() {
                    Some((o, _)) if o == want => {}
                    Some((o, l)) => {
                        issues.push(format!("Línea {line}: «{c}» no cierra el «{o}» de la línea {l}"));
                        return issues;
                    }
                    None => {
                        issues.push(format!("Línea {line}: «{c}» de más"));
                        return issues;
                    }
                }
            }
            _ => {}
        }
    }
    if let Some((o, l)) = stack.last() {
        issues.push(format!("Falta cerrar el «{o}» abierto en la línea {l}"));
    }
    // Texto sin cerrar
    let mut line = 1usize;
    let mut i = 0;
    while i < b.len() {
        if b[i] == '\n' {
            line += 1;
        }
        if mask[i] == 1 && (i == 0 || mask[i - 1] != 1) {
            let q = b[i];
            let mut j = i + 1;
            while j < b.len() && mask[j] == 1 {
                j += 1;
            }
            if b[j - 1] != q || j - 1 == i {
                issues.push(format!("Línea {line}: texto sin cerrar (falta {q})"));
                break;
            }
            line += b[i..j].iter().filter(|c| **c == '\n').count();
            i = j;
            continue;
        }
        i += 1;
    }
    issues
}

const HX_NO_SEMI_END: &[&str] = &[
    "return", "var", "final", "new", "else", "if", "for", "while", "do", "try", "switch", "case", "default", "function",
    "import", "package", "in", "cast", "untyped", "static", "public", "private", "override", "inline",
];

fn hx_rewrite(text: &str) -> (String, Vec<String>) {
    let b: Vec<char> = text.chars().collect();
    let mask = hx_mask(&b);
    let mut fixes: Vec<String> = Vec::new();
    let mut note = |what: &str| {
        if !fixes.iter().any(|f| f == what) {
            fixes.push(what.to_string());
        }
    };
    // 1) Palabras y operadores de Lua.
    let mut out: Vec<char> = Vec::with_capacity(b.len());
    let mut omask: Vec<u8> = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        let c = b[i];
        if mask[i] == 0 {
            // -- comentario de Lua al inicio de la línea
            if c == '-' && b.get(i + 1) == Some(&'-') && mask.get(i + 1) == Some(&0) {
                let line_start = out.iter().rev().take_while(|ch| **ch != '\n').all(|ch| ch.is_whitespace());
                let next_ok = b.get(i + 2).map(|n| *n == ' ' || *n == '\n' || n.is_alphabetic()).unwrap_or(true);
                if line_start && next_ok {
                    out.extend(['/', '/']);
                    omask.extend([2, 2]);
                    note("comentarios -- → //");
                    i += 2;
                    while i < b.len() && b[i] != '\n' {
                        out.push(b[i]);
                        omask.push(2);
                        i += 1;
                    }
                    continue;
                }
            }
            if c == '~' && b.get(i + 1) == Some(&'=') {
                out.extend(['!', '=']);
                omask.extend([0, 0]);
                note("~= → !=");
                i += 2;
                continue;
            }
            if is_ident(c) && (i == 0 || !is_ident(b[i - 1])) {
                let start = i;
                while i < b.len() && is_ident(b[i]) && mask[i] == 0 {
                    i += 1;
                }
                let word: String = b[start..i].iter().collect();
                let after_dot = start > 0 && b[start - 1] == '.';
                let next_word = {
                    let mut j = i;
                    while j < b.len() && (b[j] == ' ' || b[j] == '\t') {
                        j += 1;
                    }
                    j > i && b.get(j).map(|n| n.is_alphabetic() || *n == '_').unwrap_or(false)
                };
                let rep: Option<(&str, &str)> = match word.as_str() {
                    "elseif" if !after_dot => Some(("else if", "elseif → else if")),
                    "local" if !after_dot && next_word => Some(("var", "local → var")),
                    "nil" if !after_dot => Some(("null", "nil → null")),
                    _ => None,
                };
                if let Some((r, what)) = rep {
                    out.extend(r.chars());
                    omask.extend(std::iter::repeat(0).take(r.chars().count()));
                    note(what);
                } else {
                    out.extend(word.chars());
                    omask.extend(std::iter::repeat(0).take(word.chars().count()));
                }
                continue;
            }
        }
        out.push(c);
        omask.push(mask[i]);
        i += 1;
    }

    // 2) «;» que faltan al final de una instrucción.
    let lines = split_lines(&out, &omask);
    let mut result = String::with_capacity(out.len() + 16);
    let mut stack: Vec<(char, bool)> = Vec::new(); // (abre, ¿es bloque?)
    let mut prev_code_char = ' ';
    let mut prev_word = String::new();
    let mut added = false;
    for (li, (chars, m)) in lines.iter().enumerate() {
        // Código de la línea sin comentarios
        let code: String = chars.iter().zip(m.iter()).filter(|(_, mm)| **mm != 2).map(|(c, _)| *c).collect();
        let trimmed = code.trim_end().to_string();
        // Llaves de esta línea
        let mut word = String::new();
        for (k, ch) in chars.iter().enumerate() {
            if m[k] != 0 {
                continue;
            }
            if is_ident(*ch) {
                word.push(*ch);
                continue;
            }
            if !word.is_empty() {
                prev_word = std::mem::take(&mut word);
            }
            match ch {
                '{' => {
                    let block = prev_code_char == ')'
                        || prev_code_char == '{'
                        || prev_code_char == '}'
                        || prev_code_char == ';'
                        || prev_code_char == '\n'
                        || ["else", "try", "do", "default"].contains(&prev_word.as_str())
                        || prev_code_char == ':' && stack.last().map(|s| s.1).unwrap_or(true) && prev_word.is_empty();
                    stack.push(('{', block));
                }
                '(' | '[' => stack.push((*ch, false)),
                ')' | '}' | ']' => {
                    stack.pop();
                }
                _ => {}
            }
            if !ch.is_whitespace() {
                prev_code_char = *ch;
                if *ch != '{' && *ch != '}' {
                    prev_word.clear();
                }
            }
        }
        if !word.is_empty() {
            prev_word = word;
            prev_code_char = 'a';
        }
        let in_block = stack.last().map(|s| s.1).unwrap_or(true);
        let mut line_text: String = chars.iter().collect();
        if in_block && needs_semicolon(&trimmed, &lines, li) {
            // Inserta «;» justo después del código (antes del comentario).
            let pos = trimmed.chars().count();
            let mut v: Vec<char> = line_text.chars().collect();
            // Ubicar la posición real (contando solo caracteres que no son comentario)
            let mut seen = 0usize;
            let mut real = v.len();
            for (k, mm) in m.iter().enumerate() {
                if *mm == 2 {
                    continue;
                }
                seen += 1;
                if seen == pos {
                    real = k + 1;
                    break;
                }
            }
            v.insert(real.min(v.len()), ';');
            line_text = v.into_iter().collect();
            added = true;
            prev_code_char = ';';
        }
        result.push_str(&line_text);
    }
    if added {
        note("«;» que faltaban");
    }
    (result, fixes)
}

fn split_lines(out: &[char], omask: &[u8]) -> Vec<(Vec<char>, Vec<u8>)> {
    let mut lines = Vec::new();
    let mut cur = Vec::new();
    let mut cm = Vec::new();
    for (c, m) in out.iter().zip(omask.iter()) {
        cur.push(*c);
        cm.push(*m);
        if *c == '\n' {
            lines.push((std::mem::take(&mut cur), std::mem::take(&mut cm)));
        }
    }
    if !cur.is_empty() {
        lines.push((cur, cm));
    }
    lines
}

/// ¿A esta línea le falta «;»? (solo casos claros)
fn needs_semicolon(code: &str, lines: &[(Vec<char>, Vec<u8>)], li: usize) -> bool {
    let t = code.trim();
    if t.is_empty() || t.starts_with('@') || t.starts_with('#') || t.starts_with('}') && t.len() == 1 {
        return false;
    }
    let last = t.chars().last().unwrap();
    if !(last == ')' || last == ']' || last == '"' || last == '\'' || is_ident(last)) {
        return false;
    }
    // El paréntesis/corchete de la línea debe cerrar en la misma línea.
    let (mut p, mut s, mut q) = (0i32, 0i32, None::<char>);
    for ch in t.chars() {
        if let Some(qq) = q {
            if ch == qq {
                q = None;
            }
            continue;
        }
        match ch {
            '"' | '\'' => q = Some(ch),
            '(' => p += 1,
            ')' => p -= 1,
            '[' => s += 1,
            ']' => s -= 1,
            '{' | '}' => return false,
            _ => {}
        }
    }
    if p != 0 || s != 0 {
        return false;
    }
    let first_word: String = t.chars().take_while(|c| is_ident(*c)).collect();
    if ["if", "for", "while", "else", "function", "switch", "case", "default", "catch", "try", "do", "class", "typedef", "enum"].contains(&first_word.as_str()) {
        return false;
    }
    if t.starts_with("} else") || t.starts_with("}else") {
        return false;
    }
    let last_word: String = t.chars().rev().take_while(|c| is_ident(*c)).collect::<String>().chars().rev().collect();
    if HX_NO_SEMI_END.contains(&last_word.as_str()) {
        return false;
    }
    // La siguiente línea con código debe empezar una instrucción nueva.
    for (chars, m) in lines.iter().skip(li + 1) {
        let next: String = chars.iter().zip(m.iter()).filter(|(_, mm)| **mm != 2).map(|(c, _)| *c).collect();
        let n = next.trim();
        if n.is_empty() {
            continue;
        }
        let f = n.chars().next().unwrap();
        if !(f.is_alphabetic() || f == '_') {
            return f == '}';
        }
        let w: String = n.chars().take_while(|c| is_ident(*c)).collect();
        return !["else", "catch", "in", "is"].contains(&w.as_str());
    }
    false
}

// ---------- XML de spritesheets ----------

/// Devuelve (arreglado, avisos, imagen, qué se arregló).
pub fn scan_xml(text: &str) -> (Option<String>, Vec<String>, Option<String>, Vec<String>) {
    let mut issues = Vec::new();
    let mut fixes = Vec::new();
    let mut t = text.to_string();
    if t.contains("<TextureAtlas") {
        // <SubTexture ...> sin "/>" (y sin </SubTexture>)
        if !t.contains("</SubTexture>") {
            let mut out = String::with_capacity(t.len() + 32);
            let mut rest = t.as_str();
            let mut count = 0;
            while let Some(p) = rest.find("<SubTexture") {
                out.push_str(&rest[..p]);
                let tail = &rest[p..];
                match tail.find('>') {
                    Some(gt) => {
                        let tag = &tail[..gt];
                        let next_lt = tail[1..].find('<').map(|x| x + 1).unwrap_or(usize::MAX);
                        if gt < next_lt && !tag.trim_end().ends_with('/') {
                            out.push_str(tag.trim_end());
                            out.push_str("/>");
                            count += 1;
                        } else {
                            out.push_str(&tail[..=gt]);
                        }
                        rest = &tail[gt + 1..];
                    }
                    None => {
                        out.push_str(tail);
                        rest = "";
                    }
                }
            }
            out.push_str(rest);
            if count > 0 {
                t = out;
                fixes.push(format!("{count} animación(es) sin «/>»"));
            }
        }
        if !t.contains("</TextureAtlas>") {
            t = t.trim_end().to_string();
            t.push_str("\n</TextureAtlas>\n");
            fixes.push("faltaba </TextureAtlas>".to_string());
        }
        if !t.contains("<SubTexture") {
            issues.push("El XML no tiene animaciones (SubTexture)".to_string());
        } else {
            // Animaciones sin medidas
            let missing = t
                .split("<SubTexture")
                .skip(1)
                .filter(|s| {
                    let tag = s.split('>').next().unwrap_or("");
                    !(tag.contains("width=") && tag.contains("height=") && tag.contains("x=") && tag.contains("y="))
                })
                .count();
            if missing > 0 {
                issues.push(format!("{missing} animación(es) sin x, y, width o height: pueden verse mal"));
            }
        }
    }
    let image = text
        .find("imagePath=\"")
        .map(|i| &text[i + 11..])
        .and_then(|r| r.find('"').map(|j| r[..j].to_string()));
    let fixed = if fixes.is_empty() { None } else { Some(t) };
    (fixed, issues, image, fixes)
}

// ---------- Archivos binarios ----------

/// Revisa el inicio (64 bytes) y el final (12 bytes) del archivo.
pub fn check_binary(ext: &str, head: &[u8], tail: &[u8], size: u64) -> Option<(&'static str, String)> {
    if size == 0 {
        return Some(("bad", "Archivo vacío (0 bytes)".into()));
    }
    match ext {
        "png" => {
            if head.starts_with(b"\x89PNG\r\n\x1a\n") {
                // Una imagen cortada (se bajó a medias) no tiene IEND al final.
                if size > 64 && !tail.windows(4).any(|w| w == b"IEND") {
                    return Some(("bad", "Imagen PNG incompleta (se cortó al copiarla o descargarla)".into()));
                }
                None
            } else if head.starts_with(&[0xFF, 0xD8]) {
                Some(("warn", "Es un JPG con extensión .png; algunos motores no lo cargan".into()))
            } else if head.len() >= 12 && &head[0..4] == b"RIFF" && &head[8..12] == b"WEBP" {
                Some(("bad", "Es una imagen WEBP con extensión .png: el juego no la carga".into()))
            } else if head.starts_with(b"GIF8") {
                Some(("bad", "Es un GIF con extensión .png: el juego no lo carga".into()))
            } else {
                Some(("bad", "PNG dañado o no es una imagen".into()))
            }
        }
        "ogg" => {
            if head.starts_with(b"OggS") {
                if head.windows(8).any(|w| w == b"OpusHead") {
                    Some(("warn", "OGG en formato Opus: muchos motores solo leen Vorbis y no va a sonar".into()))
                } else {
                    None
                }
            } else if head.starts_with(b"ID3") || head.starts_with(&[0xFF, 0xFB]) || head.starts_with(&[0xFF, 0xF3]) || head.starts_with(&[0xFF, 0xF2]) {
                Some(("bad", "Es un MP3 renombrado a .ogg: no va a sonar (conviértelo a OGG)".into()))
            } else if head.starts_with(b"RIFF") {
                Some(("bad", "Es un WAV renombrado a .ogg: no va a sonar (conviértelo a OGG)".into()))
            } else if head.len() >= 8 && &head[4..8] == b"ftyp" {
                Some(("bad", "Es un M4A/MP4 renombrado a .ogg: no va a sonar".into()))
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

fn read_head_tail(path: &Path, size: u64) -> (Vec<u8>, Vec<u8>) {
    use std::io::{Read, Seek, SeekFrom};
    let Ok(mut f) = fs::File::open(path) else { return (Vec::new(), Vec::new()) };
    let mut head = vec![0u8; 64];
    let n = f.read(&mut head).unwrap_or(0);
    head.truncate(n);
    let mut tail = vec![0u8; 16];
    let mut m = 0;
    if size > 16 && f.seek(SeekFrom::End(-16)).is_ok() {
        m = f.read(&mut tail).unwrap_or(0);
    }
    tail.truncate(m);
    (head, tail)
}

pub fn check_dir(dir: &Path, fix: bool, backup_dir: &Path) -> RepairReport {
    let mut rep = RepairReport::default();
    let mut stack = vec![(dir.to_path_buf(), String::new())];
    let push = |rep: &mut RepairReport, level: &str, path: &str, text: String| {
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
                    let (head, tail) = read_head_tail(&path, size);
                    if let Some((lvl, t)) = check_binary(&ext, &head, &tail, size) {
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
                    if std::str::from_utf8(&bytes).is_err() && ext != "xml" {
                        push(&mut rep, "warn", &r, "Tiene caracteres raros (no es UTF-8); los acentos pueden verse mal".into());
                    }
                    let text = String::from_utf8_lossy(&bytes).to_string();
                    let write_fix = |rep: &mut RepairReport, new_text: &str, what: String| {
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
                            for (n, i) in s.issues.iter().take(4).enumerate() {
                                push(&mut rep, if n == 0 { "bad" } else { "warn" }, &r, i.clone());
                            }
                        }
                        "xml" => {
                            let (fixed, issues, image, fixes) = scan_xml(&text);
                            if let Some(f) = fixed {
                                write_fix(&mut rep, &f, format!("XML: {}", fixes.join(", ")));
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
                            if let Some(fixed) = &s.fixed {
                                write_fix(&mut rep, fixed, format!("HScript: {}", s.fixes.join(", ")));
                            }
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn valid_lua_is_untouched() {
        let src = "function onCreate()\n  local a = 5 -- hola // no\n  if a ~= 2 then print('a != b && c') end\nend\n";
        let s = scan_lua(src);
        assert!(s.fixed.is_none() && s.issues.is_empty(), "{s:?}");
    }

    #[test]
    fn lua_fixes_haxe_habits() {
        let src = "function onUpdate(elapsed)\n  var x = 1\n  if x != 2 && !done then\n    x += 1 // sumar\n    count++\n  end\nend\n";
        let s = scan_lua(src);
        let f = s.fixed.expect("debería arreglarse");
        assert!(lua_errors(&f).is_empty());
        assert!(f.contains("local x = 1"));
        assert!(f.contains("x ~= 2 and not done"));
        assert!(f.contains("x = x + 1 -- sumar"));
        assert!(f.contains("count = count + 1"));
    }

    #[test]
    fn lua_else_if() {
        let src = "function a()\n  if x then\n    y()\n  else if z then\n    w()\n  end\nend\n";
        let s = scan_lua(src);
        let f = s.fixed.expect("else if");
        assert!(f.contains("elseif z then"));
    }

    #[test]
    fn lua_compound_with_expression() {
        let src = "local t = {}\nt.speed *= 2 + y\n";
        let s = scan_lua(src);
        assert_eq!(s.fixed.as_deref(), Some("local t = {}\nt.speed = t.speed * (2 + y)\n"));
    }

    #[test]
    fn lua_unfixable_reports_line() {
        let src = "function onCreate()\n  if a then\n    b()\n\nfunction other()\nend\n";
        let s = scan_lua(src);
        assert!(s.fixed.is_none());
        assert!(!s.issues.is_empty());
        assert!(s.issues.iter().any(|i| i.contains("línea 2") || i.contains("línea 1")), "{:?}", s.issues);
    }

    #[test]
    fn lua_floor_division_not_treated_as_comment() {
        let src = "local x = a // 2\n";
        let s = scan_lua(src);
        assert!(s.fixed.is_none());
        assert!(!s.issues.is_empty());
    }

    #[test]
    fn real_psych_lua_untouched() {
        let src = r#"--[[ Script de ejemplo
  con != y && dentro del comentario ]]
local shake = {intensity = 0x10, time = 1e-2, list = {1, 2, 3,}}
local function lerp(a, b, t) return a + (b - a) * t end

function onCreatePost()
    makeLuaSprite('bg', 'stages/bg', -600, -300)
    setScrollFactor('bg', 0.9, 0.9)
    addLuaSprite('bg', false)
    for i = 1, #shake.list do
        debugPrint("i != " .. i .. ' // ok')
    end
    local s = [==[texto [[largo]] ]==]
end

function onStepHit()
    if curStep % 4 == 0 and not botPlay then
        triggerEvent('Add Camera Zoom', 0.015, 0.03)
    elseif curStep == 128 then
        doTweenAlpha('bgFade', 'bg', 0, 1, 'linear')
    end
    while false do break end
    repeat local x = 1 until true
    for k, v in pairs(shake) do if type(v) == 'table' then goto continue end ::continue:: end
end

function onEvent(name, v1, v2, ...)
    local args = {...}
    return Function_Continue
end
"#;
        let s = scan_lua(src);
        assert!(s.fixed.is_none() && s.issues.is_empty(), "{s:?}");
    }

    #[test]
    fn lua_floor_div_with_variable_kept() {
        let src = "local b = 2\nlocal y = a // b\nprint(b)\n".replace("\\n", "\n");
        let s = scan_lua(&src);
        assert!(s.fixed.is_none(), "{:?}", s.fixed);
    }

    #[test]
    fn json_fixes() {
        let (f, ch) = fix_json("{\n \"a\": 1,\n \"b\": [1,2,],\n}");
        assert!(serde_json::from_str::<serde_json::Value>(&f).is_ok(), "{f}");
        assert!(ch.contains(&"comas de más"));
        let (f, ch) = fix_json("{\n \"a\": 1\n \"b\": \"x\"\n \"c\": true\n \"d\": {}\n}");
        assert!(serde_json::from_str::<serde_json::Value>(&f).is_ok(), "{f}");
        assert!(ch.contains(&"comas que faltaban"));
        // Un JSON válido no cambia.
        let ok = "{\"song\": {\"notes\": [[1, 2], [3]], \"speed\": -1.5e2, \"ok\": false}}";
        assert_eq!(fix_json(ok).0, ok);
    }

    #[test]
    fn hx_fixes_lua_habits_and_semicolons() {
        let src = "function onCreate() {\n  local x = nil\n  if (x ~= null) {\n    trace('hola')\n  } elseif (y) {\n    foo(1, 2)\n  }\n  var arr = [\n    1,\n    2\n  ];\n  return\n}\n";
        let s = scan_hx(src);
        let f = s.fixed.expect("hx");
        assert!(f.contains("var x = null;"), "{f}");
        assert!(f.contains("x != null"));
        assert!(f.contains("trace('hola');"));
        assert!(f.contains("} else if (y)"));
        assert!(f.contains("foo(1, 2);"));
        assert!(f.contains("    2\n"), "no debe tocar arreglos: {f}");
        assert!(f.contains("  return\n"), "no debe tocar return: {f}");
        assert!(s.issues.is_empty(), "{:?}", s.issues);
    }

    #[test]
    fn hx_valid_untouched() {
        let src = "import flixel.FlxG;\n\nfunction onCreatePost() {\n  var s = new FlxSprite(0, 0);\n  s.makeGraphic(10, 10, 0xFFFFFFFF); // ok\n  add(s);\n  var o = {a: 1, b: 'x'};\n  for (i in 0...3) {\n    trace(i);\n  }\n}\n";
        let s = scan_hx(src);
        assert!(s.fixed.is_none(), "{:?}", s.fixed);
        assert!(s.issues.is_empty());
    }

    #[test]
    fn xml_fix_unclosed() {
        let src = "<?xml version=\"1.0\"?>\n<TextureAtlas imagePath=\"bf.png\">\n  <SubTexture name=\"idle0000\" x=\"0\" y=\"0\" width=\"10\" height=\"10\">\n  <SubTexture name=\"idle0001\" x=\"0\" y=\"0\" width=\"10\" height=\"10\"/>\n";
        let (f, _, img, fixes) = scan_xml(src);
        let f = f.unwrap();
        assert!(f.contains("height=\"10\"/>\n  <SubTexture name=\"idle0001\""));
        assert!(f.trim_end().ends_with("</TextureAtlas>"));
        assert_eq!(img.as_deref(), Some("bf.png"));
        assert_eq!(fixes.len(), 2);
    }

    #[test]
    fn png_truncated() {
        let head = b"\x89PNG\r\n\x1a\n0000";
        assert!(check_binary("png", head, b"xxxxIEND\xaeB`\x82", 1000).is_none());
        assert!(check_binary("png", head, b"0000000000000000", 1000).is_some());
    }
}
