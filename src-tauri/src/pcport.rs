//! Convierte un mod de PC (juego completo con .exe, assets/ y mods/) en un mod folder
//! de Psych Engine: junta images/, songs/, data/… de assets/ (y de mods/ si trae),
//! crea pack.json y, si encuentra ícono, pack.png. No optimiza: solo lo deja funcionando.

use crate::analysis::{self, Entry, MOD_DIRS};
use crate::archive::{self, Progress};
use crate::{logs, util};
use serde::Serialize;
use std::collections::{HashMap, HashSet};
use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};
use tauri::{AppHandle, Emitter, Runtime};

/// Carpetas que también van en un mod folder además de las de analysis::MOD_DIRS.
const EXTRA_DIRS: &[&str] = &["notetypes", "events", "dialogue", "menus", "locales", "translations"];

fn is_mod_dir(name: &str) -> bool {
    let l = name.to_lowercase();
    MOD_DIRS.contains(&l.as_str()) || EXTRA_DIRS.contains(&l.as_str())
}

fn is_engine_file(name: &str) -> bool {
    let l = name.to_lowercase();
    [".exe", ".dll", ".ndll", ".so", ".dylib", ".pdb", ".hdll"].iter().any(|e| l.ends_with(e))
}

/// Ruta dentro del juego de PC (sin la raíz) → (ruta en el mod folder, prioridad).
/// Menor prioridad gana si dos archivos caen en el mismo lugar:
/// 0 = mods/ global, 1 = assets/<carpeta>, 2 = assets/shared, 3 = assets/preload, 4 = otras librerías.
pub fn map_pc_path(rel: &str) -> Option<(String, u8)> {
    let parts: Vec<&str> = rel.split('/').filter(|p| !p.is_empty()).collect();
    if parts.iter().any(|p| *p == ".." || *p == ".") || parts.len() < 3 {
        return None;
    }
    if is_engine_file(parts[parts.len() - 1]) {
        return None;
    }
    let top = parts[0].to_lowercase();
    if top == "mods" {
        // Solo lo global de mods/ (mods/images/…); las subcarpetas son otros mods.
        return if is_mod_dir(parts[1]) { Some((parts[1..].join("/"), 0)) } else { None };
    }
    if top != "assets" {
        return None;
    }
    if is_mod_dir(parts[1]) {
        return Some((parts[1..].join("/"), 1));
    }
    if parts.len() >= 4 && is_mod_dir(parts[2]) {
        let pri = match parts[1].to_lowercase().as_str() {
            "shared" => 2,
            "preload" => 3,
            _ => 4,
        };
        return Some((parts[2..].join("/"), pri));
    }
    None
}

/// Raíz del juego dentro del comprimido o carpeta ("" o "Carpeta/").
pub fn find_root(names: &[String]) -> Option<String> {
    let parent = |n: &str| match n.rfind('/') {
        Some(i) => n[..=i].to_string(),
        None => String::new(),
    };
    let has_assets = |root: &str| names.iter().any(|n| n.starts_with(&format!("{root}assets/")));
    // 1. Junto al .exe
    let mut roots: Vec<String> = names
        .iter()
        .filter(|n| n.to_lowercase().ends_with(".exe") || n.to_lowercase().ends_with("lime.ndll"))
        .map(|n| parent(n))
        .filter(|r| has_assets(r))
        .collect();
    // 2. Junto a manifest/default.json (builds de Lime)
    roots.extend(
        names
            .iter()
            .filter(|n| n.to_lowercase().ends_with("manifest/default.json"))
            .map(|n| parent(&n[..n.len() - "manifest/default.json".len()]))
            .filter(|r| has_assets(r)),
    );
    roots.sort_by_key(|r| r.len());
    roots.into_iter().next()
}

