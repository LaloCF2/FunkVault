//! Manejo de `modsList.txt` de Psych Engine (y derivados: P-Slice, NovaFlare, JS Engine).
//!
//! Formato (una línea por mod, en orden de prioridad):
//!     Nombre del mod|1   ← activado
//!     Otro mod|0         ← desactivado
//! Se respetan todas las líneas existentes, aunque el mod ya no esté.

use std::fs;
use std::path::{Path, PathBuf};

pub const FILE: &str = "modsList.txt";

#[derive(Debug, Clone, PartialEq)]
pub struct Line {
    pub name: String,
    pub enabled: bool,
}

pub fn path(engine: &Path) -> PathBuf {
    engine.join(FILE)
}

pub fn parse(text: &str) -> Vec<Line> {
    text.lines()
        .map(|l| l.trim_end_matches('\r'))
        .filter(|l| !l.trim().is_empty())
        .map(|l| match l.rfind('|') {
            Some(i) => Line {
                name: l[..i].to_string(),
                enabled: l[i + 1..].trim() != "0",
            },
            None => Line { name: l.to_string(), enabled: true },
        })
        .collect()
}

pub fn render(lines: &[Line]) -> String {
    lines
        .iter()
        .map(|l| format!("{}|{}", l.name, if l.enabled { 1 } else { 0 }))
        .collect::<Vec<_>>()
        .join("\n")
}

pub fn read(engine: &Path) -> Vec<Line> {
    fs::read_to_string(path(engine)).map(|t| parse(&t)).unwrap_or_default()
}

pub fn write(engine: &Path, lines: &[Line]) -> Result<(), String> {
    fs::write(path(engine), render(lines)).map_err(|e| format!("No se pudo guardar modsList.txt: {e}"))
}

/// Estado de un mod según la lista (None si no aparece).
pub fn state_of(lines: &[Line], name: &str) -> Option<bool> {
    lines.iter().find(|l| l.name == name).map(|l| l.enabled)
}

/// Marca un mod como activado/desactivado (lo agrega al final si no está).
pub fn set(lines: &mut Vec<Line>, name: &str, enabled: bool) {
    match lines.iter_mut().find(|l| l.name == name) {
        Some(l) => l.enabled = enabled,
        None => lines.push(Line { name: name.to_string(), enabled }),
    }
}

pub fn remove(lines: &mut Vec<Line>, name: &str) {
    lines.retain(|l| l.name != name);
}

pub fn rename(lines: &mut Vec<Line>, old: &str, new: &str) {
    for l in lines.iter_mut() {
        if l.name == old {
            l.name = new.to_string();
        }
    }
}

/// Sube (-1) o baja (+1) un mod en la lista de prioridad.
/// `present` es la lista de mods que existen, para agregar los que falten.
pub fn shift(lines: &mut Vec<Line>, name: &str, delta: i32, present: &[String]) {
    for p in present {
        if !lines.iter().any(|l| &l.name == p) {
            lines.push(Line { name: p.clone(), enabled: true });
        }
    }
    // Solo nos movemos entre mods que existen, para que el cambio se note.
    let visible: Vec<usize> = lines
        .iter()
        .enumerate()
        .filter(|(_, l)| present.contains(&l.name))
        .map(|(i, _)| i)
        .collect();
    let Some(pos) = visible.iter().position(|&i| lines[i].name == name) else { return };
    let target = pos as i32 + delta;
    if target < 0 || target as usize >= visible.len() {
        return;
    }
    lines.swap(visible[pos], visible[target as usize]);
}

/// Pone los mods en el orden dado (los que no vienen en `order` se quedan al final, en su orden).
pub fn reorder(lines: &mut Vec<Line>, order: &[String]) {
    for name in order {
        if !lines.iter().any(|l| &l.name == name) {
            lines.push(Line { name: name.clone(), enabled: true });
        }
    }
    let mut out: Vec<Line> = order.iter().filter_map(|n| lines.iter().find(|l| &l.name == n).cloned()).collect();
    for l in lines.iter() {
        if !order.contains(&l.name) {
            out.push(l.clone());
        }
    }
    *lines = out;
}

/// ¿Este motor usa modsList.txt? (familia Psych o ya tiene el archivo).
pub fn engine_uses(engine: &Path) -> bool {
    if path(engine).exists() {
        return true;
    }
    let name = engine
        .file_name()
        .map(|n| n.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    name.contains("psych") || name.contains("slice") || name.contains("nova") || name.contains("jsengine")
}

/// Aplica un cambio a la lista del motor (solo si el motor la usa).
pub fn update(engine: &Path, f: impl FnOnce(&mut Vec<Line>)) -> Result<(), String> {
    if !engine_uses(engine) {
        return Ok(());
    }
    let mut lines = read(engine);
    f(&mut lines);
    write(engine, &lines)
}

#[cfg(test)]
mod reorder_tests {
    use super::*;

    #[test]
    fn reorder_keeps_state_and_extras() {
        let mut l = parse("A|1\nB|0\nC|1\nGone|0");
        reorder(&mut l, &["C".into(), "A".into(), "B".into()]);
        assert_eq!(render(&l), "C|1\nA|1\nB|0\nGone|0");
    }
}
