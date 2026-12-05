//! Papelera de FunkVault: lo que borras se mueve a FunkVault/Papelera y se puede regresar
//! (botón "Deshacer" o desde la pantalla Papelera). Se vacía sola después de unos días.
//!
//! Cada cosa borrada vive en su carpeta:
//!     Papelera/<id>/item        ← el mod o archivo tal cual
//!     Papelera/<id>/info.json   ← de dónde vino (para regresarlo a su lugar)

use crate::{engines, library, logs, modslist, util};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct TrashEntry {
    pub id: String,
    /// "mod" | "file"
    pub kind: String,
    pub title: String,
    pub original: String,
    pub deleted_at: u64,
    pub size: u64,
    pub is_dir: bool,
    // Solo mods
    #[serde(default)]
    pub engine_path: String,
    #[serde(default)]
    pub folder: String,
    #[serde(default)]
    pub mod_id: String,
    #[serde(default)]
    pub in_disabled: bool,
    /// Posición y estado que tenía en modsList.txt (para regresarlo igual).
    #[serde(default)]
    pub list_index: Option<usize>,
    #[serde(default)]
    pub list_enabled: Option<bool>,
}

fn size_of(p: &Path) -> u64 {
    if p.is_dir() {
        crate::tools::tree_stats(p).0
    } else {
        fs::metadata(p).map(|m| m.len()).unwrap_or(0)
    }
}

/// Mueve (o copia y borra, si está en otra memoria).
fn move_path(from: &Path, to: &Path) -> Result<(), String> {
    if let Some(parent) = to.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("No se pudo crear {}: {e}", parent.display()))?;
    }
    if fs::rename(from, to).is_ok() {
        return Ok(());
    }
    if from.is_dir() {
        engines::copy_dir(from, to).map_err(|e| format!("No se pudo mover: {e}"))?;
        fs::remove_dir_all(from).map_err(|e| format!("Se copió pero no se pudo quitar el original: {e}"))?;
    } else {
        fs::copy(from, to).map_err(|e| format!("No se pudo mover: {e}"))?;
        fs::remove_file(from).map_err(|e| format!("Se copió pero no se pudo quitar el original: {e}"))?;
    }
    Ok(())
}

fn new_id(title: &str) -> String {
    let clean: String = util::clean_file_name(title).chars().take(40).collect();
    format!("{}-{}", util::now_ms(), clean.replace(' ', "_"))
}

fn write_info(dir: &Path, e: &TrashEntry) -> Result<(), String> {
    let text = serde_json::to_string_pretty(e).map_err(|e| e.to_string())?;
    fs::write(dir.join("info.json"), text).map_err(|e| format!("No se pudo guardar la papelera: {e}"))
}

fn check_trash(dir: &str) -> Result<PathBuf, String> {
    library::check_inside(&format!("{dir}/"))?;
    let p = PathBuf::from(dir);
    fs::create_dir_all(&p).map_err(|e| format!("No se pudo crear la papelera: {e}"))?;
    Ok(p)
}

fn check_id(id: &str) -> Result<(), String> {
    if id.is_empty() || id.contains('/') || id.contains('\\') || id.contains("..") {
        return Err("Elemento no válido".into());
    }
    Ok(())
}

/// Manda un mod a la papelera (y lo quita de modsList.txt, recordando su lugar).
pub fn trash_mod_impl(engine: &Path, folder: &str, mod_id: &str, in_disabled: bool, trash: &Path, title: &str) -> Result<TrashEntry, String> {
    engines::check_folder(folder)?;
    util::safe_name(mod_id)?;
    let src = engines::mod_dir(engine, folder, mod_id, in_disabled);
    if !src.is_dir() {
        return Err(format!("No se encontró el mod {mod_id}"));
    }
    let (mut list_index, mut list_enabled) = (None, None);
    let uses = folder == "mods" && modslist::engine_uses(engine);
    if uses {
        let lines = modslist::read(engine);
        if let Some(i) = lines.iter().position(|l| l.name == mod_id) {
            list_index = Some(i);
            list_enabled = Some(lines[i].enabled);
        }
    }
    let id = new_id(if title.is_empty() { mod_id } else { title });
    let dir = trash.join(&id);
    let entry = TrashEntry {
        id: id.clone(),
        kind: "mod".into(),
        title: if title.is_empty() { mod_id.to_string() } else { title.to_string() },
        original: src.to_string_lossy().to_string(),
        deleted_at: util::now_ms(),
        size: size_of(&src),
        is_dir: true,
        engine_path: engine.to_string_lossy().to_string(),
        folder: folder.to_string(),
        mod_id: mod_id.to_string(),
        in_disabled,
        list_index,
        list_enabled,
    };
    fs::create_dir_all(&dir).map_err(|e| format!("No se pudo crear la papelera: {e}"))?;
    write_info(&dir, &entry)?;
    if let Err(e) = move_path(&src, &dir.join("item")) {
        let _ = fs::remove_dir_all(&dir);
        return Err(e);
    }
    if uses {
        modslist::update(engine, |l| modslist::remove(l, mod_id))?;
    }
    logs::info(&format!("A la papelera: {mod_id}"));
    Ok(entry)
}

