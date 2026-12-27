#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod win;

use pos_core::App;
use serde_json::Value;
use std::sync::Mutex;
use tauri::{AppHandle, Manager, WebviewUrl, WebviewWindowBuilder};

struct Pos(Mutex<App>);

/// كل العمليات تمر من هنا إلى النواة، وهي التي تفحص الصلاحيات.
#[tauri::command(async)]
fn api(app: AppHandle, token: String, action: String, payload: Value) -> Result<Value, String> {
    let pos = app.state::<Pos>();
    let mut core = pos.0.lock().unwrap_or_else(|e| e.into_inner());
    core.call(&token, &action, &payload)
}

#[tauri::command(async)]
fn printers() -> Vec<String> {
    win::printers()
}

/// يرسل الوصل إلى الطابعة الحرارية مباشرة دون نافذة الطباعة.
#[tauri::command(async)]
fn print_raw(printer: String, data: Vec<u8>) -> Result<(), String> {
    win::print_raw(&printer, &data)
}

/// يطبع صورة الوصل عبر تعريف الطابعة في ويندوز، بلا نافذة أيضاً.
#[tauri::command(async)]
fn print_image(printer: String, width: u32, data: Vec<u8>) -> Result<(), String> {
    win::print_image(&printer, width as usize, &data, None)
}

fn open_core(app: &tauri::App) -> Result<App, String> {
    let dir = app.path().app_local_data_dir().map_err(|e| e.to_string())?;
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    // النسخ الاحتياطية في "المستندات" كي تبقى حتى لو أُزيل البرنامج
    let docs = app.path().document_dir().unwrap_or_else(|_| dir.clone());
    App::open(&dir.join("kasher.db"), &docs.join("Mizan Kasher Backups"))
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
                    app.manage(Pos(Mutex::new(core)));
                }
                Err(e) => {
                    win::fatal(&format!("تعذر فتح بيانات البرنامج:\n{e}"));
                    std::process::exit(1);
                }
            }
            WebviewWindowBuilder::new(app, "main", WebviewUrl::default())
                .title("ميزان")
                .inner_size(1280.0, 800.0)
                .min_inner_size(1000.0, 620.0)
                .maximized(true)
                .build()?;
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![api, printers, print_raw, print_image])
        .run(tauri::generate_context!());
    if let Err(e) = result {
        win::fatal(&format!("تعذر تشغيل البرنامج:\n{e}"));
    }
}
