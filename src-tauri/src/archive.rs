//! Abre comprimidos, los analiza y extrae el mod elegido en la carpeta del motor.

use crate::analysis::{self, Candidate, Entry};
use crate::{logs, util};
use serde::Serialize;
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use tauri::{AppHandle, Emitter, Runtime};

#[derive(Serialize)]
pub struct Analysis {
    pub path: String,
    pub file_name: String,
    /// zip | 7z | rar | unknown
    pub format: String,
    pub supported: bool,
    pub total_files: usize,
    pub total_size: u64,
    pub full_game: bool,
    pub candidates: Vec<Candidate>,
    pub warnings: Vec<String>,
    /// APKs dentro del comprimido (rutas internas).
    pub apks: Vec<String>,
}

#[derive(Serialize, Clone)]
pub struct Progress {
    pub id: String,
    pub stage: String,
    pub done: u64,
    pub total: u64,
}

pub(crate) fn detect_format(path: &Path) -> String {
    let mut head = [0u8; 8];
    let n = File::open(path).and_then(|mut f| f.read(&mut head)).unwrap_or(0);
    let h = &head[..n];
    if h.starts_with(b"PK\x03\x04") || h.starts_with(b"PK\x05\x06") || h.starts_with(b"PK\x07\x08") {
        "zip".into()
    } else if h.starts_with(&[0x37, 0x7A, 0xBC, 0xAF, 0x27, 0x1C]) {
        "7z".into()
    } else if h.starts_with(b"Rar!\x1A\x07") {
        "rar".into()
    } else {
        "unknown".into()
    }
}

pub(crate) fn stem_of(file_name: &str) -> String {
    let lower = file_name.to_lowercase();
    for ext in [".zip", ".7z", ".rar"] {
        if lower.ends_with(ext) {
            return file_name[..file_name.len() - ext.len()].to_string();
        }
    }
    file_name.to_string()
}

pub(crate) fn open_zip(path: &Path) -> Result<zip::ZipArchive<File>, String> {
    let f = File::open(path).map_err(|e| format!("No se pudo abrir el archivo: {e}"))?;
    zip::ZipArchive::new(f).map_err(|e| format!("El ZIP está dañado o no es válido: {e}"))
}

pub(crate) fn list_7z(path: &Path) -> Result<Vec<Entry>, String> {
    let r = sevenz_rust::SevenZReader::open(path, sevenz_rust::Password::empty())
        .map_err(|e| format!("No se pudo abrir el .7z (¿dañado o con contraseña?): {e:?}"))?;
    Ok(r.archive()
        .files
        .iter()
        .map(|f| Entry { name: f.name().to_string(), size: 0, is_dir: f.is_directory() })
        .collect())
}

#[cfg(feature = "rar")]
pub(crate) fn list_rar(path: &Path) -> Result<Vec<Entry>, String> {
    let archive = unrar::Archive::new(path)
        .open_for_listing()
        .map_err(|e| format!("No se pudo abrir el .rar (¿dañado o con contraseña?): {e:?}"))?;
    let mut out = Vec::new();
    for h in archive {
        let h = h.map_err(|e| format!("Error leyendo el .rar: {e:?}"))?;
        out.push(Entry {
            name: h.filename.to_string_lossy().replace('\\', "/"),
            size: h.unpacked_size,
            is_dir: h.is_directory(),
        });
    }
    Ok(out)
}

#[cfg(not(feature = "rar"))]
pub(crate) fn list_rar(_path: &Path) -> Result<Vec<Entry>, String> {
    Err(RAR_OFF.into())
}

const RAR_OFF: &str = "Esta versión de FunkVault no trae soporte para .rar. Extráelo con otra app (por ejemplo ZArchiver).";

