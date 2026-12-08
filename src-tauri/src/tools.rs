//! Herramientas: espacio por mod, perfiles de mods, respaldos de motores,
//! revisión de optimización (modo creador) y archivos de texto de FunkVault.

use crate::archive::Progress;
use crate::engines::{self, list_mods_impl};
use crate::{library, logs, util};
use serde::Serialize;
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use tauri::{AppHandle, Emitter, Runtime};

// ---------- Archivos de texto propios (perfiles, notas) ----------

#[tauri::command]
pub fn fv_read_text(path: String) -> Result<String, String> {
    library::check_inside(&path)?;
    let p = PathBuf::from(&path);
    if !p.exists() {
        return Ok(String::new());
    }
    if fs::metadata(&p).map(|m| m.len()).unwrap_or(0) > 4_000_000 {
        return Err("El archivo es demasiado grande".into());
    }
    fs::read_to_string(&p).map_err(|e| format!("No se pudo leer {}: {e}", p.display()))
}

#[tauri::command]
pub fn fv_write_text(path: String, text: String) -> Result<(), String> {
    library::check_inside(&path)?;
    if text.len() > 4_000_000 {
        return Err("Texto demasiado grande".into());
    }
    let p = PathBuf::from(&path);
    if let Some(parent) = p.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    // Se escribe a un temporal y luego se reemplaza, para no dejar el archivo a medias.
    let tmp = p.with_extension("tmp");
    fs::write(&tmp, text).map_err(|e| format!("No se pudo guardar: {e}"))?;
    fs::rename(&tmp, &p).map_err(|e| format!("No se pudo guardar: {e}"))
}

// ---------- Espacio por mod ----------

#[derive(Serialize)]
pub struct ModUsage {
    pub id: String,
    pub title: String,
    pub enabled: bool,
    pub in_disabled: bool,
    pub size: u64,
    pub files: u64,
}

/// Tamaño y número de archivos de una carpeta (sin seguir enlaces).
pub fn tree_stats(dir: &Path) -> (u64, u64) {
    let mut size = 0u64;
    let mut files = 0u64;
    let mut stack = vec![dir.to_path_buf()];
    while let Some(p) = stack.pop() {
        let Ok(rd) = fs::read_dir(&p) else { continue };
        for e in rd.flatten() {
            let Ok(ft) = e.file_type() else { continue };
            if ft.is_dir() {
                stack.push(e.path());
            } else if ft.is_file() {
                size += e.metadata().map(|m| m.len()).unwrap_or(0);
                files += 1;
            }
        }
    }
    (size, files)
}

#[tauri::command]
pub async fn mods_usage(engine_path: String, folder: String) -> Result<Vec<ModUsage>, String> {
    engines::check_folder(&folder)?;
    tauri::async_runtime::spawn_blocking(move || {
        let engine = PathBuf::from(&engine_path);
        list_mods_impl(&engine, &folder)
            .mods
            .into_iter()
            .map(|m| {
                let dir = engines::mod_dir(&engine, &folder, &m.id, m.in_disabled);
                let (size, files) = tree_stats(&dir);
                ModUsage { id: m.id, title: m.title, enabled: m.enabled, in_disabled: m.in_disabled, size, files }
            })
            .collect()
    })
    .await
    .map_err(|e| format!("Error interno: {e}"))
}

// ---------- Perfiles ----------

/// Mods que hay que cambiar para que queden activos exactamente los de `wanted`.
/// Devuelve (id, activar, estaba_en_disabled).
pub fn profile_changes(mods: &[(String, bool, bool)], wanted: &[String]) -> Vec<(String, bool, bool)> {
    mods.iter()
        .filter_map(|(id, enabled, in_disabled)| {
            let want = wanted.iter().any(|w| w == id);
            if want != *enabled {
                Some((id.clone(), want, *in_disabled))
            } else {
                None
            }
        })
        .collect()
}

#[derive(Serialize)]
pub struct ProfileResult {
    pub changed: u32,
    pub missing: Vec<String>,
    pub errors: Vec<String>,
}