/// Archivos que pueden servir de ícono, del mejor al peor.
pub fn icon_candidates(names: &[String], root: &str) -> Vec<String> {
    let mut out: Vec<(u8, String)> = names
        .iter()
        .filter(|n| n.starts_with(root))
        // images/icons/ son los íconos de vida de los personajes, no el de la app.
        .filter(|n| !n.to_lowercase().contains("/icons/"))
        .filter_map(|n| {
            let base = n.rsplit('/').next().unwrap_or("").to_lowercase();
            let ext_ok = base.ends_with(".png") || base.ends_with(".ico");
            if !ext_ok {
                return None;
            }
            let rank = if base == "pack.png" {
                0
            } else if base.starts_with("icon") {
                if base.ends_with(".png") { 1 } else { 2 }
            } else if base.starts_with("logo") && n.matches('/').count() <= root.matches('/').count() + 3 {
                3
            } else {
                return None;
            };
            Some((rank, n.clone()))
        })
        .collect();
    out.sort_by(|a, b| a.0.cmp(&b.0).then(b.1.len().cmp(&a.1.len()).reverse()));
    out.into_iter().map(|(_, n)| n).take(6).collect()
}

/// Entradas de un comprimido o carpeta (nombres normalizados, solo archivos).
pub fn list_source(src: &Path) -> Result<Vec<Entry>, String> {
    if src.is_dir() {
        let mut out = Vec::new();
        let mut stack = vec![(src.to_path_buf(), String::new())];
        while let Some((p, rel)) = stack.pop() {
            let Ok(rd) = fs::read_dir(&p) else { continue };
            for e in rd.flatten() {
                let name = e.file_name().to_string_lossy().to_string();
                let r = if rel.is_empty() { name } else { format!("{rel}/{name}") };
                let Ok(ft) = e.file_type() else { continue };
                if ft.is_dir() {
                    stack.push((e.path(), r));
                } else if ft.is_file() {
                    let size = e.metadata().map(|m| m.len()).unwrap_or(0);
                    out.push(Entry { name: r, size, is_dir: false });
                }
            }
        }
        return Ok(out);
    }
    let entries = match archive::detect_format(src).as_str() {
        "zip" => {
            let mut z = archive::open_zip(src)?;
            (0..z.len())
                .filter_map(|i| z.by_index_raw(i).ok().map(|f| Entry { name: f.name().to_string(), size: f.size(), is_dir: f.is_dir() }))
                .collect()
        }
        "7z" => archive::list_7z(src)?,
        "rar" => archive::list_rar(src)?,
        _ => return Err("Formato no reconocido".into()),
    };
    Ok(entries
        .into_iter()
        .filter(|e| !e.is_dir)
        .map(|e| Entry { name: analysis::normalize(&e.name), size: e.size, is_dir: false })
        .collect())
}

#[derive(Serialize)]
pub struct PcScan {
    pub is_pc: bool,
    pub root: String,
    pub title: String,
    pub files: usize,
    pub size: u64,
    pub icons: Vec<String>,
    /// Mods que el juego ya trae en mods/<nombre>/ (se pueden instalar aparte).
    pub mods_inside: Vec<String>,
    pub has_songs: bool,
}

pub fn scan_entries(entries: &[Entry], fallback_title: &str) -> PcScan {
    let names: Vec<String> = entries.iter().map(|e| e.name.clone()).collect();
    let Some(root) = find_root(&names) else {
        return PcScan {
            is_pc: false,
            root: String::new(),
            title: fallback_title.into(),
            files: 0,
            size: 0,
            icons: vec![],
            mods_inside: vec![],
            has_songs: false,
        };
    };
    let mut files = 0;
    let mut size = 0;
    let mut has_songs = false;
    let mut mods_inside = HashSet::new();
    for e in entries {
        let Some(rel) = e.name.strip_prefix(&root) else { continue };
        if let Some((target, _)) = map_pc_path(rel) {
            files += 1;
            size += e.size;
            if target.to_lowercase().starts_with("songs/") {
                has_songs = true;
            }
        }
        // Un mod de verdad dentro de mods/<nombre>/: trae pack.json/_polymod_meta.json
        // o carpetas de mod con archivos (no cuentan carpetas vacías ni de ejemplo).
        let parts: Vec<&str> = rel.split('/').collect();
        if parts.len() >= 3 && parts[0].eq_ignore_ascii_case("mods") && !is_mod_dir(parts[1]) {
            let inner = parts[2].to_lowercase();
            let marker = parts.len() == 3 && (inner == "pack.json" || inner == "_polymod_meta.json");
            let folder = parts.len() > 3 && is_mod_dir(parts[2]);
            if marker || folder {
                mods_inside.insert(parts[1].to_string());
            }
        }
    }
    let title = root.trim_end_matches('/').rsplit('/').next().filter(|s| !s.is_empty()).unwrap_or(fallback_title).to_string();
    let mut mods_inside: Vec<String> = mods_inside.into_iter().collect();
    mods_inside.sort();
    PcScan { is_pc: true, icons: icon_candidates(&names, &root), root, title, files, size, mods_inside, has_songs }
}