fn analyze_path(path: &Path) -> Result<Analysis, String> {
    let file_name = path
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_else(|| "mod".into());
    let format = detect_format(path);
    let mut result = Analysis {
        path: path.to_string_lossy().to_string(),
        file_name: file_name.clone(),
        format: format.clone(),
        supported: format == "zip" || format == "7z" || (format == "rar" && cfg!(feature = "rar")),
        total_files: 0,
        total_size: 0,
        full_game: false,
        candidates: Vec::new(),
        warnings: Vec::new(),
        apks: Vec::new(),
    };

    let (entries, mut cands_result) = match format.as_str() {
        "zip" => {
            let mut zip = open_zip(path)?;
            let mut entries = Vec::with_capacity(zip.len());
            for i in 0..zip.len() {
                if let Ok(f) = zip.by_index_raw(i) {
                    entries.push(Entry { name: f.name().to_string(), size: f.size(), is_dir: f.is_dir() });
                }
            }
            let mut read_text = |name: &str| -> Option<String> {
                // Buscamos por nombre normalizado (los zip de Windows usan "\").
                let idx = (0..zip.len()).find(|&i| {
                    zip.by_index_raw(i)
                        .map(|f| analysis::normalize(f.name()) == name)
                        .unwrap_or(false)
                })?;
                let mut f = zip.by_index(idx).ok()?;
                if f.size() > 3_000_000 {
                    return None;
                }
                let mut buf = Vec::new();
                f.read_to_end(&mut buf).ok()?;
                Some(String::from_utf8_lossy(&buf).to_string())
            };
            let r = analysis::analyze(&entries, &stem_of(&file_name), &mut read_text);
            (entries, r)
        }
        "7z" => {
            let entries = list_7z(path)?;
            let mut no_read = |_: &str| -> Option<String> { None };
            let r = analysis::analyze(&entries, &stem_of(&file_name), &mut no_read);
            (entries, r)
        }
        "rar" if cfg!(feature = "rar") => {
            let entries = list_rar(path)?;
            let mut no_read = |_: &str| -> Option<String> { None };
            let r = analysis::analyze(&entries, &stem_of(&file_name), &mut no_read);
            (entries, r)
        }
        "rar" => {
            result.warnings.push(RAR_OFF.to_string());
            return Ok(result);
        }
        _ => {
            result
                .warnings
                .push("No reconozco este archivo como comprimido (.zip, .7z o .rar).".to_string());
            return Ok(result);
        }
    };

    result.total_files = entries.iter().filter(|e| !e.is_dir).count();
    result.total_size = entries.iter().map(|e| e.size).sum();
    result.apks = entries
        .iter()
        .filter(|e| !e.is_dir && e.name.to_lowercase().ends_with(".apk"))
        .map(|e| analysis::normalize(&e.name))
        .collect();
    if format == "7z" || format == "rar" {
        cands_result.2.push(
            "En archivos .7z y .rar no se leen los charts antes de extraer, así que el tipo de mod es aproximado.".to_string(),
        );
    }
    let (cands, full_game, warnings) = cands_result;
    result.candidates = cands;
    result.full_game = full_game;
    result.warnings = warnings;
    Ok(result)
}

#[tauri::command]
pub async fn analyze_archive(path: String) -> Result<Analysis, String> {
    logs::info(&format!("Analizando {path}"));
    let res = tauri::async_runtime::spawn_blocking(move || analyze_path(Path::new(&path)))
        .await
        .map_err(|e| format!("Error interno: {e}"))?;
    match &res {
        Ok(a) => logs::info(&format!(
            "Análisis: {} ({}), {} archivos, mods encontrados: {}",
            a.file_name,
            a.format,
            a.total_files,
            a.candidates
                .iter()
                .map(|c| format!("{} [{}]", c.name, c.kind))
                .collect::<Vec<_>>()
                .join(", ")
        )),
        Err(e) => logs::error(&format!("Análisis falló: {e}")),
    }
    res
}

pub(crate) fn emit_progress<R: Runtime>(app: &AppHandle<R>, id: &str, done: u64, total: u64) {
    let _ = app.emit(
        "fv-progress",
        Progress { id: id.to_string(), stage: "extract".into(), done, total },
    );
}

pub(crate) fn target_path(dest: &Path, parts: &[String]) -> Result<PathBuf, String> {
    let mut out = dest.to_path_buf();
    for p in parts {
        out.push(p);
    }
    if let Some(parent) = out.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("No se pudo crear {}: {e}", parent.display()))?;
    }
    Ok(out)
}

