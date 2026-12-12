use tauri::AppHandle;

use crate::translation::{self, Language};

/// Translate text for the Text Translation page. Runs off the UI thread; the
/// loaded model is reused by later calls. `request_id` lets a newer request
/// stop an older one between chunks.
#[tauri::command]
#[specta::specta]
pub async fn translate_text(
    app: AppHandle,
    text: String,
    target: Language,
    request_id: u32,
) -> Result<String, String> {
    tokio::task::spawn_blocking(move || {
        translation::translate_text(&app, &text, target, request_id)
    })
    .await
    .map_err(|e| format!("Translation stopped unexpectedly: {e}"))?
}

#[tauri::command]
#[specta::specta]
pub fn cancel_text_translation() {
    translation::cancel_text();
}