pub fn restore_impl(trash: &Path, id: &str) -> Result<TrashEntry, String> {
    check_id(id)?;
    let dir = trash.join(id);
    let text = fs::read_to_string(dir.join("info.json")).map_err(|_| "Ya no está en la papelera".to_string())?;
    let mut entry: TrashEntry = serde_json::from_str(&text).map_err(|e| format!("Papelera dañada: {e}"))?;
    let item = dir.join("item");
    if !item.exists() {
        return Err("Ya no está en la papelera".into());
    }
    let mut to = PathBuf::from(&entry.original);
    // Si ya hay algo con ese nombre, se regresa con otro nombre.
    if to.exists() {
        let parent = to.parent().map(Path::to_path_buf).unwrap_or_default();
        let name = to.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
        let (stem, ext) = match (entry.is_dir, name.rfind('.')) {
            (false, Some(i)) if i > 0 => (name[..i].to_string(), name[i..].to_string()),
            _ => (name.clone(), String::new()),
        };
        let mut n = 1;
        loop {
            let cand = parent.join(format!("{stem} (restaurado{}){ext}", if n > 1 { format!(" {n}") } else { String::new() }));
            if !cand.exists() {
                to = cand;
                break;
            }
            n += 1;
        }
    }
    move_path(&item, &to)?;
    let _ = fs::remove_dir_all(&dir);
    if entry.kind == "mod" {
        let engine = PathBuf::from(&entry.engine_path);
        let new_id = to.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
        if entry.folder == "mods" && !entry.in_disabled && modslist::engine_uses(&engine) {
            let idx = entry.list_index;
            let enabled = entry.list_enabled.unwrap_or(true);
            modslist::update(&engine, |l| {
                modslist::remove(l, &new_id);
                let at = idx.unwrap_or(l.len()).min(l.len());
                l.insert(at, modslist::Line { name: new_id.clone(), enabled });
            })?;
        }
        entry.mod_id = new_id;
    }
    entry.original = to.to_string_lossy().to_string();
    logs::info(&format!("Regresado de la papelera: {}", entry.title));
    Ok(entry)
}

pub fn list_impl(trash: &Path, keep_days: u64) -> Vec<TrashEntry> {
    let mut out = Vec::new();
    let now = util::now_ms();
    let Ok(rd) = fs::read_dir(trash) else { return out };
    for e in rd.flatten() {
        let dir = e.path();
        let Ok(text) = fs::read_to_string(dir.join("info.json")) else {
            // Carpeta rara (quedó a medias): si no tiene item, se limpia.
            if !dir.join("item").exists() {
                let _ = fs::remove_dir_all(&dir);
            }
            continue;
        };
        let Ok(entry) = serde_json::from_str::<TrashEntry>(&text) else { continue };
        if keep_days > 0 && now.saturating_sub(entry.deleted_at) > keep_days * 86_400_000 {
            let _ = fs::remove_dir_all(&dir);
            logs::info(&format!("Papelera: se vació «{}» (más de {keep_days} días)", entry.title));
            continue;
        }
        out.push(entry);
    }
    out.sort_by(|a, b| b.deleted_at.cmp(&a.deleted_at));
    out
}

#[tauri::command]
pub async fn trash_mod(
    engine_path: String,
    folder: String,
    mod_id: String,
    in_disabled: bool,
    trash_dir: String,
    title: String,
) -> Result<TrashEntry, String> {
    let trash = check_trash(&trash_dir)?;
    tauri::async_runtime::spawn_blocking(move || {
        trash_mod_impl(Path::new(&engine_path), &folder, &mod_id, in_disabled, &trash, &title)
    })
    .await
    .map_err(|e| format!("Error interno: {e}"))?
}