fn extract_zip<R: Runtime>(
    app: &AppHandle<R>,
    id: &str,
    archive: &Path,
    prefix: &str,
    dest: &Path,
) -> Result<u64, String> {
    let mut zip = open_zip(archive)?;
    let indices: Vec<(usize, Vec<String>)> = (0..zip.len())
        .filter_map(|i| {
            let f = zip.by_index_raw(i).ok()?;
            if f.is_dir() {
                return None;
            }
            analysis::relative_target(f.name(), prefix).map(|parts| (i, parts))
        })
        .collect();

    let total = indices.len() as u64;
    let mut done = 0u64;
    let mut last_emit = 0u64;
    for (i, parts) in indices {
        let out = target_path(dest, &parts)?;
        let mut f = zip
            .by_index(i)
            .map_err(|e| format!("No se pudo leer {} del ZIP: {e}", parts.join("/")))?;
        let mut w = File::create(&out).map_err(|e| format!("No se pudo escribir {}: {e}", out.display()))?;
        std::io::copy(&mut f, &mut w).map_err(|e| format!("Error al extraer {}: {e}", parts.join("/")))?;
        w.flush().ok();
        done += 1;
        let now = util::now_ms();
        if now - last_emit > 120 || done == total {
            last_emit = now;
            emit_progress(app, id, done, total);
        }
    }
    Ok(done)
}

fn extract_7z<R: Runtime>(
    app: &AppHandle<R>,
    id: &str,
    archive: &Path,
    prefix: &str,
    dest: &Path,
) -> Result<u64, String> {
    let mut reader = sevenz_rust::SevenZReader::open(archive, sevenz_rust::Password::empty())
        .map_err(|e| format!("No se pudo abrir el .7z: {e:?}"))?;
    let total = reader
        .archive()
        .files
        .iter()
        .filter(|f| !f.is_directory() && f.has_stream() && analysis::relative_target(f.name(), prefix).is_some())
        .count() as u64;
    let mut done = 0u64;
    let mut last_emit = 0u64;
    let mut failure: Option<String> = None;

    reader
        .for_each_entries(|entry, data| {
            if entry.is_directory() || !entry.has_stream() {
                return Ok(true);
            }
            let Some(parts) = analysis::relative_target(entry.name(), prefix) else {
                // Se lee y se descarta para seguir con el siguiente archivo.
                let _ = std::io::copy(data, &mut std::io::sink());
                return Ok(true);
            };
            let out = match target_path(dest, &parts) {
                Ok(o) => o,
                Err(e) => {
                    failure = Some(e);
                    return Ok(false);
                }
            };
            let result = File::create(&out).and_then(|mut w| std::io::copy(data, &mut w).map(|_| ()));
            if let Err(e) = result {
                failure = Some(format!("Error al extraer {}: {e}", parts.join("/")));
                return Ok(false);
            }
            done += 1;
            let now = util::now_ms();
            if now - last_emit > 120 || done == total {
                last_emit = now;
                emit_progress(app, id, done, total);
            }
            Ok(true)
        })
        .map_err(|e| format!("Error al extraer el .7z: {e:?}"))?;

    if let Some(e) = failure {
        return Err(e);
    }
    Ok(done)
}

#[cfg(feature = "rar")]
fn extract_rar<R: Runtime>(
    app: &AppHandle<R>,
    id: &str,
    archive: &Path,
    prefix: &str,
    dest: &Path,
) -> Result<u64, String> {
    let total = list_rar(archive)?
        .iter()
        .filter(|e| !e.is_dir && analysis::relative_target(&e.name, prefix).is_some())
        .count() as u64;
    let mut open = unrar::Archive::new(archive)
        .open_for_processing()
        .map_err(|e| format!("No se pudo abrir el .rar: {e:?}"))?;
    let mut done = 0u64;
    let mut last_emit = 0u64;
    while let Some(header) = open.read_header().map_err(|e| format!("Error leyendo el .rar: {e:?}"))? {
        let (is_file, name) = {
            let entry = header.entry();
            (entry.is_file(), entry.filename.to_string_lossy().replace('\\', "/"))
        };
        let target = if is_file { analysis::relative_target(&name, prefix) } else { None };
        open = match target {
            Some(parts) => {
                let out = target_path(dest, &parts)?;
                let next = header
                    .extract_to(&out)
                    .map_err(|e| format!("Error al extraer {}: {e:?}", parts.join("/")))?;
                done += 1;
                let now = util::now_ms();
                if now - last_emit > 120 || done == total {
                    last_emit = now;
                    emit_progress(app, id, done, total);
                }
                next
            }
            None => header.skip().map_err(|e| format!("Error leyendo el .rar: {e:?}"))?,
        };
    }
    Ok(done)
}

