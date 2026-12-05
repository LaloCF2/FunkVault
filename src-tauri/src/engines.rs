//! Detección de motores de FNF y gestión de sus mods.
//!
//! Basado en `mods_togglers.rs` de Solar Launcher, adaptado a las
//! carpetas que usan los ports de Android (`/storage/emulated/0/.PsychEngine`, etc.).

use serde::Serialize;
use std::fs;
use std::path::{Path, PathBuf};

/// Motores conocidos: (carpeta, nombre visible, tipo).
/// El tipo decide el color e ícono en la interfaz.
const KNOWN_ENGINES: &[(&str, &str, &str)] = &[
    (".PsychEngine", "Psych Engine", "psych"),
    (".PsychEnginev1.0.4", "Psych Engine 1.0.4", "psych"),
    (".PsychEngineOpt", "Psych Engine Optimizado", "psych"),
    (".PsychEngineEK", "Psych Engine EK", "psych"),
    (".PsychEngineExtraKeys", "Psych Engine Extra Keys", "psych"),
    (".PSlice", "P-Slice", "pslice"),
    (".PSliceEngine", "P-Slice Engine", "pslice"),
    (".NovaFlare", "NovaFlare Engine", "nova"),
    (".CodenameEngine", "Codename Engine", "codename"),
    (".JSEngine", "JS Engine", "js"),
];

/// Carpetas donde un motor puede guardar mods.
const MOD_FOLDERS: &[&str] = &["mods", "addons"];

/// Carpetas que vienen dentro de `mods/` en Psych y no son mods.
const GLOBAL_FOLDERS: &[&str] = &[
    "achievements",
    "characters",
    "custom_events",
    "custom_notetypes",
    "data",
    "fonts",
    "images",
    "music",
    "portraits",
    "scripts",
    "shaders",
    "songs",
    "sounds",
    "stages",
    "videos",
    "weeks",
    "dialogue",
    "notetypes",
    "events",
    "states",
    "substates",
    "options",
    "translations",
    "locales",
    "menus",
    "credits",
    "replays",
    "noteskins",
    "splashes",
];

#[derive(Serialize)]
pub struct ModFolder {
    /// "mods" o "addons".
    pub name: String,
    pub path: String,
    pub exists: bool,
    /// Mods activos.
    pub enabled: usize,
    /// Mods desactivados (guardados en `disabled-<carpeta>`).
    pub disabled: usize,
}

#[derive(Serialize)]
pub struct Engine {
    pub id: String,
    pub name: String,
    pub kind: String,
    pub path: String,
    /// false si se detectó solo porque tiene carpeta mods/ o addons/.
    pub known: bool,
    pub folders: Vec<ModFolder>,
    /// true si Android no deja leer la carpeta directo (Android/data de otra app):
    /// entonces se usa el acceso de carpeta del sistema (SAF) desde Kotlin.
    pub locked: bool,
    /// Paquete de la app dueña (para Android/data/<paquete>).
    pub pkg: String,
}

#[derive(Serialize)]
pub struct ModItem {
    /// Nombre de la carpeta del mod.
    pub id: String,
    /// Nombre bonito (de pack.json si existe).
    pub title: String,
    pub description: String,
    /// Activo de verdad (según la carpeta y modsList.txt).
    pub enabled: bool,
    /// true si la carpeta está en disabled-mods/ (forma antigua de desactivar).
    pub in_disabled: bool,
    /// pack.png como data URL (si existe y es pequeño).
    pub icon: Option<String>,
    /// Datos de FunkVault guardados en la carpeta (.funkvault.json).
    pub meta: Option<serde_json::Value>,
}

#[derive(Serialize)]
pub struct ModList {
    pub mods: Vec<ModItem>,
    /// Carpetas que no son mods (fonts, images, scripts...) y se ocultan.
    pub hidden: Vec<String>,
    /// true si este motor usa modsList.txt (Psych y derivados).
    pub uses_list: bool,
}

fn is_global_folder(folder: &str, name: &str) -> bool {
    folder == "mods" && GLOBAL_FOLDERS.contains(&name.to_lowercase().as_str())
}

/// Una carpeta es mod si no es de personalización global y trae
/// archivos o carpetas típicas de un mod.
fn is_mod_dir(path: &Path, folder: &str) -> bool {
    let name = path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
    // Un mod de V-Slice siempre trae _polymod_meta.json, se llame como se llame.
    if path.join("_polymod_meta.json").is_file() {
        return true;
    }
    if is_global_folder(folder, &name) {
        return false;
    }
    let Ok(entries) = fs::read_dir(path) else { return false };
    for e in entries.flatten() {
        let n = e.file_name().to_string_lossy().to_lowercase();
        let is_dir = e.path().is_dir();
        if is_dir && crate::analysis::MOD_DIRS.contains(&n.as_str()) {
            return true;
        }
        if !is_dir && (crate::analysis::MARKER_FILES.contains(&n.as_str()) || n == "pack.png") {
            return true;
        }
    }
    false
}