#[tauri::command]
pub async fn apply_profile(engine_path: String, folder: String, enabled: Vec<String>) -> Result<ProfileResult, String> {
    engines::check_folder(&folder)?;
    tauri::async_runtime::spawn_blocking(move || {
        let engine = PathBuf::from(&engine_path);
        let list = list_mods_impl(&engine, &folder);
        let current: Vec<(String, bool, bool)> =
            list.mods.iter().map(|m| (m.id.clone(), m.enabled, m.in_disabled)).collect();
        let missing = enabled
            .iter()
            .filter(|w| !current.iter().any(|(id, _, _)| id == *w))
            .cloned()
            .collect();
        let mut res = ProfileResult { changed: 0, missing, errors: Vec::new() };
        for (id, want, in_disabled) in profile_changes(&current, &enabled) {
            match engines::toggle_impl(&engine, &folder, &id, want, in_disabled) {
                Ok(()) => res.changed += 1,
                Err(e) => res.errors.push(format!("{id}: {e}")),
            }
        }
        logs::info(&format!("Perfil aplicado en {engine_path}: {} cambios", res.changed));
        res
    })
    .await
    .map_err(|e| format!("Error interno: {e}"))
}

// ---------- Respaldos ----------

/// Carpetas y archivos de un motor que entran en el respaldo.
const BACKUP_ITEMS: &[&str] = &["mods", "addons", "disabled-mods", "disabled-addons", "modsList.txt"];
pub const BACKUP_INFO: &str = "funkvault-respaldo.json";

fn collect_files(base: &Path, dir: &Path, out: &mut Vec<(PathBuf, String)>) {
    let Ok(rd) = fs::read_dir(dir) else { return };
    for e in rd.flatten() {
        let p = e.path();
        let Ok(ft) = e.file_type() else { continue };
        if ft.is_dir() {
            collect_files(base, &p, out);
        } else if ft.is_file() {
            if let Ok(rel) = p.strip_prefix(base) {
                out.push((p.clone(), rel.to_string_lossy().replace('\\', "/")));
            }
        }
    }
}

#[tauri::command]
pub async fn backup_engine<R: Runtime>(
    app: AppHandle<R>,
    id: String,
    engine_path: String,
    engine_name: String,
    out_dir: String,
) -> Result<String, String> {
    library::check_inside(&format!("{out_dir}/"))?;
    let res = tauri::async_runtime::spawn_blocking(move || -> Result<String, String> {
        let engine = PathBuf::from(&engine_path);
        if !engine.is_dir() {
            return Err("No se encontró la carpeta del motor".into());
        }
        let mut files = Vec::new();
        for item in BACKUP_ITEMS {
            let p = engine.join(item);
            if p.is_dir() {
                collect_files(&engine, &p, &mut files);
            } else if p.is_file() {
                files.push((p, item.to_string()));
            }
        }
        if files.is_empty() {
            return Err("Este motor no tiene mods para respaldar".into());
        }
        let out_dir = PathBuf::from(&out_dir);
        fs::create_dir_all(&out_dir).map_err(|e| e.to_string())?;
        let folder_name = engine.file_name().unwrap_or_default().to_string_lossy().trim_start_matches('.').to_string();
        let out = out_dir.join(format!("{}_{}.zip", util::clean_file_name(&folder_name), stamp()));
        let file = File::create(&out).map_err(|e| format!("No se pudo crear el respaldo: {e}"))?;
        let mut zip = zip::ZipWriter::new(file);
        let opts = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Deflated)
            .large_file(true);
        let total = files.len() as u64;
        let mut last = 0u64;
        let mut write_all = || -> Result<(), String> {
            let info = serde_json::json!({
                "app": "FunkVault",
                "engine": engine_name,
                "folder": engine.file_name().unwrap_or_default().to_string_lossy(),
                "files": total,
                "created": util::now_ms(),
            });
            zip.start_file(BACKUP_INFO, opts.clone()).map_err(|e| e.to_string())?;
            zip.write_all(info.to_string().as_bytes()).map_err(|e| e.to_string())?;
            let mut buf = vec![0u8; 256 * 1024];
            for (i, (path, rel)) in files.iter().enumerate() {
                zip.start_file(rel.as_str(), opts.clone()).map_err(|e| e.to_string())?;
                let mut f = File::open(path).map_err(|e| format!("{rel}: {e}"))?;
                loop {
                    let n = f.read(&mut buf).map_err(|e| format!("{rel}: {e}"))?;
                    if n == 0 {
                        break;
                    }
                    zip.write_all(&buf[..n]).map_err(|e| e.to_string())?;
                }
                let done = i as u64 + 1;
                let now = util::now_ms();
                if now - last > 150 || done == total {
                    last = now;
                    let _ = app.emit("fv-progress", Progress { id: id.clone(), stage: "backup".into(), done, total });
                }
            }
            Ok(())
        };
        if let Err(e) = write_all() {
            drop(zip);
            let _ = fs::remove_file(&out);
            return Err(format!("Error al respaldar: {e}"));
        }
        zip.finish().map_err(|e| format!("Error al cerrar el respaldo: {e}"))?;
        Ok(out.to_string_lossy().to_string())
    })
    .await
    .map_err(|e| format!("Error interno: {e}"))?;
    match &res {
        Ok(p) => logs::info(&format!("Respaldo creado: {p}")),
        Err(e) => logs::error(&format!("Respaldo falló: {e}")),
    }
    res
}

