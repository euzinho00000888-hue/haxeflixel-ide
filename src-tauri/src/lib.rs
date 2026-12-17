use hxide_core::{default_workspace, dispatch, App};
use serde_json::Value;
use tauri::{Manager, State};

/// Único comando exposto à interface: encaminha para o núcleo. Roda em thread própria
/// (comando `async`) para que chamadas bloqueantes não travem a WebView.
#[tauri::command]
async fn call(app: State<'_, App>, cmd: String, args: Value) -> Result<Value, String> {
    dispatch(&app, &cmd, args)
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .setup(|handle| {
            let data_dir = handle.path().app_data_dir().map_err(|e| e.to_string())?;
            std::fs::create_dir_all(&data_dir).ok();
            handle.manage(App::new(default_workspace(), data_dir));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![call])
        .run(tauri::generate_context!())
        .expect("erro ao iniciar o HaxeFlixel IDE");
}
