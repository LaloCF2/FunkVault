//! Explorador de archivos del Modo creador: solo dentro del almacenamiento del celular
//! (carpetas de los motores y de FunkVault). Leer, editar código, mover, copiar,
//! renombrar (con cambio de mayúsculas/minúsculas), borrar a la papelera y buscar.

use crate::{logs, trash, util};
use serde::Serialize;
use std::fs;
use std::io::{Read, Write};
use std::path::{Component, Path, PathBuf};

/// Revisa que la ruta sea absoluta, sin "..", y dentro del almacenamiento.
pub(crate) fn check(path: &str) -> Result<PathBuf, String> {
    let p = PathBuf::from(path);
    if !p.is_absolute() || p.components().any(|c| matches!(c, Component::ParentDir)) || path.contains('\0') {
        return Err("Ruta no válida".into());
    }
    #[cfg(target_os = "android")]
    {
        let ok = path.starts_with("/storage/") || path.starts_with("/sdcard/") || path.starts_with("/mnt/");
        if !ok {
            return Err("Solo se pueden ver archivos del almacenamiento".into());
        }
    }
    Ok(p)
}

/// Para borrar, mover o renombrar: no deja tocar la raíz ni las carpetas principales
/// (por ejemplo /storage/emulated/0 o /storage/emulated/0/Android).
fn check_mut(path: &str) -> Result<PathBuf, String> {
    let p = check(path)?;
    let depth = p.components().filter(|c| matches!(c, Component::Normal(_))).count();
    #[cfg(target_os = "android")]
    let min = 4; // storage/emulated/0/<carpeta>
    #[cfg(not(target_os = "android"))]
    let min = 2;
    if depth < min {
        return Err("No se puede cambiar una carpeta principal del almacenamiento".into());
    }
    let name = p.file_name().map(|n| n.to_string_lossy().to_lowercase()).unwrap_or_default();
    if depth == min && (name == "android" || name == "dcim") {
        return Err("Esa carpeta es del sistema".into());
    }
    Ok(p)
}

#[derive(Serialize)]
pub struct FsEntry {
    pub name: String,
    pub path: String,
    pub dir: bool,
    pub size: u64,
    pub modified: u64,
    pub ext: String,
    /// Cantidad de cosas adentro (solo carpetas).
    pub count: Option<usize>,
    /// Medidas de un PNG (leídas de su encabezado, sin abrir la imagen).
    pub dims: Option<(u32, u32)>,
}

/// Ancho y alto de un PNG leyendo solo sus primeros 24 bytes.
fn png_dims(p: &Path) -> Option<(u32, u32)> {
    let mut f = fs::File::open(p).ok()?;
    let mut b = [0u8; 24];
    f.read_exact(&mut b).ok()?;
    if &b[..8] != b"\x89PNG\r\n\x1a\n" {
        return None;
    }
    Some((u32::from_be_bytes([b[16], b[17], b[18], b[19]]), u32::from_be_bytes([b[20], b[21], b[22], b[23]])))
}

fn entry_of(p: &Path) -> Option<FsEntry> {
    let meta = fs::metadata(p).ok()?;
    let name = p.file_name()?.to_string_lossy().to_string();
    let dir = meta.is_dir();
    let ext = if dir { String::new() } else { name.rsplit_once('.').map(|(_, e)| e.to_lowercase()).unwrap_or_default() };
    Some(FsEntry {
        dims: if ext == "png" { png_dims(p) } else { None },
        ext,
        count: if dir { fs::read_dir(p).ok().map(|r| r.count()) } else { None },
        name,
        path: p.to_string_lossy().to_string(),
        dir,
        size: if dir { 0 } else { meta.len() },
        modified: meta
            .modified()
            .ok()
            .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
            .map(|d| d.as_millis() as u64)
            .unwrap_or(0),
    })
}