/// Nombres de las subcarpetas que son mods.
fn mod_names(dir: &Path, folder: &str) -> Vec<String> {
    match fs::read_dir(dir) {
        Ok(entries) => entries
            .flatten()
            .filter(|e| e.path().is_dir() && is_mod_dir(&e.path(), folder))
            .map(|e| e.file_name().to_string_lossy().to_string())
            .collect(),
        Err(_) => Vec::new(),
    }
}

/// (activos, desactivados) de una carpeta del motor.
fn count_mods(engine: &Path, folder: &str) -> (usize, usize) {
    let names = mod_names(&engine.join(folder), folder);
    let in_disabled = mod_names(&disabled_dir(engine, folder), folder).len();
    if folder == "mods" && crate::modslist::engine_uses(engine) {
        let lines = crate::modslist::read(engine);
        let on = names
            .iter()
            .filter(|n| crate::modslist::state_of(&lines, n).unwrap_or(true))
            .count();
        (on, names.len() - on + in_disabled)
    } else {
        (names.len(), in_disabled)
    }
}

pub(crate) fn disabled_dir(engine: &Path, folder: &str) -> PathBuf {
    engine.join(format!("disabled-{folder}"))
}

fn build_engine(path: &Path, name: &str, kind: &str, known: bool) -> Engine {
    let mut folders: Vec<ModFolder> = MOD_FOLDERS
        .iter()
        .map(|f| {
            let dir = path.join(f);
            let (enabled, disabled) = count_mods(path, f);
            ModFolder {
                name: f.to_string(),
                path: dir.to_string_lossy().to_string(),
                exists: dir.is_dir(),
                enabled,
                disabled,
            }
        })
        .collect();

    // Solo mostramos addons/ si existe; mods/ siempre (se crea al usarse).
    folders.retain(|f| f.name == "mods" || f.exists);

    // En Android/data/<paquete>/files el nombre útil es el del paquete.
    let id_path = if path.file_name().map(|n| n == "files").unwrap_or(false) { path.parent().unwrap_or(path) } else { path };
    let id = id_path
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_default();
    let in_app_storage = path.to_string_lossy().contains("/Android/data/") || path.to_string_lossy().contains("/Android/obb/");
    Engine {
        pkg: if in_app_storage { id.clone() } else { String::new() },
        id,
        name: name.to_string(),
        kind: kind.to_string(),
        path: path.to_string_lossy().to_string(),
        known,
        folders,
        locked: false,
    }
}

/// Motor dentro de Android/data/<paquete>/files que Android no deja leer directo.
/// Se muestra igual: la interfaz pide acceso a la carpeta con el selector del sistema.
fn locked_engine(path: &Path, name: &str, kind: &str, pkg: &str) -> Engine {
    Engine {
        id: pkg.to_string(),
        name: name.to_string(),
        kind: kind.to_string(),
        path: path.to_string_lossy().to_string(),
        known: true,
        folders: vec![ModFolder {
            name: "mods".into(),
            path: path.join("mods").to_string_lossy().to_string(),
            exists: true,
            enabled: 0,
            disabled: 0,
        }],
        locked: true,
        pkg: pkg.to_string(),
    }
}

/// Si la ruta es Android/data/<paquete> (o algo dentro), devuelve (carpeta del paquete, paquete).
fn app_data_pkg(path: &Path) -> Option<(PathBuf, String)> {
    let s = path.to_string_lossy().to_string();
    for base in ["/Android/data/", "/Android/obb/"] {
        if let Some(i) = s.find(base) {
            let rest = &s[i + base.len()..];
            let pkg = rest.split('/').next().unwrap_or("").to_string();
            if pkg.is_empty() {
                return None;
            }
            return Some((PathBuf::from(format!("{}{}{}", &s[..i], base, pkg)), pkg));
        }
    }
    None
}

/// Nombre y tipo de un paquete conocido (o uno genérico si "suena" a FNF).
fn app_engine_info(pkg: &str) -> (String, String) {
    if let Some((_, n, k)) = APP_ENGINES.iter().find(|(p, _, _)| *p == pkg) {
        return (n.to_string(), k.to_string());
    }
    let l = pkg.to_lowercase();
    let kind = if l.contains("psych") { "psych" } else if l.contains("codename") { "codename" } else { "vslice" };
    (pkg.to_string(), kind.to_string())
}

