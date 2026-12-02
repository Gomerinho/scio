use tauri::AppHandle;
use tauri_plugin_clipboard_manager::ClipboardExt as _;

const MAX_COPY_CHARS: usize = 500;

#[tauri::command]
pub fn copy_text(app: AppHandle, text: String) -> Result<(), String> {
    if text.chars().count() > MAX_COPY_CHARS {
        return Err(String::from("texte trop long pour le presse-papiers"));
    }
    app.clipboard()
        .write_text(text)
        .map_err(|err| format!("copie impossible : {err}"))
}