#[cfg(not(feature = "rar"))]
fn extract_rar<R: Runtime>(_: &AppHandle<R>, _: &str, _: &Path, _: &str, _: &Path) -> Result<u64, String> {
    Err(RAR_OFF.into())
}

pub(crate) fn extract_any<R: Runtime>(
    app: &AppHandle<R>,
    id: &str,
    archive: &Path,
    prefix: &str,
    dest: &Path,
) -> Result<u64, String> {
    match detect_format(archive).as_str() {
        "zip" => extract_zip(app, id, archive, prefix, dest),
        "7z" => extract_7z(app, id, archive, prefix, dest),
        "rar" => extract_rar(app, id, archive, prefix, dest),
        _ => Err("Formato de archivo no reconocido.".into()),
    }
}

/// Motores que leen pack.json (Psych y sus derivados).
pub const PACK_ENGINES: &[&str] = &["psych", "pslice", "nova", "js"];

/// Si el mod no trae pack.json (y no es de V-Slice), crea uno con el nombre de su carpeta.
/// Devuelve true si lo creó.
pub fn ensure_pack_json(dir: &Path) -> bool {
    if dir.join("pack.json").exists() || dir.join("_polymod_meta.json").exists() {
        return false;
    }
    let name = dir.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| "Mod".into());
    let json = serde_json::json!({
        "name": name,
        "description": "",
        "restart": false,
        "runsGlobally": false
    });
    match serde_json::to_string_pretty(&json) {
        Ok(text) => fs::write(dir.join("pack.json"), text).is_ok(),
        Err(_) => false,
    }
}

#[tauri::command]
pub async fn install_mod<R: Runtime>(
    app: AppHandle<R>,
    id: String,
    archive_path: String,
    prefix: String,
    engine_path: String,
    folder: String,
    name: String,
    replace: bool,
    meta: Option<serde_json::Value>,
) -> Result<String, String> {
    util::safe_name(&name)?;
    if folder != "mods" && folder != "addons" {
        return Err(format!("Carpeta no válida: {folder}"));
    }
    let dest_root = PathBuf::from(&engine_path).join(&folder);
    let dest = dest_root.join(name.trim());
    logs::info(&format!("Instalando «{name}» en {}", dest.display()));

    let result = tauri::async_runtime::spawn_blocking(move || -> Result<String, String> {
        fs::create_dir_all(&dest_root)
            .map_err(|e| format!("No se pudo crear {}: {e}", dest_root.display()))?;
        if dest.exists() {
            if replace {
                fs::remove_dir_all(&dest).map_err(|e| format!("No se pudo reemplazar el mod anterior: {e}"))?;
            } else {
                return Err(format!("Ya existe un mod llamado «{}» en {folder}/", dest.file_name().unwrap_or_default().to_string_lossy()));
            }
        }
        let archive = PathBuf::from(&archive_path);
        let count = extract_any(&app, &id, &archive, &prefix, &dest);
        match count {
            Ok(n) if n > 0 => {
                if let Some(m) = &meta {
                    let merged = crate::engines::merge_meta(crate::engines::read_meta(&dest), m);
                    let _ = crate::engines::write_meta(&dest, &merged);
                    // Psych y derivados necesitan pack.json para mostrar el mod con nombre.
                    let target = m.get("installedIn").and_then(|v| v.as_str()).unwrap_or("");
                    if folder == "mods" && PACK_ENGINES.contains(&target) {
                        if ensure_pack_json(&dest) {
                            logs::info("pack.json creado (el mod no traía uno)");
                        }
                    }
                }
                if folder == "mods" {
                    let engine = PathBuf::from(&engine_path);
                    let mod_name = dest.file_name().unwrap_or_default().to_string_lossy().to_string();
                    let _ = crate::modslist::update(&engine, |l| crate::modslist::set(l, &mod_name, true));
                }
                Ok(dest.to_string_lossy().to_string())
            }
            Ok(_) => {
                let _ = fs::remove_dir_all(&dest);
                Err("El mod no tenía archivos para extraer".to_string())
            }
            Err(e) => {
                // No dejamos un mod a medias.
                let _ = fs::remove_dir_all(&dest);
                Err(e)
            }
        }
    })
    .await
    .map_err(|e| format!("Error interno: {e}"))?;

    match &result {
        Ok(p) => logs::info(&format!("Mod instalado en {p}")),
        Err(e) => logs::error(&format!("Instalación falló: {e}")),
    }
    result
}

