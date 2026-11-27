//! Descargas (GameBanana, MediaFire, Google Drive, enlaces directos)
//! y peticiones de texto para las APIs.

use crate::{archive::Progress, logs, util};
use serde::Serialize;
use std::collections::HashSet;
use std::fs::{self, File};
use std::io::Write;
use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};
use tauri::{AppHandle, Emitter, Manager, Runtime};

const UA: &str = "Mozilla/5.0 (Linux; Android 14) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/124.0 Mobile Safari/537.36 FunkVault/0.4";

fn client() -> Result<reqwest::Client, String> {
    static CLIENT: OnceLock<reqwest::Client> = OnceLock::new();
    if let Some(c) = CLIENT.get() {
        return Ok(c.clone());
    }
    let c = reqwest::Client::builder()
        .user_agent(UA)
        .connect_timeout(std::time::Duration::from_secs(20))
        .build()
        .map_err(|e| format!("No se pudo preparar la conexión: {e}"))?;
    let _ = CLIENT.set(c.clone());
    Ok(c)
}

fn cancelled() -> &'static Mutex<HashSet<String>> {
    static C: OnceLock<Mutex<HashSet<String>>> = OnceLock::new();
    C.get_or_init(|| Mutex::new(HashSet::new()))
}

#[derive(Serialize)]
pub struct TextResponse {
    pub status: u16,
    pub url: String,
    pub content_type: String,
    pub body: String,
}

/// GET que devuelve texto (JSON de GameBanana, páginas de MediaFire, etc.).
#[tauri::command]
pub async fn http_text(url: String) -> Result<TextResponse, String> {
    let resp = client()?
        .get(&url)
        .header("Accept", "application/json, text/html;q=0.9, */*;q=0.8")
        .send()
        .await
        .map_err(|e| {
            let msg = format!("Sin conexión con {}: {e}", host_of(&url));
            logs::error(&msg);
            msg
        })?;
    let status = resp.status().as_u16();
    let final_url = resp.url().to_string();
    let content_type = header(&resp, "content-type");
    let bytes = resp.bytes().await.map_err(|e| format!("Error leyendo respuesta: {e}"))?;
    let body = String::from_utf8_lossy(&bytes[..bytes.len().min(6_000_000)]).to_string();
    if status >= 400 {
        logs::error(&format!("HTTP {status} en {url}"));
    }
    Ok(TextResponse { status, url: final_url, content_type, body })
}

fn header(resp: &reqwest::Response, name: &str) -> String {
    resp.headers()
        .get(name)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .to_string()
}

fn host_of(url: &str) -> String {
    url.split("://").nth(1).and_then(|r| r.split('/').next()).unwrap_or(url).to_string()
}

/// Saca el nombre de archivo de Content-Disposition.
fn disposition_name(value: &str) -> Option<String> {
    for part in value.split(';') {
        let p = part.trim();
        if let Some(v) = p.strip_prefix("filename*=") {
            let v = v.trim_matches('"');
            let v = v.rsplit("''").next().unwrap_or(v);
            return Some(percent_decode(v));
        }
    }
    for part in value.split(';') {
        let p = part.trim();
        if let Some(v) = p.strip_prefix("filename=") {
            return Some(v.trim_matches('"').to_string());
        }
    }
    None
}

fn percent_decode(s: &str) -> String {
    fn hex(b: u8) -> Option<u8> {
        match b {
            b'0'..=b'9' => Some(b - b'0'),
            b'a'..=b'f' => Some(b - b'a' + 10),
            b'A'..=b'F' => Some(b - b'A' + 10),
            _ => None,
        }
    }
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let (Some(a), Some(b)) = (hex(bytes[i + 1]), hex(bytes[i + 2])) {
                out.push(a * 16 + b);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).to_string()
}

#[derive(Serialize)]
pub struct DownloadResult {
    pub path: String,
    pub file_name: String,
    pub size: u64,
    pub content_type: String,
    /// Si el servidor devolvió una página web en vez del archivo (Drive pide confirmación).
    pub html: Option<String>,
}

