mod host;
mod image;
mod pty;
mod qmp;
mod seed;
mod vm;
mod workspace;

use host::{collect_status, data_dir, HostStatus};
use pty::PtyMap;
use std::path::PathBuf;
use std::sync::Mutex;
use tauri::{AppHandle, Manager, State};
use vm::{VmConfig, VmMap, VmSummary};
use workspace::DirEntry;

struct AppState {
    ptys: PtyMap,
    vms: VmMap,
    workspace: Mutex<Option<PathBuf>>,
}

async fn blocking<T: Send + 'static>(
    work: impl FnOnce() -> T + Send + 'static,
) -> Result<T, String> {
    tauri::async_runtime::spawn_blocking(work)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn host_status() -> Result<HostStatus, String> {
    blocking(collect_status).await
}

#[tauri::command]
async fn ensure_image() -> Result<String, String> {
    blocking(image::ensure_image).await?
}

#[tauri::command]
fn data_directory() -> String {
    data_dir().display().to_string()
}

#[tauri::command]
fn workspace_set(state: State<AppState>, path: String) -> Result<String, String> {
    let buf = PathBuf::from(&path);
    if !buf.is_dir() {
        return Err("workspace path is not a folder".into());
    }
    *state.workspace.lock().map_err(|e| e.to_string())? = Some(buf);
    Ok(path)
}

#[tauri::command]
fn workspace_get(state: State<AppState>) -> Result<Option<String>, String> {
    Ok(state
        .workspace
        .lock()
        .map_err(|e| e.to_string())?
        .as_ref()
        .map(|p| p.display().to_string()))
}

fn workspace_root(state: &State<AppState>) -> Result<PathBuf, String> {
    state
        .workspace
        .lock()
        .map_err(|e| e.to_string())?
        .clone()
        .ok_or_else(|| "open a folder first".into())
}

#[tauri::command]
fn list_dir(state: State<AppState>, rel: String) -> Result<Vec<DirEntry>, String> {
    workspace::list_dir(&workspace_root(&state)?, &rel)
}

#[tauri::command]
fn read_text(state: State<AppState>, rel: String) -> Result<String, String> {
    workspace::read_text(&workspace_root(&state)?, &rel)
}

#[tauri::command]
fn write_text(state: State<AppState>, rel: String, contents: String) -> Result<(), String> {
    workspace::write_text(&workspace_root(&state)?, &rel, &contents)
}

#[tauri::command]
fn pty_spawn(app: AppHandle, state: State<AppState>, cols: u16, rows: u16) -> Result<String, String> {
    pty::spawn(app, state.ptys.clone(), cols, rows)
}

#[tauri::command]
fn pty_write(state: State<AppState>, id: String, data: String) -> Result<(), String> {
    let bytes = base64::Engine::decode(&base64::engine::general_purpose::STANDARD, data)
        .map_err(|e| e.to_string())?;
    pty::write_bytes(&state.ptys, &id, &bytes)
}

#[tauri::command]
fn pty_resize(state: State<AppState>, id: String, cols: u16, rows: u16) -> Result<(), String> {
    pty::resize(&state.ptys, &id, cols, rows)
}

#[tauri::command]
fn pty_kill(state: State<AppState>, id: String) -> Result<(), String> {
    pty::kill(&state.ptys, &id)
}

#[tauri::command]
fn vm_list(state: State<AppState>) -> Result<Vec<VmSummary>, String> {
    vm::list_vms(&state.vms)
}

#[tauri::command]
async fn vm_create(name: String) -> Result<VmConfig, String> {
    blocking(move || vm::create_vm(&name)).await?
}

#[tauri::command]
async fn vm_start(app: AppHandle, state: State<'_, AppState>, name: String) -> Result<VmSummary, String> {
    let vms = state.vms.clone();
    blocking(move || vm::start_vm(app, vms, &name)).await?
}

#[tauri::command]
async fn vm_stop(
    app: AppHandle,
    state: State<'_, AppState>,
    name: String,
    force: bool,
) -> Result<(), String> {
    let vms = state.vms.clone();
    blocking(move || vm::stop_vm(&app, &vms, &name, force)).await?
}

#[tauri::command]
fn vm_status(state: State<AppState>, name: String) -> Result<VmSummary, String> {
    vm::summary_one(&state.vms, &name)
}

#[tauri::command]
fn vm_serial_write(state: State<AppState>, name: String, data: String) -> Result<(), String> {
    let bytes = base64::Engine::decode(&base64::engine::general_purpose::STANDARD, data)
        .map_err(|e| e.to_string())?;
    vm::serial_write(&state.vms, &name, &bytes)
}

#[tauri::command]
async fn vm_hardware_get(
    state: State<'_, AppState>,
    name: String,
) -> Result<serde_json::Value, String> {
    let vms = state.vms.clone();
    blocking(move || vm::hardware_get(&vms, &name)).await?
}

#[tauri::command]
async fn vm_hardware_set(
    state: State<'_, AppState>,
    name: String,
    patch: VmConfig,
) -> Result<VmConfig, String> {
    let vms = state.vms.clone();
    blocking(move || vm::hardware_set(&vms, &name, patch)).await?
}

#[tauri::command]
async fn vm_action(
    state: State<'_, AppState>,
    name: String,
    action: String,
    arg: Option<String>,
) -> Result<String, String> {
    let vms = state.vms.clone();
    blocking(move || vm::vm_action(&vms, &name, &action, arg)).await?
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .manage(AppState {
            ptys: pty::new_map(),
            vms: vm::new_map(),
            workspace: Mutex::new(None),
        })
        .invoke_handler(tauri::generate_handler![
            host_status,
            ensure_image,
            data_directory,
            workspace_set,
            workspace_get,
            list_dir,
            read_text,
            write_text,
            pty_spawn,
            pty_write,
            pty_resize,
            pty_kill,
            vm_list,
            vm_create,
            vm_start,
            vm_stop,
            vm_status,
            vm_serial_write,
            vm_hardware_get,
            vm_hardware_set,
            vm_action
        ])
        .setup(|app| {
            let _ = std::fs::create_dir_all(data_dir().join("vms"));
            let _ = std::fs::create_dir_all(data_dir().join("images"));
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.set_title("$udo-N0tepad");
            }
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("error while building $udo-N0tepad")
        .run(|app, event| {
            if let tauri::RunEvent::Exit = event {
                if let Some(state) = app.try_state::<AppState>() {
                    if let Ok(guard) = state.vms.lock() {
                        let names: Vec<String> = guard.keys().cloned().collect();
                        drop(guard);
                        for name in names {
                            let _ = vm::stop_vm(app, &state.vms, &name, true);
                        }
                    }
                }
            }
        });
}
