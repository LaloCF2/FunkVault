//! Herramientas del Modo creador (solo para el porter):
//! editor de pack.json, comparar dos versiones de un mod, comprimir PNG sin perder calidad
//! y preparar un spritesheet para editarlo en Spritesheet Generator.

use crate::archive::Progress;
use crate::{library, logs, util};
use serde::Serialize;
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use tauri::{AppHandle, Emitter, Runtime};

/// Solo carpetas de mods de un motor (…/mods/X, …/addons/X, …/disabled-mods/X).
fn check_mod_path(p: &str) -> Result<PathBuf, String> {
    let ok_folder = ["/mods/", "/addons/", "/disabled-mods/", "/disabled-addons/"].iter().any(|f| p.contains(f));
    if p.contains("..") || !ok_folder {
        return Err("Ruta de mod no permitida".into());
    }
    let path = PathBuf::from(p);
    if !path.is_dir() {
        return Err("No se encontró la carpeta del mod".into());
    }
    Ok(path)
}

// ---------- pack.json ----------

#[tauri::command]
pub fn read_pack(mod_path: String) -> Result<String, String> {
    let dir = check_mod_path(&mod_path)?;
    let p = dir.join("pack.json");
    if !p.exists() {
        return Ok(String::new());
    }
    let bytes = fs::read(&p).map_err(|e| format!("No se pudo leer pack.json: {e}"))?;
    Ok(String::from_utf8_lossy(&bytes).trim_start_matches('\u{FEFF}').to_string())
}

#[tauri::command]
pub fn write_pack(mod_path: String, text: String) -> Result<(), String> {
    let dir = check_mod_path(&mod_path)?;
    let v: serde_json::Value = serde_json::from_str(&text).map_err(|e| format!("El pack.json no es válido: {e}"))?;
    let pretty = serde_json::to_string_pretty(&v).map_err(|e| e.to_string())?;
    let p = dir.join("pack.json");
    if p.exists() {
        let _ = fs::copy(&p, dir.join("pack.json.bak"));
    }
    fs::write(&p, pretty).map_err(|e| format!("No se pudo guardar pack.json: {e}"))?;
    logs::info(&format!("pack.json editado: {mod_path}"));
    Ok(())
}

// ---------- Comparar dos versiones ----------

#[derive(Serialize, Default)]
pub struct DiffEntry {
    pub path: String,
    pub size_a: u64,
    pub size_b: u64,
}

#[derive(Serialize, Default)]
pub struct DiffReport {
    pub added: Vec<DiffEntry>,
    pub removed: Vec<DiffEntry>,
    pub changed: Vec<DiffEntry>,
    pub same: u64,
    pub size_a: u64,
    pub size_b: u64,
}

fn files_of(dir: &Path) -> BTreeMap<String, (u64, PathBuf)> {
    let mut out = BTreeMap::new();
    let mut stack = vec![(dir.to_path_buf(), String::new())];
    while let Some((p, rel)) = stack.pop() {
        let Ok(rd) = fs::read_dir(&p) else { continue };
        for e in rd.flatten() {
            let name = e.file_name().to_string_lossy().to_string();
            let r = if rel.is_empty() { name.clone() } else { format!("{rel}/{name}") };
            let Ok(ft) = e.file_type() else { continue };
            if ft.is_dir() {
                stack.push((e.path(), r));
            } else if ft.is_file() && name != crate::engines::META_FILE {
                let size = e.metadata().map(|m| m.len()).unwrap_or(0);
                out.insert(r, (size, e.path()));
            }
        }
    }
    out
}