#[tauri::command]
pub async fn pc_scan(path: String) -> Result<PcScan, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let src = PathBuf::from(&path);
        let entries = list_source(&src)?;
        let stem = archive::stem_of(&src.file_name().unwrap_or_default().to_string_lossy());
        Ok(scan_entries(&entries, &stem))
    })
    .await
    .map_err(|e| format!("Error interno: {e}"))?
}

/// Lee un archivo pequeño (ícono) del comprimido o carpeta y lo devuelve en base64.
#[tauri::command]
pub async fn read_entry_b64(path: String, entry: String) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let src = PathBuf::from(&path);
        if entry.contains("..") {
            return Err("Ruta no permitida".to_string());
        }
        let bytes = if src.is_dir() {
            let p = src.join(&entry);
            if fs::metadata(&p).map(|m| m.len()).unwrap_or(u64::MAX) > 6_000_000 {
                return Err("Imagen demasiado grande".into());
            }
            fs::read(p).map_err(|e| e.to_string())?
        } else {
            read_archive_entry(&src, &entry)?
        };
        Ok(util::base64(&bytes))
    })
    .await
    .map_err(|e| format!("Error interno: {e}"))?
}

fn read_archive_entry(src: &Path, entry: &str) -> Result<Vec<u8>, String> {
    use std::io::Read;
    match archive::detect_format(src).as_str() {
        "zip" => {
            let mut z = archive::open_zip(src)?;
            let idx = (0..z.len())
                .find(|&i| z.by_index_raw(i).map(|f| analysis::normalize(f.name()) == entry).unwrap_or(false))
                .ok_or("No encontré el archivo")?;
            let mut f = z.by_index(idx).map_err(|e| e.to_string())?;
            if f.size() > 6_000_000 {
                return Err("Imagen demasiado grande".into());
            }
            let mut buf = Vec::new();
            f.read_to_end(&mut buf).map_err(|e| e.to_string())?;
            Ok(buf)
        }
        _ => {
            // 7z / rar: se extrae solo ese archivo a una carpeta temporal.
            let tmp = std::env::temp_dir().join(format!("fv-icon-{}", util::now_ms()));
            let mut map = HashMap::new();
            map.insert(entry.to_string(), "icon".to_string());
            let res = extract_mapped(src, &map, &tmp, &mut |_| {}).and_then(|_| fs::read(tmp.join("icon")).map_err(|e| e.to_string()));
            let _ = fs::remove_dir_all(&tmp);
            res
        }
    }
}

/// Extrae (o copia) solo los archivos de `map` (entrada → ruta destino relativa a `dest`).
fn extract_mapped(
    src: &Path,
    map: &HashMap<String, String>,
    dest: &Path,
    tick: &mut dyn FnMut(u64),
) -> Result<u64, String> {
    let mut done = 0u64;
    let out_path = |rel: &str| -> Result<PathBuf, String> {
        let parts: Vec<String> = rel.split('/').map(|s| s.to_string()).collect();
        archive::target_path(dest, &parts)
    };

    if src.is_dir() {
        for (entry, rel) in map {
            let out = out_path(rel)?;
            fs::copy(src.join(entry), &out).map_err(|e| format!("No se pudo copiar {entry}: {e}"))?;
            done += 1;
            tick(done);
        }
        return Ok(done);
    }

    match archive::detect_format(src).as_str() {
        "zip" => {
            let mut z = archive::open_zip(src)?;
            for i in 0..z.len() {
                let name = match z.by_index_raw(i) {
                    Ok(f) if !f.is_dir() => analysis::normalize(f.name()),
                    _ => continue,
                };
                let Some(rel) = map.get(&name) else { continue };
                let out = out_path(rel)?;
                let mut f = z.by_index(i).map_err(|e| format!("No se pudo leer {name}: {e}"))?;
                let mut w = File::create(&out).map_err(|e| format!("No se pudo escribir {}: {e}", out.display()))?;
                std::io::copy(&mut f, &mut w).map_err(|e| format!("Error al extraer {name}: {e}"))?;
                w.flush().ok();
                done += 1;
                tick(done);
            }
        }
        "7z" => {
            let mut reader = sevenz_rust::SevenZReader::open(src, sevenz_rust::Password::empty())
                .map_err(|e| format!("No se pudo abrir el .7z: {e:?}"))?;
            let mut failure: Option<String> = None;
            reader
                .for_each_entries(|entry, data| {
                    if entry.is_directory() || !entry.has_stream() {
                        return Ok(true);
                    }
                    let name = analysis::normalize(entry.name());
                    let Some(rel) = map.get(&name) else {
                        let _ = std::io::copy(data, &mut std::io::sink());
                        return Ok(true);
                    };
                    let res = out_path(rel).and_then(|out| {
                        File::create(&out)
                            .and_then(|mut w| std::io::copy(data, &mut w).map(|_| ()))
                            .map_err(|e| format!("Error al extraer {name}: {e}"))
                    });
                    if let Err(e) = res {
                        failure = Some(e);
                        return Ok(false);
                    }
                    done += 1;
                    tick(done);
                    Ok(true)
                })
                .map_err(|e| format!("Error al extraer el .7z: {e:?}"))?;
            if let Some(e) = failure {
                return Err(e);
            }
        }
        "rar" => {
            done = extract_rar_mapped(src, map, dest, tick)?;
        }
        _ => return Err("Formato no reconocido".into()),
    }
    Ok(done)
}

