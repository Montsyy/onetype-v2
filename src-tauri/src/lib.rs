mod backup;
mod error;
mod history;
mod i18n;
mod images;
mod import;
mod intake;
mod library;
mod links;
mod open;
mod peers;
mod relocate;
mod search;
mod spell;
mod storage;
mod tags;
mod transfer;
mod trash;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let builder = tauri::Builder::default();
    #[cfg(desktop)]
    let builder = builder.plugin(tauri_plugin_single_instance::init(|app, args, cwd| {
        open::queue(
            app,
            args.get(1..).unwrap_or_default(),
            std::path::Path::new(&cwd),
        );
        if let Some(window) = tauri::Manager::get_webview_window(app, "main") {
            let _ = window.unminimize();
            let _ = window.show();
            let _ = window.set_focus();
        }
    }));
    builder
        .plugin(tauri_plugin_store::Builder::default().build())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_fs::init())
        .plugin(tauri_plugin_opener::init())
        .manage(storage::StorageState::default())
        .manage(transfer::TransferState::default())
        .manage(open::OpenState::default())
        .manage(peers::PeerState::default())
        .setup(|_app| {
            peers::init(_app.handle());
            #[cfg(desktop)]
            {
                let args: Vec<std::ffi::OsString> = std::env::args_os().skip(1).collect();
                let cwd = std::env::current_dir().unwrap_or_default();
                open::queue(_app.handle(), &args, &cwd);
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            i18n::app_set_locale,
            storage::storage_activate,
            storage::storage_scan,
            import::import_md_from_downloads,
            open::take_pending_opens,
            transfer::transfer_start_send,
            transfer::transfer_stop_send,
            transfer::transfer_receive,
            transfer::transfer_cancel_receive,
            transfer::transfer_resolve,
            transfer::transfer_discard_pending,
            relocate::move_check,
            relocate::move_apply,
            trash::trash_move,
            trash::trash_list,
            trash::trash_restore,
            trash::trash_delete,
            trash::trash_empty,
            history::history_capture,
            history::history_list,
            history::history_read,
            history::history_compare,
            history::history_rename,
            search::notes_search,
            links::links_update,
            images::image_save,
            images::image_import,
            backup::backup_export,
            backup::backup_import,
            tags::tags_scan,
            peers::peers_start,
            peers::peers_list,
            peers::peers_pair_host,
            peers::peers_pair_cancel,
            peers::peers_pair_join,
            peers::peers_remove,
            peers::peers_set_sync,
            peers::peers_send,
            peers::peers_sync_plan,
            peers::peers_sync_apply,
            peers::peers_sync_discard,
            spell::spell_check,
            spell::spell_suggest,
            intake::intake_paths,
            intake::intake_file,
            intake::drag_start
        ])
        .run(tauri::generate_context!())
        .expect("error while running OneType");
}