/// Lee los datos del respaldo (motor, fecha, archivos) sin extraerlo.
#[tauri::command]
pub async fn backup_info(path: String) -> Result<serde_json::Value, String> {
    tauri::async_runtime::spawn_blocking(move || -> Result<serde_json::Value, String> {
        let f = File::open(&path).map_err(|e| e.to_string())?;
        let mut zip = zip::ZipArchive::new(f).map_err(|e| format!("Respaldo dañado: {e}"))?;
        let mut entry = zip.by_name(BACKUP_INFO).map_err(|_| "No es un respaldo de FunkVault".to_string())?;
        let mut text = String::new();
        entry.read_to_string(&mut text).map_err(|e| e.to_string())?;
        serde_json::from_str(&text).map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| format!("Error interno: {e}"))?
}

/// Extrae el respaldo dentro de la carpeta del motor (reemplaza los archivos que ya existan).
#[tauri::command]
pub async fn restore_backup<R: Runtime>(app: AppHandle<R>, id: String, path: String, engine_path: String) -> Result<u64, String> {
    logs::info(&format!("Restaurando {path} en {engine_path}"));
    let res = tauri::async_runtime::spawn_blocking(move || -> Result<u64, String> {
        let engine = PathBuf::from(&engine_path);
        fs::create_dir_all(&engine).map_err(|e| e.to_string())?;
        let n = crate::archive::extract_any(&app, &id, Path::new(&path), "", &engine)?;
        let _ = fs::remove_file(engine.join(BACKUP_INFO));
        Ok(n)
    })
    .await
    .map_err(|e| format!("Error interno: {e}"))?;
    if let Err(e) = &res {
        logs::error(&format!("Restaurar falló: {e}"));
    }
    res
}

fn stamp() -> String {
    // AAAA-MM-DD_HH-MM (hora UTC) sin depender de crates de fechas.
    let secs = util::now_ms() / 1000;
    let days = (secs / 86_400) as i64;
    let rem = secs % 86_400;
    let (y, m, d) = civil_from_days(days);
    format!("{y:04}-{m:02}-{d:02}_{:02}-{:02}", rem / 3600, (rem % 3600) / 60)
}

/// Días desde 1970-01-01 → (año, mes, día). Algoritmo de Howard Hinnant.
pub fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = (if z >= 0 { z } else { z - 146_096 }) / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = (if mp < 10 { mp + 3 } else { mp - 9 }) as u32;
    (if m <= 2 { y + 1 } else { y }, m, d)
}

// ---------- Revisión de optimización (modo creador) ----------

#[derive(Serialize, Clone)]
pub struct Issue {
    /// bad | warn | info
    pub level: String,
    pub path: String,
    pub text: String,
    pub size: u64,
}

#[derive(Serialize, Default)]
pub struct Audit {
    pub size: u64,
    pub files: u64,
    pub images: u64,
    pub images_size: u64,
    pub audio: u64,
    pub audio_size: u64,
    pub videos: u64,
    pub videos_size: u64,
    pub shaders: u64,
    pub scripts: u64,
    pub songs: u64,
    pub weeks: u64,
    pub issues: Vec<Issue>,
}

/// Ancho y alto de un PNG leyendo su cabecera.
pub fn png_size(head: &[u8]) -> Option<(u32, u32)> {
    if head.len() < 24 || &head[..8] != b"\x89PNG\r\n\x1a\n" || &head[12..16] != b"IHDR" {
        return None;
    }
    let w = u32::from_be_bytes([head[16], head[17], head[18], head[19]]);
    let h = u32::from_be_bytes([head[20], head[21], head[22], head[23]]);
    Some((w, h))
}

/// Qué tan pesada es una imagen para un móvil.
pub fn image_issue(w: u32, h: u32, size: u64) -> Option<(&'static str, String)> {
    if w > 8192 || h > 8192 {
        return Some(("bad", format!("{w}×{h}: más de 8192 px, muchos móviles no la cargan (lo ideal es hasta 4096 × 4096)")));
    }
    if w > 4096 || h > 4096 {
        return Some(("warn", format!("{w}×{h}: pasa de 4096 × 4096, puede ser un poco pesada (hasta 4096 está bien)")));
    }
    if size > 6 * 1024 * 1024 {
        return Some(("warn", format!("{w}×{h} y {} MB: comprímela", size / (1024 * 1024))));
    }
    None
}

