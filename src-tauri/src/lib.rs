use base64::{engine::general_purpose::STANDARD as BASE64, Engine as _};
use serde::Serialize;
use std::path::PathBuf;
use tauri_plugin_dialog::DialogExt;

#[derive(Serialize)]
struct InitialFilePayload {
    name: String,
    mime: String,
    data_base64: String,
}

#[tauri::command]
async fn save_file_dialog(
    app: tauri::AppHandle,
    filename: String,
    filter_name: String,
    extension: String,
    data_base64: String,
) -> Result<bool, String> {
    let ext_ref = extension.as_str();
    let chosen = app
        .dialog()
        .file()
        .set_file_name(&filename)
        .add_filter(&filter_name, &[ext_ref])
        .blocking_save_file();

    let Some(file_path) = chosen else {
        return Ok(false);
    };

    let path = file_path
        .into_path()
        .map_err(|e| format!("Invalid save path: {e}"))?;

    let bytes = BASE64
        .decode(data_base64.as_bytes())
        .map_err(|e| format!("Base64 decode failed: {e}"))?;

    std::fs::write(&path, &bytes).map_err(|e| format!("Failed to write file: {e}"))?;
    Ok(true)
}

#[tauri::command]
fn get_initial_file() -> Option<InitialFilePayload> {
    let allowed = ["pdf", "png", "jpg", "jpeg", "webp"];
    for arg in std::env::args().skip(1) {
        if arg.starts_with('-') {
            continue;
        }
        let path = PathBuf::from(&arg);
        if !path.is_file() {
            continue;
        }
        let ext = path
            .extension()
            .and_then(|e| e.to_str())
            .map(|e| e.to_ascii_lowercase())
            .unwrap_or_default();
        if !allowed.contains(&ext.as_str()) {
            continue;
        }
        if let Ok(bytes) = std::fs::read(&path) {
            let name = path
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("document.pdf")
                .to_string();
            let mime = match ext.as_str() {
                "pdf" => "application/pdf",
                "png" => "image/png",
                "jpg" | "jpeg" => "image/jpeg",
                "webp" => "image/webp",
                _ => "application/octet-stream",
            }
            .to_string();
            return Some(InitialFilePayload {
                name,
                mime,
                data_base64: BASE64.encode(bytes),
            });
        }
    }
    None
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .invoke_handler(tauri::generate_handler![save_file_dialog, get_initial_file])
        .run(tauri::generate_context!())
        .expect("error while running DocuGrain");
}