/// Extrae todo el comprimido en una carpeta (opción "Descomprimir todo").
#[tauri::command]
pub async fn extract_all<R: Runtime>(app: AppHandle<R>, id: String, archive_path: String, dest_dir: String) -> Result<String, String> {
    logs::info(&format!("Descomprimiendo todo {archive_path} → {dest_dir}"));
    let res = tauri::async_runtime::spawn_blocking(move || -> Result<String, String> {
        let dest = PathBuf::from(&dest_dir);
        fs::create_dir_all(&dest).map_err(|e| format!("No se pudo crear {}: {e}", dest.display()))?;
        extract_any(&app, &id, Path::new(&archive_path), "", &dest)?;
        Ok(dest.to_string_lossy().to_string())
    })
    .await
    .map_err(|e| format!("Error interno: {e}"))?;
    if let Err(e) = &res {
        logs::error(&format!("Descomprimir falló: {e}"));
    }
    res
}

/// Saca un solo archivo del comprimido (por ejemplo, un .apk) y devuelve su ruta.
#[tauri::command]
pub async fn extract_entry<R: Runtime>(
    app: AppHandle<R>,
    archive_path: String,
    entry: String,
    dest_dir: String,
) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || -> Result<String, String> {
        let base = entry.rsplit('/').next().unwrap_or("archivo").to_string();
        let dest = PathBuf::from(&dest_dir);
        fs::create_dir_all(&dest).map_err(|e| e.to_string())?;
        // Prefijo = carpeta del archivo; se extrae solo él.
        let prefix = match entry.rfind('/') {
            Some(i) => entry[..=i].to_string(),
            None => String::new(),
        };
        let tmp = dest.join(format!(".fv-{}", util::now_ms()));
        let archive = PathBuf::from(&archive_path);
        let res = match detect_format(&archive).as_str() {
            "zip" => {
                let mut zip = open_zip(&archive)?;
                let idx = (0..zip.len())
                    .find(|&i| zip.by_index_raw(i).map(|f| analysis::normalize(f.name()) == entry).unwrap_or(false))
                    .ok_or("No encontré el archivo dentro del comprimido")?;
                let mut f = zip.by_index(idx).map_err(|e| e.to_string())?;
                let out = dest.join(&base);
                let mut w = File::create(&out).map_err(|e| e.to_string())?;
                std::io::copy(&mut f, &mut w).map_err(|e| e.to_string())?;
                Ok(out)
            }
            "7z" | "rar" => {
                extract_any(&app, "entry", &archive, &prefix, &tmp)?;
                let found = tmp.join(&base);
                let out = dest.join(&base);
                fs::rename(&found, &out).map_err(|e| format!("No encontré {base} en el .7z: {e}"))?;
                Ok(out)
            }
            _ => Err("Formato no compatible".to_string()),
        };
        let _ = fs::remove_dir_all(&tmp);
        res.map(|p| p.to_string_lossy().to_string())
    })
    .await
    .map_err(|e| format!("Error interno: {e}"))?
}

