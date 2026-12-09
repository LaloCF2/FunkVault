//! Biblioteca de descargas (/storage/emulated/0/FunkVault/Descargas)
//! y exportar mods a .zip (/storage/emulated/0/FunkVault/Exportados).

use crate::{logs, util};
use serde::Serialize;
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

#[derive(Serialize)]
pub struct LibraryItem {
    pub name: String,
    pub path: String,
    pub size: u64,
    /// Milisegundos desde 1970.
    pub modified: u64,
    /// zip | 7z | rar | apk | folder | other
    pub kind: String,
}

fn kind_of(path: &Path) -> String {
    if path.is_dir() {
        return "folder".into();
    }
    let l = path.to_string_lossy().to_lowercase();
    for ext in ["zip", "7z", "rar", "apk"] {
        if l.ends_with(&format!(".{ext}")) {
            return ext.into();
        }
    }
    "other".into()
}

pub(crate) fn dir_size(p: &Path) -> u64 {
    let Ok(rd) = fs::read_dir(p) else { return 0 };
    rd.flatten()
        .map(|e| {
            let path = e.path();
            if path.is_dir() {
                dir_size(&path)
            } else {
                e.metadata().map(|m| m.len()).unwrap_or(0)
            }
        })
        .sum()
}

/// ¿Está dentro de la carpeta de FunkVault? (la normal, la oculta .FunkVault o la de Android/data|obb|media)
pub(crate) fn in_funkvault(path: &str) -> bool {
    path.contains("/FunkVault/") || path.contains("/.FunkVault/")
}

/// Solo se permite tocar archivos dentro de una carpeta FunkVault.
pub(crate) fn check_inside(path: &str) -> Result<(), String> {
    if in_funkvault(path) && !path.contains("..") {
        Ok(())
    } else {
        Err("Ruta no permitida".into())
    }
}

#[tauri::command]
pub async fn list_downloads(dir: String) -> Result<Vec<LibraryItem>, String> {
    check_inside(&format!("{dir}/"))?;
    tauri::async_runtime::spawn_blocking(move || {
        let d = PathBuf::from(&dir);
        let _ = fs::create_dir_all(&d);
        let mut items: Vec<LibraryItem> = fs::read_dir(&d)
            .map(|rd| {
                rd.flatten()
                    .filter(|e| !e.file_name().to_string_lossy().starts_with('.'))
                    .map(|e| {
                        let p = e.path();
                        let meta = e.metadata().ok();
                        let modified = meta
                            .as_ref()
                            .and_then(|m| m.modified().ok())
                            .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                            .map(|d| d.as_millis() as u64)
                            .unwrap_or(0);
                        let size = if p.is_dir() { dir_size(&p) } else { meta.map(|m| m.len()).unwrap_or(0) };
                        LibraryItem {
                            name: e.file_name().to_string_lossy().to_string(),
                            path: p.to_string_lossy().to_string(),
                            size,
                            modified,
                            kind: kind_of(&p),
                        }
                    })
                    .collect()
            })
            .unwrap_or_default();
        items.sort_by(|a, b| b.modified.cmp(&a.modified));
        items
    })
    .await
    .map_err(|e| format!("Error interno: {e}"))
}

#[tauri::command]
pub fn delete_download(path: String) -> Result<(), String> {
    check_inside(&path)?;
    let p = PathBuf::from(&path);
    let res = if p.is_dir() { fs::remove_dir_all(&p) } else { fs::remove_file(&p) };
    res.map_err(|e| {
        let msg = format!("No se pudo borrar: {e}");
        logs::error(&msg);
        msg
    })?;
    logs::info(&format!("Borrado de descargas: {path}"));
    Ok(())
}

#[tauri::command]
pub fn rename_download(path: String, new_name: String) -> Result<String, String> {
    check_inside(&path)?;
    util::safe_name(&new_name)?;
    let p = PathBuf::from(&path);
    let to = p.with_file_name(new_name.trim());
    if to.exists() {
        return Err("Ya existe un archivo con ese nombre".into());
    }
    fs::rename(&p, &to).map_err(|e| format!("No se pudo renombrar: {e}"))?;
    Ok(to.to_string_lossy().to_string())
}

fn add_dir_to_zip(
    zip: &mut zip::ZipWriter<File>,
    base: &Path,
    dir: &Path,
    root_name: &str,
    count: &mut u64,
) -> Result<(), String> {
    let options = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
    let rd = fs::read_dir(dir).map_err(|e| e.to_string())?;
    for e in rd.flatten() {
        let p = e.path();
        let rel = p.strip_prefix(base).map_err(|e| e.to_string())?;
        let name = format!("{root_name}/{}", rel.to_string_lossy().replace('\\', "/"));
        if p.is_dir() {
            zip.add_directory(format!("{name}/"), options.clone()).map_err(|e| e.to_string())?;
            add_dir_to_zip(zip, base, &p, root_name, count)?;
        } else {
            zip.start_file(name, options.clone()).map_err(|e| e.to_string())?;
            let mut f = File::open(&p).map_err(|e| e.to_string())?;
            let mut buf = vec![0u8; 256 * 1024];
            loop {
                let n = f.read(&mut buf).map_err(|e| e.to_string())?;
                if n == 0 {
                    break;
                }
                zip.write_all(&buf[..n]).map_err(|e| e.to_string())?;
            }
            *count += 1;
        }
    }
    Ok(())
}

