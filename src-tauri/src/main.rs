#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod win;

use pos_core::net::{Device, PORT};
use serde_json::Value;
use tauri::{AppHandle, Manager, WebviewUrl, WebviewWindowBuilder};

/// كل العمليات تمر من هنا إلى النواة، وهي التي تفحص الصلاحيات.
/// إن كان هذا الجهاز متصلاً بحاسبة رئيسية فالنواة ترسل الطلب إليها عبر الشبكة.
#[tauri::command(async)]
fn api(app: AppHandle, token: String, action: String, payload: Value) -> Result<Value, String> {
    app.state::<Device>().call(&token, &action, &payload)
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

fn open_device(app: &tauri::App) -> Result<Device, String> {
    let dir = app.path().app_local_data_dir().map_err(|e| e.to_string())?;
    // النسخ الاحتياطية في "المستندات" كي تبقى حتى لو أُزيل البرنامج
    let docs = app.path().document_dir().unwrap_or_else(|_| dir.clone());
    Device::open(&dir, &docs.join("Mizan Backups"), PORT)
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
            match open_device(app) {
                Ok(device) => {
                    app.manage(device);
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