#[cfg(feature = "rar")]
fn extract_rar_mapped(src: &Path, map: &HashMap<String, String>, dest: &Path, tick: &mut dyn FnMut(u64)) -> Result<u64, String> {
    let mut open = unrar::Archive::new(src)
        .open_for_processing()
        .map_err(|e| format!("No se pudo abrir el .rar: {e:?}"))?;
    let mut done = 0u64;
    while let Some(header) = open.read_header().map_err(|e| format!("Error leyendo el .rar: {e:?}"))? {
        let (is_file, name) = {
            let entry = header.entry();
            (entry.is_file(), analysis::normalize(&entry.filename.to_string_lossy()))
        };
        let target = if is_file { map.get(&name) } else { None };
        open = match target {
            Some(rel) => {
                let parts: Vec<String> = rel.split('/').map(|s| s.to_string()).collect();
                let out = archive::target_path(dest, &parts)?;
                let next = header.extract_to(&out).map_err(|e| format!("Error al extraer {name}: {e:?}"))?;
                done += 1;
                tick(done);
                next
            }
            None => header.skip().map_err(|e| format!("Error leyendo el .rar: {e:?}"))?,
        };
    }
    Ok(done)
}

#[cfg(not(feature = "rar"))]
fn extract_rar_mapped(_: &Path, _: &HashMap<String, String>, _: &Path, _: &mut dyn FnMut(u64)) -> Result<u64, String> {
    Err("Esta versión de FunkVault no trae soporte para .rar.".into())
}

/// Decide qué archivo va a dónde (el de menor prioridad gana si se repite el destino).
pub fn build_map(entries: &[Entry], root: &str) -> HashMap<String, String> {
    let mut items: Vec<(u8, &str, String)> = entries
        .iter()
        .filter_map(|e| {
            let rel = e.name.strip_prefix(root)?;
            let (target, pri) = map_pc_path(rel)?;
            Some((pri, e.name.as_str(), target))
        })
        .collect();
    items.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.cmp(b.1)));
    let mut used = HashSet::new();
    let mut map = HashMap::new();
    for (_, entry, target) in items {
        if used.insert(target.to_lowercase()) {
            map.insert(entry.to_string(), target);
        }
    }
    map
}

#[derive(Serialize)]
pub struct PcResult {
    pub dest: String,
    pub files: u64,
    pub added: Vec<String>,
    pub missing: Vec<String>,
}