/// Arma el motor de una carpeta de app (Android/data u obb): normal si se puede leer, "con candado" si no.
fn app_folder_engine(pkg_dir: &Path, pkg: &str) -> Option<Engine> {
    let (name, kind) = app_engine_info(pkg);
    // Los archivos van en <paquete>/files (Android/data) o directo en <paquete> (Android/obb).
    for p in [pkg_dir.join("files"), pkg_dir.to_path_buf()] {
        if p.join("mods").is_dir() && fs::read_dir(p.join("mods")).is_ok() {
            let mut e = build_engine(&p, &name, &kind, true);
            e.pkg = pkg.to_string();
            return Some(e);
        }
    }
    // Existe pero no se deja leer: Android 11+ con Android/data de otra app.
    if pkg_dir.is_dir() && fs::read_dir(pkg_dir).is_err() && pkg_dir.to_string_lossy().contains("/Android/data/") {
        return Some(locked_engine(&pkg_dir.join("files"), &name, &kind, pkg));
    }
    None
}

fn has_mod_folder(path: &Path) -> bool {
    MOD_FOLDERS.iter().any(|f| path.join(f).is_dir())
}

/// Busca los motores instalados en la raíz del almacenamiento.
/// `extra_paths` son carpetas que el usuario agregó a mano.
#[tauri::command]
pub async fn scan_engines(root: String, extra_paths: Vec<String>) -> Result<Vec<Engine>, String> {
    tauri::async_runtime::spawn_blocking(move || scan_engines_impl(root, extra_paths))
        .await
        .map_err(|e| format!("Error interno: {e}"))?
}

fn scan_engines_impl(root: String, extra_paths: Vec<String>) -> Result<Vec<Engine>, String> {
    let root = PathBuf::from(&root);
    if !root.is_dir() {
        return Err(format!("No se encontró el almacenamiento en {}", root.display()));
    }

    let mut engines = Vec::new();
    let mut seen: Vec<PathBuf> = Vec::new();

    // 1. Motores conocidos.
    for (folder, name, kind) in KNOWN_ENGINES {
        let path = root.join(folder);
        if path.is_dir() {
            engines.push(build_engine(&path, name, kind, true));
            seen.push(path);
        }
    }

    // 2. Cualquier otra carpeta oculta con mods/ o addons/ (otras bases).
    if let Ok(entries) = fs::read_dir(&root) {
        let mut others: Vec<PathBuf> = entries
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.is_dir())
            .filter(|p| {
                p.file_name()
                    .map(|n| n.to_string_lossy().starts_with('.'))
                    .unwrap_or(false)
            })
            .filter(|p| !seen.contains(p))
            .filter(|p| has_mod_folder(p))
            .collect();
        others.sort();
        for path in others {
            let name = path
                .file_name()
                .map(|n| n.to_string_lossy().trim_start_matches('.').to_string())
                .unwrap_or_default();
            engines.push(build_engine(&path, &name, "other", false));
            seen.push(path);
        }
    }

    // 3. FNF oficial (V-Slice móvil) y otras apps que guardan sus mods en Android/data u obb.
    //    Si Android deja leer, se usa directo; si no (Android 11+), sale con candado y
    //    la interfaz pide permiso de la carpeta con el selector del sistema.
    for (path, name, kind) in app_storage_engines(&root) {
        if !seen.contains(&path) {
            let mut e = build_engine(&path, &name, &kind, true);
            e.pkg = path
                .components()
                .rev()
                .map(|c| c.as_os_str().to_string_lossy().to_string())
                .find(|c| c != "files")
                .unwrap_or_default();
            engines.push(e);
            seen.push(path);
        }
    }
    for (pkg, _, _) in APP_ENGINES {
        let pkg_dir = root.join("Android/data").join(pkg);
        if let Some(e) = app_folder_engine(&pkg_dir, pkg) {
            let p = PathBuf::from(&e.path);
            if !seen.contains(&p) {
                seen.push(p);
                engines.push(e);
            }
        }
    }

    // 4. Carpetas agregadas a mano.
    for extra in extra_paths {
        let path = PathBuf::from(extra.trim().trim_end_matches('/'));
        // Android/data/<paquete>: se busca su files/mods (o se pide acceso si está bloqueada).
        if let Some((pkg_dir, pkg)) = app_data_pkg(&path) {
            if let Some(e) = app_folder_engine(&pkg_dir, &pkg) {
                let p = PathBuf::from(&e.path);
                if !seen.contains(&p) {
                    seen.push(p);
                    engines.push(e);
                }
                continue;
            }
        }
        if path.is_dir() && !seen.contains(&path) {
            let name = path
                .file_name()
                .map(|n| n.to_string_lossy().trim_start_matches('.').to_string())
                .unwrap_or_else(|| "Motor".to_string());
            engines.push(build_engine(&path, &name, "other", false));
            seen.push(path);
        }
    }

    Ok(engines)
}