/// Compara el contenido de dos archivos del mismo tamaño (rápido: se detiene en la primera diferencia).
fn same_content(a: &Path, b: &Path) -> bool {
    use std::io::Read;
    let (Ok(mut fa), Ok(mut fb)) = (fs::File::open(a), fs::File::open(b)) else { return false };
    let mut ba = vec![0u8; 64 * 1024];
    let mut bb = vec![0u8; 64 * 1024];
    loop {
        let na = fa.read(&mut ba).unwrap_or(0);
        let mut nb = 0;
        while nb < na {
            match fb.read(&mut bb[nb..na]) {
                Ok(0) | Err(_) => break,
                Ok(n) => nb += n,
            }
        }
        if na != nb || ba[..na] != bb[..nb] {
            return false;
        }
        if na == 0 {
            return true;
        }
    }
}

pub fn compare_impl(a: &Path, b: &Path) -> DiffReport {
    let fa = files_of(a);
    let fb = files_of(b);
    let mut rep = DiffReport::default();
    for (k, (sa, pa)) in &fa {
        rep.size_a += sa;
        match fb.get(k) {
            None => rep.removed.push(DiffEntry { path: k.clone(), size_a: *sa, size_b: 0 }),
            Some((sb, pb)) => {
                if sa == sb && same_content(pa, pb) {
                    rep.same += 1;
                } else {
                    rep.changed.push(DiffEntry { path: k.clone(), size_a: *sa, size_b: *sb });
                }
            }
        }
    }
    for (k, (sb, _)) in &fb {
        rep.size_b += sb;
        if !fa.contains_key(k) {
            rep.added.push(DiffEntry { path: k.clone(), size_a: 0, size_b: *sb });
        }
    }
    rep
}

/// `a` = el mod de antes, `b` = el de ahora.
#[tauri::command]
pub async fn compare_mods(a: String, b: String) -> Result<DiffReport, String> {
    let pa = check_mod_path(&a)?;
    let pb = check_mod_path(&b)?;
    tauri::async_runtime::spawn_blocking(move || compare_impl(&pa, &pb))
        .await
        .map_err(|e| format!("Error interno: {e}"))
}

// ---------- Comprimir PNG (sin perder calidad) ----------

#[derive(Serialize, Default)]
pub struct PngResult {
    pub available: bool,
    pub files: u32,
    pub improved: u32,
    pub before: u64,
    pub after: u64,
}

#[tauri::command]
pub fn png_optimizer_available() -> bool {
    cfg!(feature = "png")
}

/// Recomprime todos los PNG del mod. Los originales se guardan en `backup_dir`.
/// No cambia tamaños ni colores: el juego se ve igual.
#[tauri::command]
pub async fn optimize_pngs<R: Runtime>(app: AppHandle<R>, id: String, mod_path: String, backup_dir: String) -> Result<PngResult, String> {
    let dir = check_mod_path(&mod_path)?;
    library::check_inside(&format!("{backup_dir}/"))?;
    tauri::async_runtime::spawn_blocking(move || optimize_impl(&app, &id, &dir, Path::new(&backup_dir)))
        .await
        .map_err(|e| format!("Error interno: {e}"))?
}

fn optimize_impl<R: Runtime>(app: &AppHandle<R>, id: &str, dir: &Path, backup: &Path) -> Result<PngResult, String> {
    let mut res = PngResult { available: cfg!(feature = "png"), ..Default::default() };
    if !res.available {
        return Ok(res);
    }
    let pngs: Vec<(String, PathBuf, u64)> = files_of(dir)
        .into_iter()
        .filter(|(k, _)| k.to_lowercase().ends_with(".png"))
        .map(|(k, (s, p))| (k, p, s))
        .collect();
    let total = pngs.len() as u64;
    for (n, (rel, path, size)) in pngs.into_iter().enumerate() {
        res.files += 1;
        res.before += size;
        let _ = app.emit("fv-progress", Progress { id: id.to_string(), stage: "png".into(), done: n as u64, total });
        let new_size = match optimize_one(&path, size) {
            Some(data) => {
                let to = backup.join(&rel);
                if let Some(p) = to.parent() {
                    let _ = fs::create_dir_all(p);
                }
                if !to.exists() {
                    let _ = fs::copy(&path, &to);
                }
                let tmp = path.with_extension("png.fvtmp");
                if fs::write(&tmp, &data).is_ok() && fs::rename(&tmp, &path).is_ok() {
                    res.improved += 1;
                    data.len() as u64
                } else {
                    let _ = fs::remove_file(&tmp);
                    size
                }
            }
            None => size,
        };
        res.after += new_size;
    }
    let _ = app.emit("fv-progress", Progress { id: id.to_string(), stage: "png".into(), done: total, total });
    logs::info(&format!(
        "PNG comprimidos en {}: {} de {} archivos, {:.1} MB → {:.1} MB",
        dir.display(),
        res.improved,
        res.files,
        res.before as f64 / 1_048_576.0,
        res.after as f64 / 1_048_576.0
    ));
    Ok(res)
}