/// Borra un archivo temporal (solo dentro de la caché de la app).
#[tauri::command]
pub fn delete_temp<R: Runtime>(app: AppHandle<R>, path: String) -> Result<(), String> {
    use tauri::Manager;
    let p = PathBuf::from(&path);
    let cache = app.path().app_cache_dir().map_err(|e| e.to_string())?;
    let data = app.path().app_data_dir().map_err(|e| e.to_string())?;
    let allowed = |base: &Path| -> bool {
        let base = base.to_string_lossy().to_string();
        // En Android la caché de Kotlin está en /data/user/0/<app>/cache, igual que la de Tauri.
        path.starts_with(&base) || path.contains("/cache/imports/") || path.contains("/cache/downloads/")
    };
    // Copias de trabajo de FunkVault (por ejemplo, mods del FNF oficial para revisarlos).
    let fv_temp = path.contains("/FunkVault/.temp/") || path.contains("/.FunkVault/.temp/");
    if !(allowed(&cache) || allowed(&data) || fv_temp) || path.contains("..") {
        return Err("Ruta temporal no permitida".into());
    }
    if p.is_file() {
        fs::remove_file(&p).map_err(|e| e.to_string())?;
    } else if fv_temp && p.is_dir() {
        fs::remove_dir_all(&p).map_err(|e| e.to_string())?;
    }
    Ok(())
}

/// Escribe bytes (por si se necesita guardar algo pequeño); no expuesto.
#[allow(dead_code)]
fn write_all(path: &Path, data: &[u8]) -> std::io::Result<()> {
    let mut f = File::create(path)?;
    f.write_all(data)
}

#[cfg(test)]
mod pack_tests {
    use super::*;

    #[test]
    fn creates_pack_only_when_missing() {
        let base = std::env::temp_dir().join(format!("fvpack-{}", util::now_ms()));
        let a = base.join("VS Hex");
        fs::create_dir_all(a.join("songs")).unwrap();
        assert!(ensure_pack_json(&a));
        let t = fs::read_to_string(a.join("pack.json")).unwrap();
        assert!(t.contains("\"VS Hex\""));
        // Ya tiene: no se toca.
        fs::write(a.join("pack.json"), "{\"name\":\"Otro\"}").unwrap();
        assert!(!ensure_pack_json(&a));
        assert!(fs::read_to_string(a.join("pack.json")).unwrap().contains("Otro"));
        // V-Slice: no lleva pack.json.
        let b = base.join("vs");
        fs::create_dir_all(&b).unwrap();
        fs::write(b.join("_polymod_meta.json"), "{}").unwrap();
        assert!(!ensure_pack_json(&b));
        let _ = fs::remove_dir_all(&base);
    }
}

#[derive(Serialize, Default)]
pub struct ApkKind {
    /// Hecho con Haxe/Lime (como los juegos de FNF).
    pub game: bool,
    /// Pistas de qué base es ("psych", "codename", "vslice"…), si se nota.
    pub engine: String,
    pub files: usize,
}

/// Mira por dentro un APK (es un .zip) para saber si es un juego de FNF o una app normal.
#[tauri::command]
pub async fn apk_kind(path: String) -> Result<ApkKind, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let f = std::fs::File::open(&path).map_err(|e| format!("No se pudo abrir el APK: {e}"))?;
        let mut z = zip::ZipArchive::new(f).map_err(|_| "El APK está dañado o no es un APK".to_string())?;
        let mut out = ApkKind { files: z.len(), ..Default::default() };
        let mut haxe = false;
        let mut fnf = false;
        for i in 0..z.len() {
            let Ok(e) = z.by_index_raw(i) else { continue };
            let n = e.name().to_lowercase();
            if n.ends_with("libapplicationmain.so") || n.ends_with("liblime.so") || n.contains("/lime.ndll") {
                haxe = true;
            }
            if n.starts_with("assets/assets/shared/") || n.starts_with("assets/assets/songs/") || n.starts_with("assets/manifest/") || n.contains("funkin") {
                fnf = true;
            }
            if out.engine.is_empty() {
                if n.contains("psych") {
                    out.engine = "psych".into();
                } else if n.contains("codename") {
                    out.engine = "codename".into();
                } else if n.contains("pslice") || n.contains("p-slice") {
                    out.engine = "pslice".into();
                } else if n.contains("novaflare") {
                    out.engine = "nova".into();
                }
            }
        }
        out.game = haxe || fnf;
        Ok(out)
    })
    .await
    .map_err(|e| format!("Error interno: {e}"))?
}
