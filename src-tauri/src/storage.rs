//! Puente con el código Kotlin (`android-extra/FunkVaultPlugin.kt`):
//! permiso de archivos, apps instaladas (ícono y versión), abrir juegos
//! y archivos/enlaces recibidos con "Abrir con" o "Compartir".
//! En escritorio (para pruebas) devuelve valores de ejemplo.

use serde::{Deserialize, Serialize};
#[allow(unused_imports)]
use tauri::{
    plugin::{Builder, TauriPlugin},
    AppHandle, Manager, Runtime,
};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StorageStatus {
    /// true si la app ya puede leer y escribir en el almacenamiento.
    pub granted: bool,
    /// Carpeta raíz del almacenamiento (en Android: /storage/emulated/0).
    pub root: String,
}

#[cfg(target_os = "android")]
pub struct NativeHandle<R: Runtime>(pub tauri::plugin::PluginHandle<R>);

/// Plugin interno que conecta Rust con el código Kotlin.
pub fn init<R: Runtime>() -> TauriPlugin<R> {
    Builder::new("funkvault")
        .setup(|_app, _api| {
            #[cfg(target_os = "android")]
            {
                let handle =
                    _api.register_android_plugin("com.lalocf.funkvault", "FunkVaultPlugin")?;
                _app.manage(NativeHandle(handle));
            }
            Ok(())
        })
        .build()
}

#[cfg(target_os = "android")]
fn native<R: Runtime, T: serde::de::DeserializeOwned>(
    app: &AppHandle<R>,
    cmd: &str,
    payload: serde_json::Value,
) -> Result<T, String> {
    let handle = app.state::<NativeHandle<R>>();
    handle.0.run_mobile_plugin::<T>(cmd, payload).map_err(|e| {
        let msg = format!("Error de Android ({cmd}): {e}");
        crate::logs::error(&msg);
        msg
    })
}

#[allow(dead_code)]
fn desktop_root() -> String {
    std::env::var("HOME")
        .or_else(|_| std::env::var("USERPROFILE"))
        .unwrap_or_else(|_| ".".to_string())
}

#[tauri::command]
pub async fn storage_status<R: Runtime>(app: AppHandle<R>) -> Result<StorageStatus, String> {
    #[cfg(target_os = "android")]
    {
        return native(&app, "checkAccess", serde_json::json!({}));
    }
    #[cfg(not(target_os = "android"))]
    {
        let _ = &app;
        Ok(StorageStatus { granted: true, root: desktop_root() })
    }
}

#[tauri::command]
pub async fn request_storage_access<R: Runtime>(app: AppHandle<R>) -> Result<(), String> {
    #[cfg(target_os = "android")]
    {
        native::<R, serde_json::Value>(&app, "requestAccess", serde_json::json!({}))?;
        return Ok(());
    }
    #[cfg(not(target_os = "android"))]
    {
        let _ = &app;
        Ok(())
    }
}

/// Apps instaladas (sin las del sistema), con nombre, paquete, versión e ícono.
#[tauri::command]
pub async fn list_apps<R: Runtime>(app: AppHandle<R>) -> Result<serde_json::Value, String> {
    #[cfg(target_os = "android")]
    {
        return native(&app, "listApps", serde_json::json!({}));
    }
    #[cfg(not(target_os = "android"))]
    {
        let _ = &app;
        Ok(serde_json::json!({ "apps": [] }))
    }
}

/// Abre un juego instalado.
#[tauri::command]
pub async fn launch_app<R: Runtime>(app: AppHandle<R>, package_name: String) -> Result<(), String> {
    crate::logs::info(&format!("Abriendo {package_name}"));
    #[cfg(target_os = "android")]
    {
        native::<R, serde_json::Value>(
            &app,
            "launchApp",
            serde_json::json!({ "packageName": package_name }),
        )?;
        return Ok(());
    }
    #[cfg(not(target_os = "android"))]
    {
        let _ = (&app, package_name);
        Err("Solo disponible en Android".into())
    }
}

/// Archivo o enlace que llegó con "Abrir con" / "Compartir" (o null).
#[tauri::command]
pub async fn take_pending_import<R: Runtime>(app: AppHandle<R>) -> Result<serde_json::Value, String> {
    #[cfg(target_os = "android")]
    {
        return native(&app, "takePendingImport", serde_json::json!({}));
    }
    #[cfg(not(target_os = "android"))]
    {
        let _ = &app;
        Ok(serde_json::Value::Null)
    }
}

/// Comandos de Android permitidos para llamar directo desde la interfaz.
const NATIVE_ALLOWED: &[&str] = &[
    "enqueueDownload",
    "downloadStatus",
    "cancelDownload",
    "pauseDownload",
    "resumeDownload",
    "haptic",
    "clearFinishedDownloads",
    "requestNotifications",
    "notificationsEnabled",
    "installApk",
    "apkInfo",
    "appDirs",
    "canInstallApks",
    "openInstallSettings",
    "shareFile",
    "armBack",
    "openUrl",
    "downloadNow",
    "restartDownload",
    "discardDownload",
    "setDownloadSlots",
    "netInfo",
    "resolveWeb",
    "pickArchive",
    "safStatus",
    "safRequest",
    "safListMods",
    "safList",
    "safRead",
    "safWrite",
    "safMkdirs",
    "safDelete",
    "safRename",
    "safMove",
    "safCopyIn",
    "safCopyOut",
    "safUsage",
];

/// Puente genérico hacia FunkVaultPlugin.kt (descargas, notificaciones, APK...).
#[tauri::command]
pub async fn native_call<R: Runtime>(
    app: AppHandle<R>,
    cmd: String,
    args: Option<serde_json::Value>,
) -> Result<serde_json::Value, String> {
    if !NATIVE_ALLOWED.contains(&cmd.as_str()) {
        return Err(format!("Comando no permitido: {cmd}"));
    }
    #[cfg(target_os = "android")]
    {
        return native(&app, &cmd, args.unwrap_or_else(|| serde_json::json!({})));
    }
    #[cfg(not(target_os = "android"))]
    {
        let _ = (&app, args);
        Err("Solo disponible en Android".into())
    }
}