#[tauri::command]
pub async fn fs_list(path: String) -> Result<Vec<FsEntry>, String> {
    let p = check(&path)?;
    tauri::async_runtime::spawn_blocking(move || {
        let rd = fs::read_dir(&p).map_err(|e| format!("No se pudo abrir la carpeta: {e}"))?;
        let mut out: Vec<FsEntry> = rd.flatten().filter_map(|e| entry_of(&e.path())).collect();
        out.sort_by(|a, b| b.dir.cmp(&a.dir).then_with(|| natural(&a.name.to_lowercase(), &b.name.to_lowercase())));
        Ok(out)
    })
    .await
    .map_err(|e| format!("Error interno: {e}"))?
}

/// Orden "natural": frame2 antes que frame10.
fn natural(a: &str, b: &str) -> std::cmp::Ordering {
    let (mut ia, mut ib) = (a.chars().peekable(), b.chars().peekable());
    loop {
        match (ia.peek(), ib.peek()) {
            (None, None) => return std::cmp::Ordering::Equal,
            (None, _) => return std::cmp::Ordering::Less,
            (_, None) => return std::cmp::Ordering::Greater,
            (Some(x), Some(y)) if x.is_ascii_digit() && y.is_ascii_digit() => {
                let mut na = String::new();
                while let Some(c) = ia.peek().filter(|c| c.is_ascii_digit()) {
                    na.push(*c);
                    ia.next();
                }
                let mut nb = String::new();
                while let Some(c) = ib.peek().filter(|c| c.is_ascii_digit()) {
                    nb.push(*c);
                    ib.next();
                }
                let (va, vb) = (na.parse::<u128>().unwrap_or(0), nb.parse::<u128>().unwrap_or(0));
                if va != vb {
                    return va.cmp(&vb);
                }
            }
            (Some(x), Some(y)) => {
                if x != y {
                    return x.cmp(y);
                }
                ia.next();
                ib.next();
            }
        }
    }
}

#[tauri::command]
pub fn fs_read_text(path: String) -> Result<String, String> {
    let p = check(&path)?;
    let meta = fs::metadata(&p).map_err(|e| format!("No se pudo leer: {e}"))?;
    if meta.len() > 3_000_000 {
        return Err("El archivo es muy grande para editarlo aquí (más de 3 MB)".into());
    }
    let bytes = fs::read(&p).map_err(|e| format!("No se pudo leer: {e}"))?;
    // Quita el BOM si lo trae.
    let bytes = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(&bytes);
    Ok(String::from_utf8_lossy(bytes).to_string())
}

/// Guarda texto. Si se pasa `backup_dir`, antes guarda una copia del original ahí.
#[tauri::command]
pub fn fs_write_text(path: String, text: String, backup_dir: Option<String>) -> Result<(), String> {
    let p = check_mut(&path)?;
    if text.len() > 4_000_000 {
        return Err("Texto demasiado grande".into());
    }
    if let (Some(dir), true) = (backup_dir.as_deref().filter(|d| !d.is_empty()), p.is_file()) {
        let bdir = check(dir)?;
        let _ = fs::create_dir_all(&bdir);
        let name = p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
        let _ = fs::copy(&p, bdir.join(format!("{}-{name}", util::now_ms())));
    }
    if let Some(parent) = p.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let tmp = p.with_file_name(format!(".{}.fvtmp", p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default()));
    fs::write(&tmp, text).map_err(|e| format!("No se pudo guardar: {e}"))?;
    fs::rename(&tmp, &p).map_err(|e| {
        let _ = fs::remove_file(&tmp);
        format!("No se pudo guardar: {e}")
    })
}

#[tauri::command]
pub async fn fs_read_b64(path: String, max: Option<u64>) -> Result<String, String> {
    let p = check(&path)?;
    let max = max.unwrap_or(40_000_000);
    tauri::async_runtime::spawn_blocking(move || {
        let meta = fs::metadata(&p).map_err(|e| format!("No se pudo leer: {e}"))?;
        if meta.len() > max {
            return Err(format!("El archivo pesa más de {} MB", max / 1_000_000));
        }
        let bytes = fs::read(&p).map_err(|e| format!("No se pudo leer: {e}"))?;
        Ok(util::base64(&bytes))
    })
    .await
    .map_err(|e| format!("Error interno: {e}"))?
}