/// Paquetes conocidos de FNF que guardan mods en Android/data/<paquete>/files/mods.
const APP_ENGINES: &[(&str, &str, &str)] = &[("me.funkin.fnf", "Friday Night Funkin' (V-Slice)", "vslice")];

fn app_storage_engines(root: &Path) -> Vec<(PathBuf, String, String)> {
    let mut out = Vec::new();
    for base in ["Android/obb", "Android/data"] {
        let dir = root.join(base);
        let Ok(rd) = fs::read_dir(&dir) else { continue };
        for e in rd.flatten() {
            let pkg = e.file_name().to_string_lossy().to_string();
            // En Android/data los archivos van en <paquete>/files
            let candidates = [e.path(), e.path().join("files")];
            for p in candidates {
                if !p.join("mods").is_dir() {
                    continue;
                }
                let known = APP_ENGINES.iter().find(|(k, _, _)| *k == pkg);
                let looks_fnf = known.is_some() || pkg.to_lowercase().contains("funkin") || pkg.to_lowercase().contains("fnf");
                if !looks_fnf {
                    continue;
                }
                let (name, kind) = match known {
                    Some((_, n, k)) => (n.to_string(), k.to_string()),
                    None => (pkg.clone(), "vslice".to_string()),
                };
                if !out.iter().any(|(q, _, _): &(PathBuf, String, String)| q == &p) {
                    out.push((p, name, kind));
                }
                break;
            }
        }
    }
    out
}

/// Título y descripción de _polymod_meta.json (mods de V-Slice).
fn read_polymod(dir: &Path) -> (Option<String>, String) {
    let Ok(text) = fs::read_to_string(dir.join("_polymod_meta.json")) else {
        return (None, String::new());
    };
    let title = crate::util::json_string_field(&text, "title")
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());
    let description = crate::util::json_string_field(&text, "description").unwrap_or_default().trim().to_string();
    (title, description)
}

/// Lee nombre y descripción del pack.json de Psych, si existe.
/// Se lee "a mano" porque muchos pack.json traen errores de formato.
fn read_pack(dir: &Path) -> (Option<String>, String) {
    let Ok(text) = fs::read_to_string(dir.join("pack.json")) else {
        return read_polymod(dir);
    };
    let title = crate::util::json_string_field(&text, "name")
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());
    let description = crate::util::json_string_field(&text, "description")
        .unwrap_or_default()
        .trim()
        .to_string();
    (title, description)
}

fn read_icon(dir: &Path) -> Option<String> {
    let p = if dir.join("pack.png").is_file() { dir.join("pack.png") } else { dir.join("_polymod_icon.png") };
    let meta = fs::metadata(&p).ok()?;
    if meta.len() > 400_000 {
        return None;
    }
    let bytes = fs::read(&p).ok()?;
    Some(format!("data:image/png;base64,{}", crate::util::base64(&bytes)))
}

pub const META_FILE: &str = ".funkvault.json";

pub(crate) fn read_meta(dir: &Path) -> Option<serde_json::Value> {
    let text = fs::read_to_string(dir.join(META_FILE)).ok()?;
    serde_json::from_str(&text).ok()
}

fn collect_mods(dir: &Path, folder: &str, in_disabled: bool, out: &mut Vec<ModItem>, hidden: &mut Vec<String>) {
    let Ok(entries) = fs::read_dir(dir) else { return };
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_dir() {
            continue;
        }
        let id = entry.file_name().to_string_lossy().to_string();
        if !is_mod_dir(&path, folder) {
            if !in_disabled {
                hidden.push(id);
            }
            continue;
        }
        let (title, description) = read_pack(&path);
        out.push(ModItem {
            title: title.unwrap_or_else(|| id.clone()),
            id,
            description,
            enabled: !in_disabled,
            in_disabled,
            icon: read_icon(&path),
            meta: read_meta(&path),
        });
    }
}

fn safe_name(name: &str) -> Result<(), String> {
    crate::util::safe_name(name)
}

pub(crate) fn check_folder(folder: &str) -> Result<(), String> {
    if MOD_FOLDERS.contains(&folder) {
        Ok(())
    } else {
        Err(format!("Carpeta no válida: {folder}"))
    }
}

/// ¿Se usa modsList.txt para esta carpeta del motor?
fn uses_list(engine: &Path, folder: &str) -> bool {
    folder == "mods" && crate::modslist::engine_uses(engine)
}