/// Comprime la carpeta de un mod en FunkVault/Exportados/<mod>.zip (para compartir o respaldar).
#[tauri::command]
pub async fn export_mod(mod_path: String, out_dir: String) -> Result<String, String> {
    check_inside(&format!("{out_dir}/"))?;
    let res = tauri::async_runtime::spawn_blocking(move || -> Result<String, String> {
        let src = PathBuf::from(&mod_path);
        if !src.is_dir() {
            return Err("No se encontró la carpeta del mod".into());
        }
        let name = src.file_name().unwrap_or_default().to_string_lossy().to_string();
        let out_dir = PathBuf::from(&out_dir);
        fs::create_dir_all(&out_dir).map_err(|e| e.to_string())?;
        let out = out_dir.join(format!("{}.zip", util::clean_file_name(&name)));
        let file = File::create(&out).map_err(|e| format!("No se pudo crear el .zip: {e}"))?;
        let mut zip = zip::ZipWriter::new(file);
        let mut count = 0u64;
        if let Err(e) = add_dir_to_zip(&mut zip, &src, &src, &name, &mut count) {
            let _ = fs::remove_file(&out);
            return Err(format!("Error al comprimir: {e}"));
        }
        zip.finish().map_err(|e| format!("Error al cerrar el .zip: {e}"))?;
        Ok(out.to_string_lossy().to_string())
    })
    .await
    .map_err(|e| format!("Error interno: {e}"))?;
    match &res {
        Ok(p) => logs::info(&format!("Mod exportado: {p}")),
        Err(e) => logs::error(&format!("Exportar falló: {e}")),
    }
    res
}

/// Muda toda la carpeta de FunkVault a otra ubicación (las 5 de Ajustes).
/// Primero intenta mover de golpe; si Android no deja (otro volumen), copia y luego borra.
#[tauri::command]
pub async fn fv_move_dir<R: tauri::Runtime>(app: tauri::AppHandle<R>, from: String, to: String) -> Result<u64, String> {
    use tauri::Emitter;
    let ok = |p: &str| {
        let t = p.trim_end_matches('/');
        !p.contains("..") && (t.ends_with("/FunkVault") || t.ends_with("/.FunkVault"))
    };
    if !ok(&from) || !ok(&to) || from == to {
        return Err("Ruta no permitida".into());
    }
    tauri::async_runtime::spawn_blocking(move || -> Result<u64, String> {
        let src = PathBuf::from(&from);
        let dst = PathBuf::from(&to);
        if !src.is_dir() {
            fs::create_dir_all(&dst).map_err(|e| format!("No se pudo crear {}: {e}", dst.display()))?;
            return Ok(0);
        }
        if dst.exists() && fs::read_dir(&dst).map(|mut r| r.next().is_some()).unwrap_or(false) {
            return Err(format!("Ya hay archivos en {}: vacíala o elige otra", dst.display()));
        }
        if let Some(parent) = dst.parent() {
            fs::create_dir_all(parent).map_err(|e| format!("No se pudo crear {}: {e}", parent.display()))?;
        }
        let _ = fs::remove_dir(&dst);
        if fs::rename(&src, &dst).is_ok() {
            return Ok(0);
        }
        // Copiar todo y luego borrar lo viejo.
        let mut files: Vec<PathBuf> = Vec::new();
        let mut stack = vec![src.clone()];
        while let Some(d) = stack.pop() {
            for e in fs::read_dir(&d).map_err(|e| e.to_string())?.flatten() {
                let p = e.path();
                if p.is_dir() {
                    stack.push(p);
                } else {
                    files.push(p);
                }
            }
        }
        let total = files.len() as u64;
        let mut last = 0u64;
        for (i, f) in files.iter().enumerate() {
            let rel = f.strip_prefix(&src).map_err(|e| e.to_string())?;
            let out = dst.join(rel);
            if let Some(parent) = out.parent() {
                fs::create_dir_all(parent).map_err(|e| e.to_string())?;
            }
            fs::copy(f, &out).map_err(|e| format!("No se pudo copiar {}: {e}", rel.display()))?;
            let now = util::now_ms();
            if now - last > 200 {
                last = now;
                let _ = app.emit("fv-move", (i as u64 + 1, total));
            }
        }
        fs::remove_dir_all(&src).map_err(|e| format!("Se copió todo, pero no se pudo borrar la carpeta vieja: {e}"))?;
        Ok(total)
    })
    .await
    .map_err(|e| format!("Error interno: {e}"))?
}