#[tauri::command]
pub async fn pc_convert<R: Runtime>(
    app: AppHandle<R>,
    id: String,
    path: String,
    root: String,
    engine_path: String,
    folder: String,
    name: String,
    replace: bool,
    meta: Option<serde_json::Value>,
) -> Result<PcResult, String> {
    util::safe_name(&name)?;
    if folder != "mods" && folder != "addons" {
        return Err(format!("Carpeta no válida: {folder}"));
    }
    logs::info(&format!("Convirtiendo mod de PC {path} → {engine_path}/{folder}/{name}"));
    let res = tauri::async_runtime::spawn_blocking(move || -> Result<PcResult, String> {
        let src = PathBuf::from(&path);
        let entries = list_source(&src)?;
        let map = build_map(&entries, &root);
        if map.is_empty() {
            return Err("No encontré archivos de mod en assets/ (images, songs, data…).".into());
        }
        let dest_root = PathBuf::from(&engine_path).join(&folder);
        let dest = dest_root.join(name.trim());
        if dest.exists() {
            if replace {
                fs::remove_dir_all(&dest).map_err(|e| format!("No se pudo reemplazar el mod anterior: {e}"))?;
            } else {
                return Err(format!("Ya existe un mod llamado «{}» en {folder}/", name.trim()));
            }
        }
        fs::create_dir_all(&dest).map_err(|e| format!("No se pudo crear {}: {e}", dest.display()))?;
        let total = map.len() as u64;
        let mut last = 0u64;
        let mut tick = |done: u64| {
            let now = util::now_ms();
            if now - last > 150 || done == total {
                last = now;
                let _ = app.emit("fv-progress", Progress { id: id.clone(), stage: "convert".into(), done, total });
            }
        };
        let files = match extract_mapped(&src, &map, &dest, &mut tick) {
            Ok(n) => n,
            Err(e) => {
                let _ = fs::remove_dir_all(&dest);
                return Err(e);
            }
        };
        let pack = dest.join("pack.json");
        if !pack.exists() {
            let json = serde_json::json!({
                "name": name.trim(),
                "description": "Porteado de PC a mod folder con FunkVault",
                "restart": false,
                "runsGlobally": false,
                "color": [170, 0, 255]
            });
            let _ = fs::write(&pack, serde_json::to_string_pretty(&json).unwrap_or_default());
        }
        if let Some(m) = &meta {
            let _ = crate::engines::write_meta(&dest, m);
        }
        // Lo que le falta (semana, escenarios) se crea; lo que no se puede inventar se avisa.
        let done = complete_mod(&dest, name.trim());
        if folder == "mods" {
            let engine = PathBuf::from(&engine_path);
            let mod_name = name.trim().to_string();
            let _ = crate::modslist::update(&engine, |l| crate::modslist::set(l, &mod_name, true));
        }
        Ok(PcResult { dest: dest.to_string_lossy().to_string(), files, added: done.added, missing: done.missing })
    })
    .await
    .map_err(|e| format!("Error interno: {e}"))?;
    match &res {
        Ok(r) => logs::info(&format!("Mod de PC convertido: {} ({} archivos)", r.dest, r.files)),
        Err(e) => logs::error(&format!("Conversión de PC falló: {e}")),
    }
    res
}

/// Guarda pack.png (ya ajustado a 150×150 por la interfaz) dentro de un mod.
#[tauri::command]
pub fn write_pack_png(mod_path: String, b64: String) -> Result<(), String> {
    let dir = PathBuf::from(&mod_path);
    if !dir.is_dir() || mod_path.contains("..") {
        return Err("No se encontró la carpeta del mod".into());
    }
    let bytes = util::base64_decode(&b64).ok_or("Imagen no válida")?;
    if bytes.len() < 8 || &bytes[..8] != b"\x89PNG\r\n\x1a\n" || bytes.len() > 4_000_000 {
        return Err("Imagen no válida".into());
    }
    fs::write(dir.join("pack.png"), bytes).map_err(|e| format!("No se pudo guardar pack.png: {e}"))
}

// ---------- Completar lo que le falta a un mod convertido ----------

/// Escenarios y personajes que ya vienen con el juego base (no hace falta crearlos).
const BASE_STAGES: &[&str] = &["stage", "spooky", "philly", "limo", "mall", "mallevil", "school", "schoolevil", "tank"];
const BASE_CHARS: &[&str] = &[
    "bf", "bf-car", "bf-christmas", "bf-pixel", "bf-pixel-dead", "bf-dead", "bf-holding-gf", "gf", "gf-car", "gf-christmas", "gf-pixel", "gf-tankmen",
    "dad", "spooky", "monster", "monster-christmas", "pico", "pico-player", "mom", "mom-car", "parents-christmas", "senpai", "senpai-angry", "spirit",
    "tankman", "tankman-player", "pico-speaker", "face",
];