pub fn audio_issue(ext: &str, size: u64) -> Option<(&'static str, String)> {
    let mb = size as f64 / (1024.0 * 1024.0);
    if ext == "wav" && size > 1024 * 1024 {
        return Some(("warn", format!("WAV de {mb:.1} MB: en OGG pesaría mucho menos")));
    }
    if ext == "ogg" && size > 10 * 1024 * 1024 {
        return Some(("warn", format!("OGG de {mb:.1} MB: baja la calidad (bitrate)")));
    }
    if ext == "mp3" {
        return Some(("info", "MP3: los motores de FNF usan OGG".to_string()));
    }
    None
}

pub fn audit_dir(dir: &Path) -> Audit {
    let mut a = Audit::default();
    let mut stack = vec![(dir.to_path_buf(), String::new())];
    let mut head = [0u8; 24];
    while let Some((p, rel)) = stack.pop() {
        let Ok(rd) = fs::read_dir(&p) else { continue };
        for e in rd.flatten() {
            let name = e.file_name().to_string_lossy().to_string();
            let r = if rel.is_empty() { name.clone() } else { format!("{rel}/{name}") };
            let Ok(ft) = e.file_type() else { continue };
            if ft.is_dir() {
                if rel.is_empty() && name.eq_ignore_ascii_case("songs") {
                    a.songs = fs::read_dir(e.path()).map(|d| d.flatten().filter(|x| x.path().is_dir()).count() as u64).unwrap_or(0);
                }
                stack.push((e.path(), r));
                continue;
            }
            if !ft.is_file() {
                continue;
            }
            let size = e.metadata().map(|m| m.len()).unwrap_or(0);
            a.size += size;
            a.files += 1;
            let ext = name.rsplit('.').next().unwrap_or("").to_lowercase();
            let mut push = |level: &str, text: String| {
                a.issues.push(Issue { level: level.into(), path: r.clone(), text, size });
            };
            match ext.as_str() {
                "png" => {
                    a.images += 1;
                    a.images_size += size;
                    let n = File::open(e.path()).and_then(|mut f| f.read(&mut head)).unwrap_or(0);
                    if let Some((w, h)) = png_size(&head[..n]) {
                        if let Some((lvl, t)) = image_issue(w, h, size) {
                            push(lvl, t);
                        }
                    }
                }
                "jpg" | "jpeg" | "webp" => {
                    a.images += 1;
                    a.images_size += size;
                }
                "ogg" | "mp3" | "wav" => {
                    a.audio += 1;
                    a.audio_size += size;
                    if let Some((lvl, t)) = audio_issue(&ext, size) {
                        push(lvl, t);
                    }
                }
                "mp4" | "webm" | "mov" => {
                    a.videos += 1;
                    a.videos_size += size;
                    if size > 40 * 1024 * 1024 {
                        push("warn", format!("Video de {} MB: baja la resolución o el bitrate", size / (1024 * 1024)));
                    }
                }
                "frag" | "vert" | "glsl" => a.shaders += 1,
                "lua" | "hx" | "hxs" | "hscript" | "hxc" => a.scripts += 1,
                "json" if r.to_lowercase().starts_with("weeks/") => a.weeks += 1,
                _ => {}
            }
        }
    }
    if a.shaders > 0 {
        a.issues.push(Issue {
            level: "info".into(),
            path: "shaders/".into(),
            text: format!("{} shader(s): pueden ir lento en gama baja", a.shaders),
            size: 0,
        });
    }
    let rank = |l: &str| match l {
        "bad" => 0,
        "warn" => 1,
        _ => 2,
    };
    a.issues.sort_by(|x, y| rank(&x.level).cmp(&rank(&y.level)).then(y.size.cmp(&x.size)));
    a.issues.truncate(80);
    a
}

#[tauri::command]
pub async fn audit_mod(mod_path: String) -> Result<Audit, String> {
    let dir = PathBuf::from(&mod_path);
    if !dir.is_dir() || mod_path.contains("..") {
        return Err("No se encontró la carpeta del mod".into());
    }
    tauri::async_runtime::spawn_blocking(move || audit_dir(&dir))
        .await
        .map_err(|e| format!("Error interno: {e}"))
}