/// Carpeta donde está físicamente el mod.
pub(crate) fn mod_dir(engine: &Path, folder: &str, mod_id: &str, in_disabled: bool) -> PathBuf {
    if in_disabled {
        disabled_dir(engine, folder).join(mod_id)
    } else {
        engine.join(folder).join(mod_id)
    }
}

pub fn list_mods_impl(engine: &Path, folder: &str) -> ModList {
    let mut mods = Vec::new();
    let mut hidden = Vec::new();
    collect_mods(&engine.join(folder), folder, false, &mut mods, &mut hidden);
    collect_mods(&disabled_dir(engine, folder), folder, true, &mut mods, &mut hidden);
    hidden.sort();

    let list_mode = uses_list(engine, folder);
    if list_mode {
        let lines = crate::modslist::read(engine);
        for m in mods.iter_mut() {
            if !m.in_disabled {
                m.enabled = crate::modslist::state_of(&lines, &m.id).unwrap_or(true);
            }
        }
        // Orden de prioridad de modsList.txt; los que no están, al final por nombre.
        let pos = |id: &str| lines.iter().position(|l| l.name == id).unwrap_or(usize::MAX);
        mods.sort_by(|a, b| {
            pos(&a.id)
                .cmp(&pos(&b.id))
                .then_with(|| a.title.to_lowercase().cmp(&b.title.to_lowercase()))
        });
    } else {
        mods.sort_by(|a, b| a.title.to_lowercase().cmp(&b.title.to_lowercase()));
    }
    ModList { mods, hidden, uses_list: list_mode }
}

#[tauri::command]
pub async fn list_mods(engine_path: String, folder: String) -> Result<ModList, String> {
    check_folder(&folder)?;
    tauri::async_runtime::spawn_blocking(move || list_mods_impl(Path::new(&engine_path), &folder))
        .await
        .map_err(|e| format!("Error interno: {e}"))
}

fn log_err(msg: String) -> String {
    crate::logs::error(&msg);
    msg
}

/// Activa o desactiva un mod.
/// - Psych y derivados: cambia el 1/0 en modsList.txt (y si estaba en disabled-mods/, lo regresa).
/// - Otros motores: mueve la carpeta entre `mods/` y `disabled-mods/`.
pub fn toggle_impl(engine: &Path, folder: &str, mod_id: &str, enable: bool, in_disabled: bool) -> Result<(), String> {
    check_folder(folder)?;
    safe_name(mod_id)?;
    let active = engine.join(folder);
    let disabled = disabled_dir(engine, folder);

    if uses_list(engine, folder) {
        if enable && in_disabled {
            let from = disabled.join(mod_id);
            let to = active.join(mod_id);
            if to.exists() {
                return Err(format!("Ya existe una carpeta llamada {mod_id} en mods/"));
            }
            fs::create_dir_all(&active).map_err(|e| format!("No se pudo crear mods/: {e}"))?;
            fs::rename(&from, &to).map_err(|e| log_err(format!("No se pudo mover el mod: {e}")))?;
        }
        crate::modslist::update(engine, |l| crate::modslist::set(l, mod_id, enable))?;
    } else {
        let (from, to_dir) = if enable {
            (disabled.join(mod_id), active)
        } else {
            (active.join(mod_id), disabled)
        };
        if !from.is_dir() {
            return Err(format!("No se encontró el mod {mod_id}"));
        }
        fs::create_dir_all(&to_dir).map_err(|e| format!("No se pudo crear la carpeta: {e}"))?;
        let to = to_dir.join(mod_id);
        if to.exists() {
            return Err(format!("Ya existe una carpeta llamada {mod_id} en el destino"));
        }
        fs::rename(&from, &to).map_err(|e| log_err(format!("No se pudo mover el mod: {e}")))?;
    }
    crate::logs::info(&format!("Mod {} {mod_id}", if enable { "activado:" } else { "desactivado:" }));
    Ok(())
}

#[tauri::command]
pub fn toggle_mod(
    engine_path: String,
    folder: String,
    mod_id: String,
    enable: bool,
    in_disabled: bool,
) -> Result<(), String> {
    toggle_impl(Path::new(&engine_path), &folder, &mod_id, enable, in_disabled)
}

/// Cambia el orden de prioridad completo (arrastrando en la lista).
#[tauri::command]
pub fn set_mods_order(engine_path: String, order: Vec<String>) -> Result<(), String> {
    let engine = PathBuf::from(&engine_path);
    for n in &order {
        safe_name(n)?;
    }
    if !crate::modslist::engine_uses(&engine) {
        return Err("Este motor no usa modsList.txt".into());
    }
    let mut lines = crate::modslist::read(&engine);
    crate::modslist::reorder(&mut lines, &order);
    crate::modslist::write(&engine, &lines)?;
    crate::logs::info("Orden de mods actualizado");
    Ok(())
}

