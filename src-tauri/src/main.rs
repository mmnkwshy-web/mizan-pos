#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod win;

use serde_json::Value;
use std::sync::Mutex;
use tauri::{Manager, State, WebviewUrl, WebviewWindowBuilder};

struct Core(Mutex<pos_core::App>);

/// كل عمليات البيع والمخزن تمر من هنا إلى النواة، وهي التي تفحص الصلاحيات.
#[tauri::command]
fn api(core: State<'_, Core>, action: String, payload: Value) -> Result<Value, String> {
    let mut app = core.0.lock().unwrap_or_else(|e| e.into_inner());
    app.call(&action, &payload)
}

#[tauri::command]
fn printers() -> Vec<String> {
    win::printers()
}

/// يرسل الإيصال إلى الطابعة الحرارية مباشرة دون نافذة الطباعة.
#[tauri::command(async)]
fn print_raw(printer: String, data: Vec<u8>) -> Result<(), String> {
    win::print_raw(&printer, &data)
}

fn open_core(app: &tauri::App) -> Result<pos_core::App, String> {
    let dir = app.path().app_local_data_dir().map_err(|e| e.to_string())?;
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    // النسخ الاحتياطية في "المستندات" كي تبقى حتى لو أُزيل البرنامج
    let docs = app.path().document_dir().unwrap_or_else(|_| dir.clone());
    pos_core::App::open(&dir.join("mizan.db"), &docs.join("Mizan Backups"))
}

fn main() {
    let result = tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            if let Some(w) = app.get_webview_window("main") {
                let _ = w.unminimize();
                let _ = w.set_focus();
            }
        }))
        .setup(|app| {
            match open_core(app) {
                Ok(core) => {
                    app.manage(Core(Mutex::new(core)));
                }
                Err(e) => {
                    win::fatal(&format!("تعذر فتح بيانات البرنامج:\n{e}"));
                    std::process::exit(1);
                }
            }
            WebviewWindowBuilder::new(app, "main", WebviewUrl::default())
                .title("ميزان")
                .inner_size(1280.0, 800.0)
                .min_inner_size(1024.0, 640.0)
                .maximized(true)
                .build()?;
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![api, printers, print_raw])
        .run(tauri::generate_context!());
    if let Err(e) = result {
        win::fatal(&format!("تعذر تشغيل البرنامج:\n{e}"));
    }
}