/// Un pedazo del archivo en base64 (para pasar archivos grandes sin juntar todo en memoria).
/// Devuelve (pedazo, tamaño total del archivo).
#[tauri::command]
pub async fn fs_read_b64_range(path: String, offset: u64, len: u64) -> Result<(String, u64), String> {
    use std::io::{Seek, SeekFrom};
    let p = check(&path)?;
    tauri::async_runtime::spawn_blocking(move || {
        let mut f = fs::File::open(&p).map_err(|e| format!("No se pudo leer: {e}"))?;
        let total = f.metadata().map_err(|e| format!("No se pudo leer: {e}"))?.len();
        if offset >= total {
            return Ok((String::new(), total));
        }
        let want = len.min(8 * 1048576).min(total - offset);
        f.seek(SeekFrom::Start(offset)).map_err(|e| format!("No se pudo leer: {e}"))?;
        let mut buf = vec![0u8; want as usize];
        f.read_exact(&mut buf).map_err(|e| format!("No se pudo leer: {e}"))?;
        Ok((util::base64(&buf), total))
    })
    .await
    .map_err(|e| format!("Error interno: {e}"))?
}

/// Guarda por pedazos: el primero crea un temporal, los siguientes se pegan y el último lo deja en su lugar.
#[tauri::command]
pub async fn fs_write_b64_part(path: String, b64: String, first: bool, last: bool) -> Result<String, String> {
    let p = check_mut(&path)?;
    tauri::async_runtime::spawn_blocking(move || {
        let data = util::base64_decode(&b64).ok_or("Datos no válidos")?;
        if let Some(parent) = p.parent() {
            fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        let name = p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
        let tmp = p.with_file_name(format!(".{name}.fvpart"));
        let mut f = if first {
            fs::File::create(&tmp)
        } else {
            fs::OpenOptions::new().append(true).open(&tmp)
        }
        .map_err(|e| format!("No se pudo guardar: {e}"))?;
        f.write_all(&data).map_err(|e| format!("No se pudo guardar: {e}"))?;
        drop(f);
        if last {
            fs::rename(&tmp, &p).map_err(|e| {
                let _ = fs::remove_file(&tmp);
                format!("No se pudo guardar: {e}")
            })?;
        }
        Ok(p.to_string_lossy().to_string())
    })
    .await
    .map_err(|e| format!("Error interno: {e}"))?
}

#[tauri::command]
pub async fn fs_write_b64(path: String, b64: String) -> Result<String, String> {
    let p = check_mut(&path)?;
    tauri::async_runtime::spawn_blocking(move || {
        let data = util::base64_decode(&b64).ok_or("Datos no válidos")?;
        if let Some(parent) = p.parent() {
            fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        let mut f = fs::File::create(&p).map_err(|e| format!("No se pudo guardar: {e}"))?;
        f.write_all(&data).map_err(|e| format!("No se pudo guardar: {e}"))?;
        Ok(p.to_string_lossy().to_string())
    })
    .await
    .map_err(|e| format!("Error interno: {e}"))?
}

#[tauri::command]
pub fn fs_mkdir(path: String) -> Result<(), String> {
    let p = check_mut(&path)?;
    if p.exists() {
        return Err("Ya existe".into());
    }
    fs::create_dir_all(&p).map_err(|e| format!("No se pudo crear: {e}"))
}

/// Renombra (también si solo cambian mayúsculas/minúsculas). Devuelve la ruta nueva.
pub fn rename_impl(path: &Path, new_name: &str) -> Result<PathBuf, String> {
    let new_name = new_name.trim();
    util::safe_name(new_name)?;
    let parent = path.parent().ok_or("Ruta no válida")?;
    let to = parent.join(new_name);
    let old_name = path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
    if old_name == new_name {
        return Ok(to);
    }
    let only_case = old_name.to_lowercase() == new_name.to_lowercase();
    if !only_case && to.exists() {
        return Err(format!("Ya existe «{new_name}»"));
    }
    if only_case {
        // En la memoria del celular a veces no se puede cambiar solo mayúsculas directo:
        // se pasa por un nombre temporal.
        let tmp = parent.join(format!("{new_name}.fvcase{}", util::now_ms()));
        fs::rename(path, &tmp).map_err(|e| format!("No se pudo renombrar: {e}"))?;
        fs::rename(&tmp, &to).map_err(|e| {
            let _ = fs::rename(&tmp, path);
            format!("No se pudo renombrar: {e}")
        })?;
    } else {
        fs::rename(path, &to).map_err(|e| format!("No se pudo renombrar: {e}"))?;
    }
    Ok(to)
}

#[tauri::command]
pub fn fs_rename(path: String, new_name: String) -> Result<String, String> {
    let p = check_mut(&path)?;
    let to = rename_impl(&p, &new_name)?;
    logs::info(&format!("Renombrado: {} → {}", p.display(), to.display()));
    Ok(to.to_string_lossy().to_string())
}

fn copy_any(from: &Path, to: &Path) -> std::io::Result<()> {
    if from.is_dir() {
        crate::engines::copy_dir(from, to).map(|_| ())
    } else {
        fs::copy(from, to).map(|_| ())
    }
}

/// Nombre libre en la carpeta destino: "foto.png" → "foto (2).png".
fn free_name(dir: &Path, name: &str, is_dir: bool) -> PathBuf {
    let first = dir.join(name);
    if !first.exists() {
        return first;
    }
    let (stem, ext) = match (is_dir, name.rfind('.')) {
        (false, Some(i)) if i > 0 => (&name[..i], &name[i..]),
        _ => (name, ""),
    };
    let mut n = 2;
    loop {
        let c = dir.join(format!("{stem} ({n}){ext}"));
        if !c.exists() {
            return c;
        }
        n += 1;
    }
}

/// Mueve o copia varios archivos/carpetas a otra carpeta. Devuelve cuántos.
#[tauri::command]
pub async fn fs_transfer(paths: Vec<String>, dest: String, copy: bool) -> Result<usize, String> {
    let dest = check(&dest)?;
    let mut items = Vec::new();
    for p in &paths {
        items.push(if copy { check(p)? } else { check_mut(p)? });
    }
    tauri::async_runtime::spawn_blocking(move || {
        fs::create_dir_all(&dest).map_err(|e| format!("No se pudo crear el destino: {e}"))?;
        let mut n = 0;
        for from in items {
            if dest.starts_with(&from) {
                return Err("No se puede meter una carpeta dentro de sí misma".into());
            }
            let name = from.file_name().map(|x| x.to_string_lossy().to_string()).unwrap_or_default();
            if !copy && from.parent() == Some(dest.as_path()) {
                continue;
            }
            let to = free_name(&dest, &name, from.is_dir());
            if copy {
                copy_any(&from, &to).map_err(|e| format!("No se pudo copiar {name}: {e}"))?;
            } else if fs::rename(&from, &to).is_err() {
                copy_any(&from, &to).map_err(|e| format!("No se pudo mover {name}: {e}"))?;
                if from.is_dir() {
                    fs::remove_dir_all(&from).map_err(|e| e.to_string())?;
                } else {
                    fs::remove_file(&from).map_err(|e| e.to_string())?;
                }
            }
            n += 1;
        }
        logs::info(&format!("{} {n} elemento(s) a {}", if copy { "Copiados" } else { "Movidos" }, dest.display()));
        Ok(n)
    })
    .await
    .map_err(|e| format!("Error interno: {e}"))?
}

/// Borra a la papelera (se pueden regresar desde Papelera).
#[tauri::command]
pub async fn fs_trash(paths: Vec<String>, trash_dir: String) -> Result<Vec<trash::TrashEntry>, String> {
    let trash_root = trash::trash_dir_checked(&trash_dir)?;
    for p in &paths {
        check_mut(p)?;
    }
    tauri::async_runtime::spawn_blocking(move || {
        let mut out = Vec::new();
        for p in paths {
            out.push(trash::trash_path_impl(&p, &trash_root)?);
        }
        Ok(out)
    })
    .await
    .map_err(|e| format!("Error interno: {e}"))?
}

/// Nombre con otra forma de mayúsculas. El cambio no toca la extensión (.png se queda .png).
pub fn case_name(name: &str, mode: &str, is_dir: bool) -> String {
    let (stem, ext) = match (is_dir, name.rfind('.')) {
        (false, Some(i)) if i > 0 => (&name[..i], &name[i..]),
        _ => (name, ""),
    };
    let new_stem: String = match mode {
        "upper" => stem.to_uppercase(),
        "lower" => stem.to_lowercase(),
        // Primera letra de cada palabra en mayúscula: "bf dead" → "Bf Dead", "boyfriend_idle" → "Boyfriend_Idle"
        "title" => {
            let mut out = String::new();
            let mut start = true;
            for c in stem.chars() {
                if start && c.is_alphabetic() {
                    out.extend(c.to_uppercase());
                    start = false;
                } else {
                    out.extend(c.to_lowercase());
                    if !c.is_alphanumeric() {
                        start = true;
                    }
                }
            }
            out
        }
        // Solo la primera letra: "boyfriend" → "Boyfriend"
        "first" => {
            let mut cs = stem.chars();
            match cs.next() {
                Some(f) => f.to_uppercase().collect::<String>() + cs.as_str(),
                None => String::new(),
            }
        }
        _ => stem.to_string(),
    };
    format!("{new_stem}{}", ext.to_lowercase())
}

#[derive(Serialize)]
pub struct Renamed {
    pub from: String,
    pub to: String,
}

/// Cambia mayúsculas/minúsculas de varios nombres (y opcionalmente de todo lo que tengan adentro).
#[tauri::command]
pub async fn fs_case(paths: Vec<String>, mode: String, recursive: bool) -> Result<Vec<Renamed>, String> {
    let mut items = Vec::new();
    for p in &paths {
        items.push(check_mut(p)?);
    }
    tauri::async_runtime::spawn_blocking(move || {
        let mut out = Vec::new();
        fn go(p: &Path, mode: &str, recursive: bool, out: &mut Vec<Renamed>) -> Result<(), String> {
            let is_dir = p.is_dir();
            // Primero lo de adentro (así las rutas siguen sirviendo).
            if is_dir && recursive {
                let kids: Vec<PathBuf> = fs::read_dir(p).map_err(|e| e.to_string())?.flatten().map(|e| e.path()).collect();
                for k in kids {
                    go(&k, mode, recursive, out)?;
                }
            }
            let name = p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
            let new = case_name(&name, mode, is_dir);
            if new != name {
                let to = rename_impl(p, &new)?;
                out.push(Renamed { from: p.to_string_lossy().to_string(), to: to.to_string_lossy().to_string() });
            }
            Ok(())
        }
        for p in items {
            go(&p, &mode, recursive, &mut out)?;
        }
        logs::info(&format!("Mayúsculas ({mode}): {} nombre(s) cambiados", out.len()));
        Ok(out)
    })
    .await
    .map_err(|e| format!("Error interno: {e}"))?
}

/// Busca por nombre dentro de una carpeta (hasta `limit` resultados).
#[tauri::command]
pub async fn fs_search(root: String, query: String, limit: Option<usize>) -> Result<Vec<FsEntry>, String> {
    let root = check(&root)?;
    let q = query.trim().to_lowercase();
    if q.is_empty() {
        return Ok(Vec::new());
    }
    let limit = limit.unwrap_or(300);
    tauri::async_runtime::spawn_blocking(move || {
        let mut out = Vec::new();
        let mut stack = vec![root];
        let mut seen = 0usize;
        while let Some(d) = stack.pop() {
            let Ok(rd) = fs::read_dir(&d) else { continue };
            for e in rd.flatten() {
                seen += 1;
                if seen > 80_000 || out.len() >= limit {
                    return Ok(out);
                }
                let p = e.path();
                let name = e.file_name().to_string_lossy().to_lowercase();
                if name.contains(&q) {
                    if let Some(en) = entry_of(&p) {
                        out.push(en);
                    }
                }
                if p.is_dir() {
                    stack.push(p);
                }
            }
        }
        Ok(out)
    })
    .await
    .map_err(|e| format!("Error interno: {e}"))?
}

/// Peso total y cantidad de archivos de varias rutas.
#[tauri::command]
pub async fn fs_size(paths: Vec<String>) -> Result<(u64, u64), String> {
    let mut items = Vec::new();
    for p in &paths {
        items.push(check(p)?);
    }
    tauri::async_runtime::spawn_blocking(move || {
        let (mut size, mut files) = (0u64, 0u64);
        for p in items {
            if p.is_dir() {
                let (s, f) = crate::tools::tree_stats(&p);
                size += s;
                files += f;
            } else {
                size += fs::metadata(&p).map(|m| m.len()).unwrap_or(0);
                files += 1;
            }
        }
        Ok((size, files))
    })
    .await
    .map_err(|e| format!("Error interno: {e}"))?
}

/// Pone los archivos de un .zip dentro de una carpeta (para aplicar lo que sale del
/// Spritesheet Generator). Los archivos que se reemplazan se guardan antes en `backup_dir`.
#[tauri::command]
pub async fn fs_apply_zip(zip_path: String, dest: String, backup_dir: String) -> Result<Vec<String>, String> {
    let zp = check(&zip_path)?;
    let dest = check_mut(&dest)?;
    let backup = check(&backup_dir)?;
    tauri::async_runtime::spawn_blocking(move || {
        let f = fs::File::open(&zp).map_err(|e| format!("No se pudo abrir el zip: {e}"))?;
        let mut z = zip::ZipArchive::new(f).map_err(|e| format!("Zip dañado: {e}"))?;
        let mut done = Vec::new();
        for i in 0..z.len() {
            let mut entry = z.by_index(i).map_err(|e| e.to_string())?;
            if entry.is_dir() {
                continue;
            }
            let Some(rel) = entry.enclosed_name() else { continue };
            let name = rel.to_string_lossy().to_string();
            // El informe del optimizador no va dentro del mod.
            if name.to_lowercase().ends_with("informe_optimizacion.txt") {
                continue;
            }
            let target = dest.join(&rel);
            if target.is_file() {
                let b = backup.join(&rel);
                if let Some(parent) = b.parent() {
                    let _ = fs::create_dir_all(parent);
                }
                let _ = fs::copy(&target, &b);
            }
            if let Some(parent) = target.parent() {
                fs::create_dir_all(parent).map_err(|e| e.to_string())?;
            }
            let mut buf = Vec::new();
            entry.read_to_end(&mut buf).map_err(|e| e.to_string())?;
            fs::write(&target, buf).map_err(|e| format!("No se pudo escribir {name}: {e}"))?;
            done.push(name);
        }
        logs::info(&format!("Zip aplicado en {}: {} archivo(s)", dest.display(), done.len()));
        Ok(done)
    })
    .await
    .map_err(|e| format!("Error interno: {e}"))?
}

#[derive(Serialize)]
pub struct ZipItem {
    pub name: String,
    pub size: u64,
}

/// Lo que trae un .zip (solo archivos), para decidir dónde va cada uno.
#[tauri::command]
pub async fn fs_zip_list(zip_path: String) -> Result<Vec<ZipItem>, String> {
    let zp = check(&zip_path)?;
    tauri::async_runtime::spawn_blocking(move || {
        let f = fs::File::open(&zp).map_err(|e| format!("No se pudo abrir el zip: {e}"))?;
        let mut z = zip::ZipArchive::new(f).map_err(|e| format!("Zip dañado: {e}"))?;
        let mut out = Vec::new();
        for i in 0..z.len() {
            let e = z.by_index(i).map_err(|e| e.to_string())?;
            if e.is_dir() || e.enclosed_name().is_none() {
                continue;
            }
            out.push(ZipItem { name: e.name().replace('\\', "/"), size: e.size() });
        }
        Ok(out)
    })
    .await
    .map_err(|e| format!("Error interno: {e}"))?
}

/// Guarda una copia del archivo que se va a reemplazar.
fn backup_existing(target: &Path, backup: &Path) {
    if !target.is_file() {
        return;
    }
    let name = target.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
    let mut b = backup.join(&name);
    let mut n = 1;
    while b.exists() {
        b = backup.join(format!("{n}-{name}"));
        n += 1;
    }
    let _ = fs::create_dir_all(backup);
    let _ = fs::copy(target, &b);
}

/// Pone un archivo (o un archivo de un .zip) exactamente en `dest`, con ese nombre.
/// Si ya había uno, se guarda antes en `backup_dir`. `entry` vacío = `src` es el archivo.
#[tauri::command]
pub async fn fs_place(src: String, entry: Option<String>, dest: String, backup_dir: String) -> Result<String, String> {
    let sp = check(&src)?;
    let dp = check_mut(&dest)?;
    let backup = check(&backup_dir)?;
    tauri::async_runtime::spawn_blocking(move || {
        let data = match entry.filter(|e| !e.is_empty()) {
            Some(name) => {
                let f = fs::File::open(&sp).map_err(|e| format!("No se pudo abrir el zip: {e}"))?;
                let mut z = zip::ZipArchive::new(f).map_err(|e| format!("Zip dañado: {e}"))?;
                let mut e = z.by_name(&name).map_err(|_| format!("No está {name} en el zip"))?;
                let mut buf = Vec::new();
                e.read_to_end(&mut buf).map_err(|e| e.to_string())?;
                buf
            }
            None => fs::read(&sp).map_err(|e| format!("No se pudo leer {}: {e}", sp.display()))?,
        };
        backup_existing(&dp, &backup);
        if let Some(parent) = dp.parent() {
            fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        let tmp = dp.with_extension("fvtmp");
        fs::write(&tmp, &data).map_err(|e| format!("No se pudo escribir: {e}"))?;
        fs::rename(&tmp, &dp).map_err(|e| {
            let _ = fs::remove_file(&tmp);
            format!("No se pudo poner el archivo: {e}")
        })?;
        logs::info(&format!("Importado: {} ({} bytes)", dp.display(), data.len()));
        Ok(dp.to_string_lossy().to_string())
    })
    .await
    .map_err(|e| format!("Error interno: {e}"))?
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn case_modes() {
        assert_eq!(case_name("Boyfriend_Idle.PNG", "lower", false), "boyfriend_idle.png");
        assert_eq!(case_name("bf dead.png", "upper", false), "BF DEAD.png");
        assert_eq!(case_name("bf dead-hit.xml", "title", false), "Bf Dead-Hit.xml");
        assert_eq!(case_name("boyfriend.png", "first", false), "Boyfriend.png");
        assert_eq!(case_name("week1.data", "upper", true), "WEEK1.DATA");
    }

    #[test]
    fn natural_order() {
        let mut v = vec!["frame10", "frame2", "frame1"];
        v.sort_by(|a, b| natural(a, b));
        assert_eq!(v, vec!["frame1", "frame2", "frame10"]);
    }

    #[test]
    fn case_rename_and_transfer() {
        let base = std::env::temp_dir().join(format!("fvfiles-{}", util::now_ms()));
        fs::create_dir_all(base.join("a/sub")).unwrap();
        fs::write(base.join("a/BF.PNG"), b"x").unwrap();
        fs::write(base.join("a/sub/Dad.XML"), b"y").unwrap();
        let r = tauri::async_runtime::block_on(fs_case(vec![base.join("a").to_string_lossy().to_string()], "lower".into(), true)).unwrap();
        assert!(base.join("a/bf.png").is_file());
        assert!(base.join("a/sub/dad.xml").is_file());
        assert!(r.len() >= 2);
        fs::create_dir_all(base.join("b")).unwrap();
        let n = tauri::async_runtime::block_on(fs_transfer(vec![base.join("a/bf.png").to_string_lossy().to_string()], base.join("b").to_string_lossy().to_string(), true)).unwrap();
        assert_eq!(n, 1);
        let n = tauri::async_runtime::block_on(fs_transfer(vec![base.join("a/bf.png").to_string_lossy().to_string()], base.join("b").to_string_lossy().to_string(), false)).unwrap();
        assert_eq!(n, 1);
        assert!(base.join("b/bf (2).png").is_file());
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn place_and_zip() {
        let base = std::env::temp_dir().join(format!("fvplace-{}", util::now_ms()));
        fs::create_dir_all(base.join("img")).unwrap();
        fs::write(base.join("img/BF.png"), b"old").unwrap();
        // zip con bf.png y bf.xml
        let zp = base.join("r.zip");
        {
            let f = fs::File::create(&zp).unwrap();
            let mut w = zip::ZipWriter::new(f);
            let o: zip::write::SimpleFileOptions = Default::default();
            w.start_file("out/bf.png", o).unwrap();
            w.write_all(b"new").unwrap();
            w.start_file("out/bf.xml", o).unwrap();
            w.write_all(b"<x/>").unwrap();
            w.finish().unwrap();
        }
        let s = |p: &Path| p.to_string_lossy().to_string();
        let items = tauri::async_runtime::block_on(fs_zip_list(s(&zp))).unwrap();
        assert_eq!(items.len(), 2);
        // Reemplaza conservando el nombre original (BF.png) y respalda el viejo.
        tauri::async_runtime::block_on(fs_place(s(&zp), Some("out/bf.png".into()), s(&base.join("img/BF.png")), s(&base.join("bk")))).unwrap();
        assert_eq!(fs::read(base.join("img/BF.png")).unwrap(), b"new");
        assert_eq!(fs::read(base.join("bk/BF.png")).unwrap(), b"old");
        // Archivo suelto con otro nombre.
        fs::write(base.join("solo.xml"), b"<y/>").unwrap();
        tauri::async_runtime::block_on(fs_place(s(&base.join("solo.xml")), None, s(&base.join("img/BF-2.xml")), s(&base.join("bk")))).unwrap();
        assert!(base.join("img/BF-2.xml").is_file());
        let _ = fs::remove_dir_all(&base);
    }
}

/// Lista de (ruta relativa, tamaño, modificado en ms) de todos los archivos de una carpeta.
/// Sirve para saber qué cambió en una copia de trabajo y regresar solo eso.
#[tauri::command]
pub async fn fs_snapshot(path: String) -> Result<Vec<(String, u64, u64)>, String> {
    let root = check(&path)?;
    tauri::async_runtime::spawn_blocking(move || {
        let mut out = Vec::new();
        let mut stack = vec![root.clone()];
        while let Some(dir) = stack.pop() {
            let Ok(rd) = fs::read_dir(&dir) else { continue };
            for e in rd.flatten() {
                let p = e.path();
                let Ok(m) = e.metadata() else { continue };
                if m.is_dir() {
                    stack.push(p);
                } else if let Ok(rel) = p.strip_prefix(&root) {
                    let mtime = m
                        .modified()
                        .ok()
                        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                        .map(|d| d.as_millis() as u64)
                        .unwrap_or(0);
                    out.push((rel.to_string_lossy().replace('\\', "/"), m.len(), mtime));
                }
            }
        }
        out.sort();
        Ok(out)
    })
    .await
    .map_err(|e| format!("Error interno: {e}"))?
}