/// Borra un mod para siempre.
#[tauri::command]
pub fn delete_mod(
    engine_path: String,
    folder: String,
    mod_id: String,
    in_disabled: bool,
) -> Result<(), String> {
    check_folder(&folder)?;
    safe_name(&mod_id)?;
    let engine = PathBuf::from(&engine_path);
    let target = mod_dir(&engine, &folder, &mod_id, in_disabled);
    if !target.is_dir() {
        return Err(format!("No se encontró el mod {mod_id}"));
    }
    fs::remove_dir_all(&target).map_err(|e| log_err(format!("No se pudo borrar el mod: {e}")))?;
    if uses_list(&engine, &folder) {
        crate::modslist::update(&engine, |l| crate::modslist::remove(l, &mod_id))?;
    }
    crate::logs::info(&format!("Mod borrado: {mod_id}"));
    Ok(())
}

/// Cambia el nombre de la carpeta de un mod (y su línea en modsList.txt).
pub fn rename_impl(engine: &Path, folder: &str, mod_id: &str, new_name: &str, in_disabled: bool) -> Result<String, String> {
    check_folder(folder)?;
    safe_name(mod_id)?;
    let new_name = new_name.trim().to_string();
    safe_name(&new_name)?;
    let from = mod_dir(engine, folder, mod_id, in_disabled);
    let to = mod_dir(engine, folder, &new_name, in_disabled);
    if !from.is_dir() {
        return Err(format!("No se encontró el mod {mod_id}"));
    }
    if to.exists() && new_name.to_lowercase() != mod_id.to_lowercase() {
        return Err(format!("Ya existe un mod llamado «{new_name}»"));
    }
    fs::rename(&from, &to).map_err(|e| log_err(format!("No se pudo renombrar: {e}")))?;
    if uses_list(engine, folder) {
        crate::modslist::update(engine, |l| crate::modslist::rename(l, mod_id, &new_name))?;
    }
    crate::logs::info(&format!("Mod renombrado: {mod_id} → {new_name}"));
    Ok(new_name)
}

#[tauri::command]
pub fn rename_mod(
    engine_path: String,
    folder: String,
    mod_id: String,
    new_name: String,
    in_disabled: bool,
) -> Result<String, String> {
    rename_impl(Path::new(&engine_path), &folder, &mod_id, &new_name, in_disabled)
}

/// Sube o baja la prioridad de un mod en modsList.txt.
#[tauri::command]
pub fn move_mod_priority(engine_path: String, mod_id: String, delta: i32) -> Result<(), String> {
    let engine = PathBuf::from(&engine_path);
    if !uses_list(&engine, "mods") {
        return Err("Este motor no usa modsList.txt".into());
    }
    let present: Vec<String> = list_mods_impl(&engine, "mods")
        .mods
        .into_iter()
        .filter(|m| !m.in_disabled)
        .map(|m| m.id)
        .collect();
    crate::modslist::update(&engine, |l| crate::modslist::shift(l, &mod_id, delta.signum(), &present))
}

/// Copia una carpeta completa.
pub fn copy_dir(from: &Path, to: &Path) -> std::io::Result<u64> {
    let mut count = 0;
    fs::create_dir_all(to)?;
    for entry in fs::read_dir(from)? {
        let entry = entry?;
        let p = entry.path();
        let dest = to.join(entry.file_name());
        if p.is_dir() {
            count += copy_dir(&p, &dest)?;
        } else {
            fs::copy(&p, &dest)?;
            count += 1;
        }
    }
    Ok(count)
}