#[cfg(feature = "png")]
fn optimize_one(path: &Path, size: u64) -> Option<Vec<u8>> {
    // Imágenes enormes tardan mucho en el celular; esas se saltan.
    if size > 40_000_000 || size < 200 {
        return None;
    }
    let data = fs::read(path).ok()?;
    if !data.starts_with(b"\x89PNG\r\n\x1a\n") {
        return None;
    }
    let mut o = oxipng::Options::from_preset(2);
    o.strip = oxipng::StripChunks::Safe;
    let out = oxipng::optimize_from_memory(&data, &o).ok()?;
    // Solo si ahorra al menos 1 %.
    if (out.len() as u64) * 100 < size * 99 {
        Some(out)
    } else {
        None
    }
}

#[cfg(not(feature = "png"))]
fn optimize_one(_path: &Path, _size: u64) -> Option<Vec<u8>> {
    None
}

// ---------- Preparar para Spritesheet Generator ----------

/// Copia un spritesheet (PNG + su XML) a FunkVault/Para editar/<mod>/ para elegirlo fácil desde la web.
#[tauri::command]
pub fn copy_for_edit(mod_path: String, rel: String, out_dir: String) -> Result<String, String> {
    let dir = check_mod_path(&mod_path)?;
    library::check_inside(&format!("{out_dir}/"))?;
    if rel.contains("..") {
        return Err("Ruta no permitida".into());
    }
    let src = dir.join(&rel);
    if !src.is_file() {
        return Err("No se encontró el archivo".into());
    }
    let mod_name = dir.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
    let dest = PathBuf::from(&out_dir).join(util::clean_file_name(&mod_name));
    fs::create_dir_all(&dest).map_err(|e| format!("No se pudo crear la carpeta: {e}"))?;
    let mut copied = Vec::new();
    for ext in ["png", "xml", "txt", "json"] {
        let f = src.with_extension(ext);
        if f.is_file() {
            let name = f.file_name().unwrap().to_owned();
            fs::copy(&f, dest.join(&name)).map_err(|e| format!("No se pudo copiar: {e}"))?;
            copied.push(name.to_string_lossy().to_string());
        }
    }
    logs::info(&format!("Para editar: {} → {}", copied.join(", "), dest.display()));
    Ok(dest.to_string_lossy().to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compare_two_versions() {
        let base = std::env::temp_dir().join(format!("fvcmp-{}", util::now_ms()));
        let a = base.join("mods/A");
        let b = base.join("mods/B");
        fs::create_dir_all(a.join("data")).unwrap();
        fs::create_dir_all(b.join("data")).unwrap();
        fs::write(a.join("data/x.json"), "{}").unwrap();
        fs::write(b.join("data/x.json"), "{}").unwrap();
        fs::write(a.join("old.lua"), "a").unwrap();
        fs::write(a.join("s.txt"), "abc").unwrap();
        fs::write(b.join("s.txt"), "abd").unwrap();
        fs::write(b.join("new.png"), "png").unwrap();
        let r = compare_impl(&a, &b);
        assert_eq!(r.same, 1);
        assert_eq!(r.removed.len(), 1);
        assert_eq!(r.added.len(), 1);
        assert_eq!(r.changed.len(), 1);
        let _ = fs::remove_dir_all(&base);
    }
}
