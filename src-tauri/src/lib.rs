//! FunkVault: gestor de mods de FNF para Android.
//! Fork de Solar Launcher (Team Solar Engine, licencia MIT).

mod analysis;
mod archive;
mod creator;
mod engines;
mod files;
mod porter;
mod library;
mod logs;
mod modslist;
mod net;
mod pcport;
mod repair;
mod storage;
mod tools;
mod trash;
mod util;

use tauri::Manager;

#[tauri::command]
fn app_version(app: tauri::AppHandle) -> String {
    app.package_info().version.to_string()
}

#[tauri::command]
fn rar_supported() -> bool {
    cfg!(feature = "rar")
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(storage::init())
        .setup(|app| {
            if let Ok(dir) = app.path().app_data_dir() {
                logs::init(dir);
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            app_version,
            storage::storage_status,
            storage::request_storage_access,
            storage::list_apps,
            storage::launch_app,
            storage::take_pending_import,
            storage::native_call,
            engines::scan_engines,
            engines::list_mods,
            engines::toggle_mod,
            engines::delete_mod,
            engines::rename_mod,
            engines::move_mod_priority,
            engines::set_mods_order,
            engines::transfer_mod,
            engines::set_mod_meta,
            engines::detect_mod,
            engines::detect_path,
            archive::analyze_archive,
            archive::install_mod,
            archive::delete_temp,
            archive::extract_all,
            archive::extract_entry,
            library::list_downloads,
            library::delete_download,
            library::rename_download,
            library::export_mod,
            net::http_text,
            net::fb_count,
            net::download_file,
            net::cancel_download,
            logs::log_line,
            logs::get_logs,
            logs::clear_logs,
            tools::fv_read_text,
            tools::fv_write_text,
            tools::mods_usage,
            tools::apply_profile,
            tools::backup_engine,
            tools::backup_info,
            tools::restore_backup,
            tools::audit_mod,
            rar_supported,
            trash::trash_mod,
            trash::trash_file,
            trash::restore_trash,
            trash::list_trash,
            trash::purge_trash,
            creator::read_pack,
            creator::write_pack,
            creator::compare_mods,
            creator::png_optimizer_available,
            creator::optimize_pngs,
            creator::copy_for_edit,
            pcport::pc_scan,
            pcport::pc_convert,
            pcport::read_entry_b64,
            pcport::write_pack_png,
            repair::check_mod,
            files::fs_list,
            files::fs_read_text,
            files::fs_write_text,
            files::fs_read_b64,
            files::fs_write_b64,
            files::fs_read_b64_range,
            files::fs_snapshot,
            archive::apk_kind,
            pcport::mod_complete,
            library::fv_move_dir,
            files::fs_write_b64_part,
            files::fs_mkdir,
            files::fs_rename,
            files::fs_transfer,
            files::fs_trash,
            files::fs_case,
            files::fs_search,
            files::fs_size,
            files::fs_apply_zip,
            files::fs_zip_list,
            files::fs_place,
            porter::case_check,
            porter::pc_check,
            porter::find_orphans,
            porter::move_orphans,
            porter::ogg_available,
            porter::optimize_oggs,
            porter::crash_logs,
            porter::paths_exist,
            porter::mod_replace,
            porter::sprite_check,
            porter::song_check,
            porter::dup_files,
        ])
        .run(tauri::generate_context!())
        .expect("error al iniciar FunkVault");
}