/// Manda cualquier archivo o carpeta a la papelera (lo usa también el explorador).
pub fn trash_path_impl(path: &str, trash: &Path) -> Result<TrashEntry, String> {
    {
        let path = path.to_string();
        let src = PathBuf::from(&path);
        if !src.exists() {
            return Err("El archivo ya no existe".to_string());
        }
        let title = src.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
        let id = new_id(&title);
        let dir = trash.join(&id);
        let entry = TrashEntry {
            id,
            kind: "file".into(),
            title,
            original: path.clone(),
            deleted_at: util::now_ms(),
            size: size_of(&src),
            is_dir: src.is_dir(),
            ..Default::default()
        };
        fs::create_dir_all(&dir).map_err(|e| format!("No se pudo crear la papelera: {e}"))?;
        write_info(&dir, &entry)?;
        if let Err(e) = move_path(&src, &dir.join("item")) {
            let _ = fs::remove_dir_all(&dir);
            return Err(e);
        }
        logs::info(&format!("A la papelera: {path}"));
        Ok(entry)
    }
}

/// Manda un archivo de FunkVault/Descargas (o Exportados) a la papelera.
#[tauri::command]
pub async fn trash_file(path: String, trash_dir: String) -> Result<TrashEntry, String> {
    library::check_inside(&path)?;
    let trash = check_trash(&trash_dir)?;
    tauri::async_runtime::spawn_blocking(move || trash_path_impl(&path, &trash))
        .await
        .map_err(|e| format!("Error interno: {e}"))?
}

pub(crate) fn trash_dir_checked(dir: &str) -> Result<PathBuf, String> {
    check_trash(dir)
}

#[tauri::command]
pub async fn restore_trash(trash_dir: String, id: String) -> Result<TrashEntry, String> {
    let trash = check_trash(&trash_dir)?;
    tauri::async_runtime::spawn_blocking(move || restore_impl(&trash, &id))
        .await
        .map_err(|e| format!("Error interno: {e}"))?
}

#[tauri::command]
pub async fn list_trash(trash_dir: String, keep_days: u64) -> Result<Vec<TrashEntry>, String> {
    let trash = check_trash(&trash_dir)?;
    tauri::async_runtime::spawn_blocking(move || list_impl(&trash, keep_days))
        .await
        .map_err(|e| format!("Error interno: {e}"))
}

/// Borra para siempre uno (id) o todos (id vacío).
#[tauri::command]
pub async fn purge_trash(trash_dir: String, id: String) -> Result<u32, String> {
    let trash = check_trash(&trash_dir)?;
    tauri::async_runtime::spawn_blocking(move || {
        let mut n = 0;
        if id.is_empty() {
            if let Ok(rd) = fs::read_dir(&trash) {
                for e in rd.flatten() {
                    if fs::remove_dir_all(e.path()).is_ok() {
                        n += 1;
                    }
                }
            }
            logs::info("Papelera vaciada");
        } else {
            check_id(&id)?;
            fs::remove_dir_all(trash.join(&id)).map_err(|e| format!("No se pudo borrar: {e}"))?;
            n = 1;
        }
        Ok(n)
    })
    .await
    .map_err(|e| format!("Error interno: {e}"))?
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn trash_and_restore_mod_keeps_list_position() {
        let base = std::env::temp_dir().join(format!("fvtrash-{}", util::now_ms()));
        let engine = base.join(".PsychEngine");
        let trash = base.join("FunkVault/Papelera");
        for m in ["A", "B", "C"] {
            fs::create_dir_all(engine.join("mods").join(m)).unwrap();
            fs::write(engine.join("mods").join(m).join("pack.json"), "{}").unwrap();
        }
        fs::write(engine.join("modsList.txt"), "A|1\nB|0\nC|1").unwrap();
        let e = trash_mod_impl(&engine, "mods", "B", false, &trash, "Mod B").unwrap();
        assert!(!engine.join("mods/B").exists());
        assert_eq!(fs::read_to_string(engine.join("modsList.txt")).unwrap(), "A|1\nC|1");
        assert_eq!(list_impl(&trash, 7).len(), 1);
        let r = restore_impl(&trash, &e.id).unwrap();
        assert_eq!(r.mod_id, "B");
        assert!(engine.join("mods/B/pack.json").exists());
        assert_eq!(fs::read_to_string(engine.join("modsList.txt")).unwrap(), "A|1\nB|0\nC|1");
        assert!(list_impl(&trash, 7).is_empty());
        let _ = fs::remove_dir_all(&base);
    }
}
