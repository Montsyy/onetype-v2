mod error;
mod import;
mod storage;
mod transfer;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let builder = tauri::Builder::default()
        .plugin(tauri_plugin_store::Builder::default().build())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_fs::init());

    #[cfg(mobile)]
    let builder = builder.plugin(tauri_plugin_barcode_scanner::init());

    builder
        .manage(storage::StorageState::default())
        .manage(transfer::TransferState::default())
        .invoke_handler(tauri::generate_handler![
            storage::storage_activate,
            storage::storage_scan,
            import::import_md_from_downloads,
            transfer::transfer_start_send,
            transfer::transfer_stop_send,
            transfer::transfer_receive,
            transfer::transfer_cancel_receive
        ])
        .run(tauri::generate_context!())
        .expect("error while running OneType");
}