fn downloads_dir<R: Runtime>(app: &AppHandle<R>) -> Result<PathBuf, String> {
    let dir = app
        .path()
        .app_cache_dir()
        .map_err(|e| format!("No encontré la caché de la app: {e}"))?
        .join("downloads");
    fs::create_dir_all(&dir).map_err(|e| format!("No se pudo crear la carpeta de descargas: {e}"))?;
    Ok(dir)
}

#[tauri::command]
pub async fn download_file<R: Runtime>(
    app: AppHandle<R>,
    id: String,
    url: String,
    file_name: Option<String>,
) -> Result<DownloadResult, String> {
    logs::info(&format!("Descargando {url}"));
    cancelled().lock().map(|mut c| c.remove(&id)).ok();

    let resp = client()?
        .get(&url)
        .send()
        .await
        .map_err(|e| {
            let msg = format!("No se pudo conectar con {}: {e}", host_of(&url));
            logs::error(&msg);
            msg
        })?;

    let status = resp.status();
    if !status.is_success() {
        let msg = format!("El servidor respondió {} al descargar de {}", status.as_u16(), host_of(&url));
        logs::error(&msg);
        return Err(msg);
    }

    let content_type = header(&resp, "content-type");
    let total = resp.content_length().unwrap_or(0);
    let final_url = resp.url().to_string();

    let name = disposition_name(&header(&resp, "content-disposition"))
        .or(file_name.filter(|n| !n.trim().is_empty()))
        .or_else(|| {
            final_url
                .split('?')
                .next()
                .and_then(|u| u.rsplit('/').next())
                .map(percent_decode)
                .filter(|n| n.contains('.'))
        })
        .unwrap_or_else(|| "mod.zip".to_string());
    let name = util::clean_file_name(&name);

    let dir = downloads_dir(&app)?;
    let path = dir.join(format!("{}-{}", util::now_ms(), name));
    let mut file = File::create(&path).map_err(|e| format!("No se pudo crear el archivo: {e}"))?;

    let mut resp = resp;
    let mut done: u64 = 0;
    let mut last_emit = 0u64;
    loop {
        if cancelled().lock().map(|c| c.contains(&id)).unwrap_or(false) {
            drop(file);
            let _ = fs::remove_file(&path);
            logs::info("Descarga cancelada");
            return Err("Descarga cancelada".into());
        }
        let chunk = match resp.chunk().await {
            Ok(Some(c)) => c,
            Ok(None) => break,
            Err(e) => {
                drop(file);
                let _ = fs::remove_file(&path);
                let msg = format!("La descarga se cortó: {e}");
                logs::error(&msg);
                return Err(msg);
            }
        };
        if let Err(e) = file.write_all(&chunk) {
            drop(file);
            let _ = fs::remove_file(&path);
            let msg = format!("No hay espacio o no se pudo escribir: {e}");
            logs::error(&msg);
            return Err(msg);
        }
        done += chunk.len() as u64;
        let now = util::now_ms();
        if now - last_emit > 150 {
            last_emit = now;
            let _ = app.emit(
                "fv-progress",
                Progress { id: id.clone(), stage: "download".into(), done, total },
            );
        }
    }
    file.flush().ok();
    drop(file);
    let _ = app.emit(
        "fv-progress",
        Progress { id: id.clone(), stage: "download".into(), done, total: total.max(done) },
    );

    // Páginas web pequeñas (Drive/MediaFire) se devuelven para que la interfaz las lea.
    let mut html = None;
    if content_type.starts_with("text/html") && done < 3_000_000 {
        html = fs::read(&path).ok().map(|b| String::from_utf8_lossy(&b).to_string());
        let _ = fs::remove_file(&path);
    }

    logs::info(&format!(
        "Descarga terminada: {name} ({:.1} MB){}",
        done as f64 / 1_048_576.0,
        if html.is_some() { " [página web]" } else { "" }
    ));

    Ok(DownloadResult {
        path: path.to_string_lossy().to_string(),
        file_name: name,
        size: done,
        content_type,
        html,
    })
}

#[tauri::command]
pub fn cancel_download(id: String) {
    if let Ok(mut c) = cancelled().lock() {
        c.insert(id);
    }
}