/// Mueve o copia un mod a otro motor.
pub fn transfer_impl(
    from_engine: &Path,
    from_folder: &str,
    mod_id: &str,
    in_disabled: bool,
    to_engine: &Path,
    to_folder: &str,
    copy: bool,
) -> Result<String, String> {
    check_folder(from_folder)?;
    check_folder(to_folder)?;
    safe_name(mod_id)?;
    let from = mod_dir(from_engine, from_folder, mod_id, in_disabled);
    if !from.is_dir() {
        return Err(format!("No se encontró el mod {mod_id}"));
    }
    let dest_root = to_engine.join(to_folder);
    let dest = dest_root.join(mod_id);
    if dest.exists() {
        return Err(format!("Ya existe «{mod_id}» en el motor de destino"));
    }
    fs::create_dir_all(&dest_root).map_err(|e| format!("No se pudo crear {}: {e}", dest_root.display()))?;

    if copy {
        if let Err(e) = copy_dir(&from, &dest) {
            let _ = fs::remove_dir_all(&dest);
            return Err(log_err(format!("No se pudo copiar el mod: {e}")));
        }
    } else if fs::rename(&from, &dest).is_err() {
        // Si están en distintos almacenamientos, se copia y luego se borra.
        if let Err(e) = copy_dir(&from, &dest) {
            let _ = fs::remove_dir_all(&dest);
            return Err(log_err(format!("No se pudo mover el mod: {e}")));
        }
        fs::remove_dir_all(&from).map_err(|e| log_err(format!("Se copió pero no se pudo borrar el original: {e}")))?;
    }

    if !copy && uses_list(from_engine, from_folder) {
        crate::modslist::update(from_engine, |l| crate::modslist::remove(l, mod_id))?;
    }
    if uses_list(to_engine, to_folder) {
        crate::modslist::update(to_engine, |l| crate::modslist::set(l, mod_id, true))?;
    }
    crate::logs::info(&format!(
        "Mod {} {mod_id}: {} → {}",
        if copy { "copiado" } else { "movido" },
        from.display(),
        dest.display()
    ));
    Ok(dest.to_string_lossy().to_string())
}

#[tauri::command]
pub async fn transfer_mod(
    from_engine: String,
    from_folder: String,
    mod_id: String,
    in_disabled: bool,
    to_engine: String,
    to_folder: String,
    copy: bool,
) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || {
        transfer_impl(
            Path::new(&from_engine),
            &from_folder,
            &mod_id,
            in_disabled,
            Path::new(&to_engine),
            &to_folder,
            copy,
        )
    })
    .await
    .map_err(|e| format!("Error interno: {e}"))?
}

/// Guarda datos de compatibilidad en la carpeta del mod (.funkvault.json).
#[tauri::command]
pub fn set_mod_meta(
    engine_path: String,
    folder: String,
    mod_id: String,
    in_disabled: bool,
    meta: serde_json::Value,
) -> Result<(), String> {
    check_folder(&folder)?;
    safe_name(&mod_id)?;
    let dir = mod_dir(Path::new(&engine_path), &folder, &mod_id, in_disabled);
    if !dir.is_dir() {
        return Err(format!("No se encontró el mod {mod_id}"));
    }
    write_meta(&dir, &meta)
}

/// Junta la compatibilidad que ya traía el mod (puesta por su porter) con la detectada.
/// Lo que ya traía gana: así nadie la cambia al reinstalar.
pub fn merge_meta(existing: Option<serde_json::Value>, detected: &serde_json::Value) -> serde_json::Value {
    match existing {
        Some(serde_json::Value::Object(mut old)) => {
            if let serde_json::Value::Object(new) = detected {
                for (k, v) in new {
                    // De dónde se bajó y cuándo se instaló siempre es lo de esta instalación.
                    if k == "origin" || k == "installed" || k == "installedIn" {
                        old.insert(k.clone(), v.clone());
                    } else {
                        old.entry(k.clone()).or_insert_with(|| v.clone());
                    }
                }
            }
            old.insert("fromCreator".into(), serde_json::Value::Bool(true));
            serde_json::Value::Object(old)
        }
        _ => detected.clone(),
    }
}

pub fn write_meta(dir: &Path, meta: &serde_json::Value) -> Result<(), String> {
    let text = serde_json::to_string_pretty(meta).map_err(|e| e.to_string())?;
    fs::write(dir.join(META_FILE), text).map_err(|e| log_err(format!("No se pudo guardar la compatibilidad: {e}")))
}

#[derive(Serialize)]
pub struct Detection {
    pub kind: String,
    pub signals: Vec<String>,
    pub files: usize,
    pub size: u64,
}

