//! Registro de errores y eventos, guardado en un archivo dentro de la app.

use serde::Serialize;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};

static LOG_PATH: OnceLock<PathBuf> = OnceLock::new();
static LOCK: Mutex<()> = Mutex::new(());

const MAX_BYTES: u64 = 512 * 1024;

#[derive(Serialize)]
pub struct LogEntry {
    pub ts: u64,
    pub level: String,
    pub msg: String,
}

/// Prepara el archivo de registro (llamar una vez al iniciar).
pub fn init(dir: PathBuf) {
    let _ = fs::create_dir_all(&dir);
    let path = dir.join("funkvault.log");
    // Si creció mucho, se guarda como .old y se empieza otro.
    if fs::metadata(&path).map(|m| m.len() > MAX_BYTES).unwrap_or(false) {
        let _ = fs::rename(&path, dir.join("funkvault.old.log"));
    }
    let _ = LOG_PATH.set(path);
    write("info", "FunkVault iniciado");
}

pub fn write(level: &str, msg: &str) {
    let clean = msg.replace(['\n', '\r'], " ⏎ ");
    eprintln!("[{level}] {clean}");
    let Some(path) = LOG_PATH.get() else { return };
    let _guard = LOCK.lock();
    if let Ok(mut f) = OpenOptions::new().create(true).append(true).open(path) {
        let _ = writeln!(f, "{}|{}|{}", crate::util::now_ms(), level, clean);
    }
}

pub fn info(msg: &str) {
    write("info", msg);
}

pub fn error(msg: &str) {
    write("error", msg);
}

#[tauri::command]
pub fn log_line(level: String, message: String) {
    let level = match level.as_str() {
        "error" | "warn" | "info" => level,
        _ => "info".to_string(),
    };
    write(&level, &message);
}

#[tauri::command]
pub fn get_logs() -> Vec<LogEntry> {
    let Some(path) = LOG_PATH.get() else { return Vec::new() };
    let text = fs::read_to_string(path).unwrap_or_default();
    let lines: Vec<&str> = text.lines().collect();
    let start = lines.len().saturating_sub(400);
    lines[start..]
        .iter()
        .filter_map(|line| {
            let mut parts = line.splitn(3, '|');
            let ts = parts.next()?.parse().ok()?;
            let level = parts.next()?.to_string();
            let msg = parts.next().unwrap_or("").to_string();
            Some(LogEntry { ts, level, msg })
        })
        .rev()
        .collect()
}

#[tauri::command]
pub fn clear_logs() {
    if let Some(path) = LOG_PATH.get() {
        let _guard = LOCK.lock();
        let _ = fs::write(path, "");
    }
}