#[derive(Serialize, Default)]
pub struct Completed {
    /// Lo que se agregó ("weeks/Mod.json", "stages/x.json"…).
    pub added: Vec<String>,
    /// Lo que falta y no se puede inventar (personajes sin imágenes, etc.).
    pub missing: Vec<String>,
}

fn song_title(id: &str) -> String {
    id.split(['-', '_', ' '])
        .filter(|w| !w.is_empty())
        .map(|w| {
            let mut c = w.chars();
            c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// Lee el primer chart de una canción: (player1, player2, gf, stage).
fn chart_info(dir: &Path) -> Option<(String, String, String, String)> {
    let rd = fs::read_dir(dir).ok()?;
    let mut files: Vec<PathBuf> = rd.flatten().map(|e| e.path()).filter(|p| p.extension().map(|x| x.eq_ignore_ascii_case("json")).unwrap_or(false)).collect();
    files.sort();
    for p in files {
        let name = p.file_name()?.to_string_lossy().to_lowercase();
        if name.starts_with("events") || name.contains("dialogue") || name.contains("meta") {
            continue;
        }
        let text = fs::read_to_string(&p).ok()?;
        let v: serde_json::Value = serde_json::from_str(text.trim_start_matches('\u{FEFF}')).ok()?;
        let song = v.get("song").filter(|s| s.is_object()).unwrap_or(&v);
        let s = |k: &str| song.get(k).and_then(|x| x.as_str()).unwrap_or("").to_string();
        let gf = if !s("gfVersion").is_empty() { s("gfVersion") } else { s("player3") };
        return Some((s("player1"), s("player2"), gf, s("stage")));
    }
    None
}

fn health_icon(dest: &Path, ch: &str) -> String {
    let p = dest.join("characters").join(format!("{ch}.json"));
    fs::read_to_string(p)
        .ok()
        .and_then(|t| crate::util::json_string_field(&t, "healthicon"))
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| if ch.is_empty() { "face".into() } else { ch.to_string() })
}

/// Revisa un mod de Psych y crea lo que le falta: semana con sus canciones y escenarios.
pub fn complete_mod(dest: &Path, mod_name: &str) -> Completed {
    let mut out = Completed::default();
    // Canciones: carpetas de data/ con charts, o de songs/ con Inst.
    let mut songs: Vec<String> = Vec::new();
    for base in ["data", "songs"] {
        let Ok(rd) = fs::read_dir(dest.join(base)) else { continue };
        for e in rd.flatten() {
            if !e.path().is_dir() {
                continue;
            }
            let id = e.file_name().to_string_lossy().to_string();
            let low = id.to_lowercase();
            if ["characters", "stages", "weeks", "shaders", "scripts", "dialogue"].contains(&low.as_str()) {
                continue;
            }
            let has = fs::read_dir(e.path())
                .map(|r| {
                    r.flatten().any(|f| {
                        let n = f.file_name().to_string_lossy().to_lowercase();
                        if base == "data" { n.ends_with(".json") } else { n.starts_with("inst") }
                    })
                })
                .unwrap_or(false);
            if has && !songs.iter().any(|s| s.eq_ignore_ascii_case(&id)) {
                songs.push(id);
            }
        }
    }
    songs.sort();

    // Semana: si no hay ninguna, una con todas las canciones.
    let weeks_dir = dest.join("weeks");
    let has_week = fs::read_dir(&weeks_dir)
        .map(|r| r.flatten().any(|e| e.file_name().to_string_lossy().to_lowercase().ends_with(".json")))
        .unwrap_or(false);
    let mut chars_needed: Vec<String> = Vec::new();
    let mut stages_needed: Vec<String> = Vec::new();
    let mut week_songs = Vec::new();
    for id in &songs {
        let info = chart_info(&dest.join("data").join(id));
        let (p1, p2, gf, stage) = info.unwrap_or_default();
        for c in [&p1, &p2, &gf] {
            if !c.is_empty() && !chars_needed.contains(c) {
                chars_needed.push(c.clone());
            }
        }
        if !stage.is_empty() && !stages_needed.contains(&stage) {
            stages_needed.push(stage.clone());
        }
        week_songs.push(serde_json::json!([song_title(id), health_icon(dest, &p2), [146, 113, 253]]));
    }
    if !has_week && !week_songs.is_empty() {
        let first = songs.first().and_then(|s| chart_info(&dest.join("data").join(s))).unwrap_or_default();
        let week = serde_json::json!({
            "songs": week_songs,
            "hiddenUntilUnlocked": false,
            "hideFreeplay": false,
            "weekBackground": if first.3.is_empty() { "stage".to_string() } else { first.3.clone() },
            "difficulties": "",
            "weekCharacters": [if first.1.is_empty() { "dad".to_string() } else { first.1.clone() }, "bf", "gf"],
            "storyName": mod_name,
            "weekName": mod_name,
            "freeplayColor": [146, 113, 253],
            "hideStoryMode": false,
            "weekBefore": "tutorial",
            "startUnlocked": true
        });
        let file = format!("{}.json", mod_name.trim().replace(['/', '\\'], "_"));
        if fs::create_dir_all(&weeks_dir).is_ok() && fs::write(weeks_dir.join(&file), serde_json::to_string_pretty(&week).unwrap_or_default()).is_ok() {
            out.added.push(format!("weeks/{file} (semana con {} canción(es))", songs.len()));
        }
    }

    // Escenarios que piden los charts y no existen.
    for st in &stages_needed {
        let low = st.to_lowercase();
        if BASE_STAGES.contains(&low.as_str()) || dest.join("stages").join(format!("{st}.json")).exists() {
            continue;
        }
        let stage = serde_json::json!({
            "directory": "",
            "defaultZoom": 0.9,
            "isPixelStage": false,
            "boyfriend": [770, 100],
            "girlfriend": [400, 130],
            "opponent": [100, 100],
            "hide_girlfriend": false,
            "camera_boyfriend": [0, 0],
            "camera_opponent": [0, 0],
            "camera_girlfriend": [0, 0],
            "camera_speed": 1
        });
        if fs::create_dir_all(dest.join("stages")).is_ok()
            && fs::write(dest.join("stages").join(format!("{st}.json")), serde_json::to_string_pretty(&stage).unwrap_or_default()).is_ok()
        {
            out.added.push(format!("stages/{st}.json (posiciones normales; acomódalas si se ven raras)"));
        }
    }

    // Personajes: no se pueden inventar (necesitan sus imágenes), solo se avisa.
    for c in &chars_needed {
        let low = c.to_lowercase();
        if BASE_CHARS.contains(&low.as_str()) || dest.join("characters").join(format!("{c}.json")).exists() {
            continue;
        }
        out.missing.push(format!("Personaje «{c}»: no trae characters/{c}.json (en PC a veces va dentro del código)"));
    }
    out
}

#[cfg(test)]
mod complete_tests {
    use super::*;

    #[test]
    fn makes_week_and_stage() {
        let d = std::env::temp_dir().join(format!("fv-complete-{}", util::now_ms()));
        fs::create_dir_all(d.join("data/my-song")).unwrap();
        fs::create_dir_all(d.join("songs/my-song")).unwrap();
        fs::write(d.join("songs/my-song/Inst.ogg"), b"x").unwrap();
        fs::write(d.join("data/my-song/my-song-hard.json"), r#"{"song":{"player1":"bf","player2":"villain","gfVersion":"gf","stage":"darkroom"}}"#).unwrap();
        let r = complete_mod(&d, "Mi Mod");
        assert!(d.join("weeks/Mi Mod.json").exists());
        assert!(d.join("stages/darkroom.json").exists());
        assert_eq!(r.missing.len(), 1);
        let week = fs::read_to_string(d.join("weeks/Mi Mod.json")).unwrap();
        assert!(week.contains("My Song"));
        let _ = fs::remove_dir_all(&d);
    }
}

/// Completar un mod ya instalado (semana y escenarios que falten).
#[tauri::command]
pub async fn mod_complete(mod_path: String, name: String) -> Result<Completed, String> {
    let dir = PathBuf::from(&mod_path);
    if !dir.is_dir() || mod_path.contains("..") || !mod_path.contains("/mods/") {
        return Err("No se encontró la carpeta del mod".into());
    }
    tauri::async_runtime::spawn_blocking(move || Ok(complete_mod(&dir, &name)))
        .await
        .map_err(|e| format!("Error interno: {e}"))?
}