/// Revisa los archivos de un mod ya instalado para saber de qué tipo es.
pub fn detect_dir(dir: &Path) -> Detection {
    let mut entries = Vec::new();
    let mut stack = vec![(dir.to_path_buf(), String::new())];
    while let Some((p, rel)) = stack.pop() {
        if entries.len() > 30_000 {
            break;
        }
        let Ok(rd) = fs::read_dir(&p) else { continue };
        for e in rd.flatten() {
            let name = e.file_name().to_string_lossy().to_string();
            let r = if rel.is_empty() { name.clone() } else { format!("{rel}/{name}") };
            let path = e.path();
            if path.is_dir() {
                stack.push((path, r));
            } else {
                let size = e.metadata().map(|m| m.len()).unwrap_or(0);
                entries.push(crate::analysis::Entry { name: format!("mod/{r}"), size, is_dir: false });
            }
        }
    }
    let base = dir.to_path_buf();
    let mut read = |name: &str| -> Option<String> {
        let rel = name.strip_prefix("mod/")?;
        let p = base.join(rel);
        if fs::metadata(&p).map(|m| m.len() > 3_000_000).unwrap_or(true) {
            return None;
        }
        fs::read_to_string(p).ok()
    };
    let (cands, _, _) = crate::analysis::analyze(&entries, "mod", &mut read);
    // Tomamos el candidato que cubre todo el mod (prefijo "mod/").
    let best = cands
        .iter()
        .find(|c| c.prefix == "mod/")
        .or_else(|| cands.first());
    Detection {
        kind: best.map(|c| c.kind.clone()).unwrap_or_else(|| "unknown".into()),
        signals: best.map(|c| c.signals.clone()).unwrap_or_default(),
        files: entries.len(),
        size: entries.iter().map(|e| e.size).sum(),
    }
}

#[tauri::command]
pub async fn detect_mod(engine_path: String, folder: String, mod_id: String, in_disabled: bool) -> Result<Detection, String> {
    check_folder(&folder)?;
    safe_name(&mod_id)?;
    let dir = mod_dir(Path::new(&engine_path), &folder, &mod_id, in_disabled);
    if !dir.is_dir() {
        return Err(format!("No se encontró el mod {mod_id}"));
    }
    tauri::async_runtime::spawn_blocking(move || detect_dir(&dir))
        .await
        .map_err(|e| format!("Error interno: {e}"))
}

/// Igual que detect_mod pero con la ruta directa (copias de trabajo y explorador).
#[tauri::command]
pub async fn detect_path(path: String) -> Result<Detection, String> {
    let dir = PathBuf::from(&path);
    if !dir.is_dir() || path.contains("..") {
        return Err("No se encontró la carpeta".into());
    }
    tauri::async_runtime::spawn_blocking(move || detect_dir(&dir))
        .await
        .map_err(|e| format!("Error interno: {e}"))
}

#[cfg(test)]
mod vslice_tests {
    use super::*;

    #[test]
    fn finds_vslice_in_obb() {
        let root = std::env::temp_dir().join(format!("fvroot-{}", crate::util::now_ms()));
        let mods = root.join("Android/obb/me.funkin.fnf/mods/introMod");
        fs::create_dir_all(&mods).unwrap();
        fs::write(mods.join("_polymod_meta.json"), r#"{"title": "Intro Mod", "description": "Hola", "api_version": "0.6.0"}"#).unwrap();
        fs::create_dir_all(root.join("Android/obb/com.whatsapp/mods")).unwrap();
        let found = app_storage_engines(&root);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].2, "vslice");
        let e = build_engine(&found[0].0, &found[0].1, &found[0].2, true);
        assert_eq!(e.id, "me.funkin.fnf");
        assert_eq!(e.folders[0].enabled, 1);
        let list = list_mods_impl(&found[0].0, "mods");
        assert_eq!(list.mods[0].title, "Intro Mod");
        assert!(!list.uses_list);
        // Apagar = mover a disabled-mods (V-Slice solo carga mods/)
        toggle_impl(&found[0].0, "mods", "introMod", false, false).unwrap();
        assert!(root.join("Android/obb/me.funkin.fnf/disabled-mods/introMod").is_dir());
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn manual_android_data_path_uses_files_mods() {
        let root = std::env::temp_dir().join(format!("fvroot2-{}", crate::util::now_ms()));
        let m = root.join("Android/data/me.funkin.fnf/files/mods/introMod");
        fs::create_dir_all(&m).unwrap();
        fs::write(m.join("_polymod_meta.json"), r#"{"title": "Intro"}"#).unwrap();
        fs::write(m.join("_polymod_icon.png"), [137u8, 80, 78, 71]).unwrap();
        let extra = root.join("Android/data/me.funkin.fnf").to_string_lossy().to_string();
        let found = scan_engines_impl(root.to_string_lossy().to_string(), vec![extra]).unwrap();
        assert_eq!(found.len(), 1, "no se duplica");
        assert!(found[0].path.ends_with("me.funkin.fnf/files"));
        assert_eq!(found[0].kind, "vslice");
        assert_eq!(found[0].pkg, "me.funkin.fnf");
        assert_eq!(found[0].folders[0].enabled, 1);
        let list = list_mods_impl(Path::new(&found[0].path), "mods");
        assert_eq!(list.mods[0].title, "Intro");
        assert!(list.mods[0].icon.is_some());
        let _ = fs::remove_dir_all(&root);
    }
}
