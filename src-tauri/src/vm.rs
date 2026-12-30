use crate::host::{
    accel_help_has_whpx, find_firmware, find_qemu, find_qemu_img, golden_image_path,
    hypervisor_present, qemu_share_dir, vms_dir,
};
use crate::image::ensure_image;
use crate::qmp::QmpClient;
use crate::seed::write_nocloud_iso;
use base64::Engine;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tauri::{AppHandle, Emitter};

static DISK_OP: Mutex<()> = Mutex::new(());
const MAX_RUNNING: usize = 2;
const MAX_TOTAL_RAM_MB: u32 = 6144;
const DEFAULT_CPUS: u32 = 2;
const DEFAULT_RAM_MB: u32 = 2048;
const DEFAULT_DISK_GB: u32 = 20;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VmConfig {
    pub name: String,
    pub cpus: u32,
    pub ram_mb: u32,
    pub disk_gb: u32,
    pub network: bool,
    pub clipboard: bool,
    pub shared_folder: Option<String>,
    pub usb: bool,
    pub gpu: String,
    pub firmware: String,
    pub boot_order: String,
    pub iso_path: Option<String>,
    pub extra_nics: u32,
    pub ssh_forward: bool,
    pub provisioned: bool,
}

impl VmConfig {
    pub fn defaults(name: &str) -> Self {
        Self {
            name: name.to_string(),
            cpus: DEFAULT_CPUS,
            ram_mb: DEFAULT_RAM_MB,
            disk_gb: DEFAULT_DISK_GB,
            network: true,
            clipboard: false,
            shared_folder: None,
            usb: false,
            gpu: "std".into(),
            firmware: "uefi".into(),
            boot_order: "c".into(),
            iso_path: None,
            extra_nics: 0,
            ssh_forward: false,
            provisioned: false,
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VmSummary {
    pub name: String,
    pub running: bool,
    pub config: VmConfig,
    pub accel: Option<String>,
    pub serial_ready: bool,
    pub desktop_ws_port: Option<u16>,
}

pub struct RunningVm {
    pub child: Child,
    pub config: VmConfig,
    pub accel: String,
    pub qmp_port: u16,
    pub vnc_ws_port: u16,
    pub serial_writer: Option<TcpStream>,
}

pub type VmMap = Arc<Mutex<HashMap<String, RunningVm>>>;

pub fn new_map() -> VmMap {
    Arc::new(Mutex::new(HashMap::new()))
}

pub fn validate_name(name: &str) -> Result<(), String> {
    if name.is_empty() || name.len() > 32 {
        return Err("VM name must be 1-32 characters".into());
    }
    let upper = name.to_ascii_uppercase();
    if name.starts_with('-')
        || matches!(upper.as_str(), "CON" | "NUL" | "AUX" | "PRN")
        || (upper.len() == 4 && (upper.starts_with("COM") || upper.starts_with("LPT"))
            && upper.as_bytes()[3].is_ascii_digit())
    {
        return Err("reserved VM name".into());
    }
    if !name
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
    {
        return Err("VM name may only contain letters, numbers, dash, underscore".into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn invalid_names_never_reach_disk_actions() {
        for name in ["../outside", "", "-option", "COM1", "nul"] {
            assert!(validate_name(name).is_err(), "{name}");
        }
        assert!(validate_name("work_1-dev").is_ok());
        let result = vm_action(&new_map(), "../outside", "pause", None);
        assert_eq!(result.unwrap_err(), validate_name("../outside").unwrap_err());
    }

    #[test]
    fn vnc_display_stays_in_the_qemu_range() {
        let display = free_vnc_display().expect("a free VNC display");
        assert!((1..100).contains(&display), "{display}");
        assert!(TcpListener::bind(("127.0.0.1", 5900 + display)).is_ok());
    }
}

fn vm_dir(name: &str) -> PathBuf {
    vms_dir().join(name)
}

fn config_path(name: &str) -> PathBuf {
    vm_dir(name).join("vm.json")
}

fn disk_path(name: &str) -> PathBuf {
    vm_dir(name).join("disk.qcow2")
}

fn nvram_path(name: &str) -> PathBuf {
    vm_dir(name).join("nvram.fd")
}

fn seed_path(name: &str) -> PathBuf {
    vm_dir(name).join("seed.iso")
}

fn launch_log_path(name: &str) -> PathBuf {
    vm_dir(name).join("qemu.log")
}

fn launch_cmd_path(name: &str) -> PathBuf {
    vm_dir(name).join("last-launch.txt")
}

pub fn load_config(name: &str) -> Result<VmConfig, String> {
    validate_name(name)?;
    let text = fs::read_to_string(config_path(name)).map_err(|e| e.to_string())?;
    let config: VmConfig = serde_json::from_str(&text).map_err(|e| e.to_string())?;
    if config.name != name {
        return Err(format!("Use the exact VM name: {}", config.name));
    }
    Ok(config)
}

pub fn save_config(config: &VmConfig) -> Result<(), String> {
    validate_name(&config.name)?;
    fs::create_dir_all(vm_dir(&config.name)).map_err(|e| e.to_string())?;
    let text = serde_json::to_string_pretty(config).map_err(|e| e.to_string())?;
    fs::write(config_path(&config.name), text).map_err(|e| e.to_string())
}

pub fn list_vms(running: &VmMap) -> Result<Vec<VmSummary>, String> {
    fs::create_dir_all(vms_dir()).map_err(|e| e.to_string())?;
    let running_guard = running.lock().map_err(|e| e.to_string())?;
    let mut out = Vec::new();
    if let Ok(entries) = fs::read_dir(vms_dir()) {
        for entry in entries.flatten() {
            if !entry.path().is_dir() {
                continue;
            }
            let name = entry.file_name().to_string_lossy().to_string();
            if let Ok(config) = load_config(&name) {
                let live = running_guard.get(&name);
                out.push(VmSummary {
                    name: name.clone(),
                    running: live.is_some(),
                    config,
                    accel: live.map(|v| v.accel.clone()),
                    serial_ready: live.and_then(|v| v.serial_writer.as_ref()).is_some(),
                    desktop_ws_port: live.map(|v| v.vnc_ws_port),
                });
            }
        }
    }
    out.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(out)
}

pub fn create_vm(name: &str) -> Result<VmConfig, String> {
    validate_name(name)?;
    let _guard = DISK_OP.lock().map_err(|e| e.to_string())?;
    let dir = vm_dir(name);
    if dir.exists() && disk_path(name).exists() {
        return load_config(name);
    }
    ensure_image()?;
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    fs::copy(golden_image_path(), disk_path(name)).map_err(|e| e.to_string())?;
    let qemu_img = find_qemu_img().ok_or("qemu-img.exe not found")?;
    let status = Command::new(qemu_img)
        .args([
            "resize",
            &disk_path(name).display().to_string(),
            &format!("{DEFAULT_DISK_GB}G"),
        ])
        .status()
        .map_err(|e| e.to_string())?;
    if !status.success() {
        return Err("qemu-img resize failed".into());
    }
    let config = VmConfig::defaults(name);
    save_config(&config)?;
    write_nocloud_iso(&seed_path(name), name)?;
    Ok(config)
}

fn free_port() -> Result<u16, String> {
    let listener = TcpListener::bind("127.0.0.1:0").map_err(|e| e.to_string())?;
    Ok(listener.local_addr().map_err(|e| e.to_string())?.port())
}

fn free_vnc_display() -> Result<u16, String> {
    // QEMU treats the VNC value as a display number and binds 5900+display.
    // Ephemeral ports minus 5900 produce huge display numbers and the wrong port.
    for display in 1..100u16 {
        if TcpListener::bind(("127.0.0.1", 5900 + display)).is_ok() {
            return Ok(display);
        }
    }
    Err("no VNC display available".into())
}

fn running_ram(map: &HashMap<String, RunningVm>) -> u32 {
    map.values().map(|vm| vm.config.ram_mb).sum()
}

pub fn start_vm(app: AppHandle, running: VmMap, name: &str) -> Result<VmSummary, String> {
    validate_name(name)?;
    create_vm(name)?;
    let _guard = DISK_OP.lock().map_err(|e| e.to_string())?;
    {
        let guard = running.lock().map_err(|e| e.to_string())?;
        if guard.contains_key(name) {
            drop(guard);
            return summary_one(&running, name);
        }
        if guard.len() >= MAX_RUNNING {
            return Err("at most 2 VMs can run on this host".into());
        }
        let config = load_config(name)?;
        if running_ram(&guard) + config.ram_mb > MAX_TOTAL_RAM_MB {
            return Err("guest RAM cap is 6 GB total".into());
        }
    }

    let qemu = find_qemu().ok_or("qemu-system-x86_64.exe not found")?;
    let config = load_config(name)?;
    write_nocloud_iso(&seed_path(name), name)?;
    let accel = if accel_help_has_whpx(&qemu) && hypervisor_present() {
        "whpx"
    } else {
        "tcg"
    };
    let qmp_port = free_port()?;
    let serial_port = free_port()?;
    let vnc_display = free_vnc_display()?;
    let vnc_ws_port = free_port()?;

    let mut args: Vec<String> = vec![
        "-name".into(),
        config.name.clone(),
        "-machine".into(),
        "q35".into(),
        "-accel".into(),
        accel.into(),
        "-smp".into(),
        config.cpus.to_string(),
        "-m".into(),
        config.ram_mb.to_string(),
        "-drive".into(),
        format!(
            "file={},format=qcow2,if=virtio",
            disk_path(name).display()
        ),
        "-device".into(),
        "virtio-rng-pci".into(),
        "-device".into(),
        "qemu-xhci".into(),
        "-device".into(),
        "usb-tablet".into(),
        "-vga".into(),
        config.gpu.clone(),
        "-display".into(),
        "none".into(),
        "-vnc".into(),
        format!("127.0.0.1:{vnc_display},websocket={vnc_ws_port}"),
        "-serial".into(),
        format!("tcp:127.0.0.1:{serial_port},server=on,wait=off"),
        "-qmp".into(),
        format!("tcp:127.0.0.1:{qmp_port},server=on,wait=off"),
        "-boot".into(),
        format!("order={}", config.boot_order),
        "-rtc".into(),
        "base=utc".into(),
        "-L".into(),
        qemu_share_dir(&qemu).display().to_string(),
    ];

    if accel == "whpx" {
        args.splice(6..6, ["-cpu".into(), "max".into()]);
    }

    let (code, vars) = find_firmware(&qemu);
    if config.firmware == "uefi" {
        if let (Some(code), Some(vars)) = (code, vars) {
            if !nvram_path(name).exists() {
                fs::copy(&vars, nvram_path(name)).map_err(|e| e.to_string())?;
            }
            args.push("-drive".into());
            args.push(format!(
                "if=pflash,format=raw,readonly=on,file={}",
                code.display()
            ));
            args.push("-drive".into());
            args.push(format!(
                "if=pflash,format=raw,file={}",
                nvram_path(name).display()
            ));
        }
    }

    if config.network {
        let mut netdev = "user,id=net0".to_string();
        if config.ssh_forward {
            netdev.push_str(",hostfwd=tcp:127.0.0.1:2222-:22");
        }
        args.extend([
            "-netdev".into(),
            netdev,
            "-device".into(),
            "virtio-net-pci,netdev=net0".into(),
        ]);
        for i in 0..config.extra_nics {
            let id = format!("net{}", i + 1);
            args.extend([
                "-netdev".into(),
                format!("user,id={id}"),
                "-device".into(),
                format!("virtio-net-pci,netdev={id}"),
            ]);
        }
    } else {
        args.extend(["-nic".into(), "none".into()]);
    }

    args.extend(["-device".into(), "virtio-scsi-pci,id=scsi0".into()]);
    args.extend([
        "-drive".into(),
        format!(
            "file={},format=raw,if=none,id=cidata,media=cdrom,readonly=on",
            seed_path(name).display()
        ),
        "-device".into(),
        "scsi-cd,drive=cidata,id=cidata-cd,bus=scsi0.0".into(),
    ]);

    let mut cdrom = "if=none,id=cdrom0,media=cdrom".to_string();
    if let Some(iso) = &config.iso_path {
        if Path::new(iso).exists() {
            cdrom.push_str(&format!(",file={iso},format=raw,readonly=on"));
        }
    }
    args.extend([
        "-drive".into(),
        cdrom,
        "-device".into(),
        "scsi-cd,drive=cdrom0,id=cd0,bus=scsi0.0".into(),
    ]);

    if let Some(share) = &config.shared_folder {
        if Path::new(share).exists() {
            args.extend([
                "-virtfs".into(),
                format!(
                    "local,path={share},mount_tag=host0,security_model=mapped,id=host0"
                ),
            ]);
        }
    }

    let log = fs::File::create(launch_log_path(name)).map_err(|e| e.to_string())?;
    let _ = fs::write(
        launch_cmd_path(name),
        format!("{} {}\n", qemu.display(), args.join(" ")),
    );
    let mut child = Command::new(&qemu)
        .args(&args)
        .current_dir(qemu.parent().unwrap_or_else(|| Path::new(".")))
        .stdin(Stdio::null())
        .stdout(Stdio::from(log.try_clone().map_err(|e| e.to_string())?))
        .stderr(Stdio::from(log))
        .spawn()
        .map_err(|e| format!("failed to start QEMU: {e}"))?;

    let connection = connect_serial(serial_port, &mut child).and_then(|serial| {
        let writer = serial.try_clone().map_err(|e| e.to_string())?;
        Ok((serial, writer))
    });
    let (serial, writer) = match connection {
        Ok(pair) => pair,
        Err(err) => {
            let _ = child.kill();
            let _ = child.wait();
            return Err(format!("{err}. See {}", launch_log_path(name).display()));
        }
    };
    let pid = child.id();
    running.lock().map_err(|e| e.to_string())?.insert(
        name.to_string(),
        RunningVm {
            child,
            config: config.clone(),
            accel: accel.to_string(),
            qmp_port,
            vnc_ws_port,
            serial_writer: Some(writer),
        },
    );

    spawn_serial_reader(app.clone(), name.to_string(), serial);
    watch_exit(app.clone(), running.clone(), name.to_string(), pid);
    let _ = app.emit(
        "vm-state",
        serde_json::json!({ "name": name, "running": true, "accel": accel }),
    );
    summary_one(&running, name)
}

fn connect_serial(port: u16, child: &mut Child) -> Result<TcpStream, String> {
    let mut last = String::from("serial connect failed");
    for _ in 0..50 {
        if let Some(status) = child.try_wait().map_err(|e| e.to_string())? {
            return Err(format!("QEMU exited during startup ({status})"));
        }
        let addr = std::net::SocketAddr::from(([127, 0, 0, 1], port));
        match TcpStream::connect_timeout(&addr, Duration::from_millis(200)) {
            Ok(stream) => {
                stream
                    .set_read_timeout(Some(Duration::from_millis(250)))
                    .ok();
                return Ok(stream);
            }
            Err(err) => {
                last = err.to_string();
                std::thread::sleep(Duration::from_millis(120));
            }
        }
    }
    Err(last)
}

fn spawn_serial_reader(app: AppHandle, name: String, mut stream: TcpStream) {
    std::thread::spawn(move || {
        let mut buf = [0u8; 4096];
        loop {
            match stream.read(&mut buf) {
                Ok(0) => break,
                Ok(n) => {
                    let payload = serde_json::json!({
                        "name": name,
                        "data": base64::engine::general_purpose::STANDARD.encode(&buf[..n]),
                    });
                    let _ = app.emit("serial-data", payload);
                }
                Err(err) if err.kind() == std::io::ErrorKind::TimedOut
                    || err.kind() == std::io::ErrorKind::WouldBlock =>
                {
                    continue;
                }
                Err(_) => break,
            }
        }
    });
}

// Serial EOF alone does not mean that QEMU has released the disk.
fn watch_exit(app: AppHandle, running: VmMap, name: String, pid: u32) {
    std::thread::spawn(move || loop {
        std::thread::sleep(Duration::from_millis(300));
        let Ok(mut guard) = running.lock() else { return };
        let Some(vm) = guard.get_mut(&name) else { return };
        if vm.child.id() != pid {
            return;
        }
        if let Ok(Some(_)) = vm.child.try_wait() {
            guard.remove(&name);
            drop(guard);
            let _ = app.emit("vm-state", serde_json::json!({ "name": name, "running": false }));
            return;
        }
    });
}

pub fn serial_write(running: &VmMap, name: &str, data: &[u8]) -> Result<(), String> {
    let mut guard = running.lock().map_err(|e| e.to_string())?;
    let vm = guard.get_mut(name).ok_or("VM is not running")?;
    let writer = vm.serial_writer.as_mut().ok_or("serial console not ready")?;
    writer.write_all(data).map_err(|e| e.to_string())?;
    writer.flush().map_err(|e| e.to_string())
}

pub fn stop_vm(app: &AppHandle, running: &VmMap, name: &str, force: bool) -> Result<(), String> {
    let _guard = DISK_OP.lock().map_err(|e| e.to_string())?;
    let port = running.lock().map_err(|e| e.to_string())?
        .get(name).map(|vm| vm.qmp_port).ok_or("VM is not running")?;
    if !force {
        QmpClient::connect(port)?.execute("system_powerdown", None)?;
        return Ok(());
    }
    if let Ok(mut qmp) = QmpClient::connect(port) {
        let _ = qmp.execute("quit", None);
    }
    let mut guard = running.lock().map_err(|e| e.to_string())?;
    if let Some(mut vm) = guard.remove(name) {
        let _ = vm.child.kill();
        let _ = vm.child.wait();
    }
    let _ = app.emit(
        "vm-state",
        serde_json::json!({ "name": name, "running": false }),
    );
    Ok(())
}

pub fn summary_one(running: &VmMap, name: &str) -> Result<VmSummary, String> {
    let config = load_config(name)?;
    let guard = running.lock().map_err(|e| e.to_string())?;
    let live = guard.get(name);
    Ok(VmSummary {
        name: name.to_string(),
        running: live.is_some(),
        config,
        accel: live.map(|v| v.accel.clone()),
        serial_ready: live.and_then(|v| v.serial_writer.as_ref()).is_some(),
        desktop_ws_port: live.map(|v| v.vnc_ws_port),
    })
}

pub fn hardware_get(running: &VmMap, name: &str) -> Result<serde_json::Value, String> {
    let summary = summary_one(running, name)?;
    let mut live = serde_json::json!({});
    if summary.running {
        let port = running
            .lock()
            .map_err(|e| e.to_string())?
            .get(name)
            .map(|v| v.qmp_port);
        if let Some(port) = port {
            if let Ok(mut qmp) = QmpClient::connect(port) {
                live = serde_json::json!({
                    "status": qmp.execute("query-status", None).ok(),
                    "cpus": qmp.execute("query-cpus-fast", None).ok(),
                    "block": qmp.execute("query-block", None).ok(),
                    "pci": qmp.execute("query-pci", None).ok(),
                    "usb": qmp.hmp("info usb").ok(),
                    "network": qmp.hmp("info network").ok(),
                    "snapshots": qmp.hmp("info snapshots").ok(),
                    "diskSnapshots": qemu_img_snapshots(name).ok(),
                });
            }
        }
    }
    if !summary.running {
        live = serde_json::json!({
            "diskSnapshots": qemu_img_snapshots(name).unwrap_or_default(),
        });
    }
    Ok(serde_json::json!({
        "summary": summary,
        "live": live,
        "rebootRequired": ["cpus", "ramMb", "diskGb", "gpu", "firmware", "bootOrder", "extraNics", "isoPath"]
    }))
}

fn qemu_img_snapshots(name: &str) -> Result<String, String> {
    let qemu_img = find_qemu_img().ok_or("qemu-img.exe not found")?;
    let output = Command::new(qemu_img)
        .args(["snapshot", "-l", &disk_path(name).display().to_string()])
        .output()
        .map_err(|e| e.to_string())?;
    Ok(String::from_utf8_lossy(&output.stdout).to_string())
}

fn qemu_img_snapshot(name: &str, flag: &str, snap: &str) -> Result<String, String> {
    let qemu_img = find_qemu_img().ok_or("qemu-img.exe not found")?;
    let disk = disk_path(name).display().to_string();
    if flag == "-c" || flag == "-d" {
        // The hardware dialog uses one slot. qemu-img allows duplicate tags, and
        // deleting by tag then removes only one of them.
        loop {
            let listed = qemu_img_snapshots(name)?;
            if !listed.lines().any(|line| line.split_whitespace().nth(1) == Some(snap)) {
                break;
            }
            let deleted = Command::new(&qemu_img)
                .args(["snapshot", "-d", snap, &disk])
                .output()
                .map_err(|e| e.to_string())?;
            if !deleted.status.success() {
                return Err(String::from_utf8_lossy(&deleted.stderr).to_string());
            }
        }
        if flag == "-d" {
            return Ok(format!("disk snapshot {flag} {snap}"));
        }
    }
    let output = Command::new(qemu_img)
        .args(["snapshot", flag, snap, &disk])
        .output()
        .map_err(|e| e.to_string())?;
    if !output.status.success() {
        return Err(String::from_utf8_lossy(&output.stderr).to_string());
    }
    Ok(format!("disk snapshot {flag} {snap}"))
}

pub fn hardware_set(running: &VmMap, name: &str, patch: VmConfig) -> Result<VmConfig, String> {
    validate_name(name)?;
    let _guard = DISK_OP.lock().map_err(|e| e.to_string())?;
    let mut current = load_config(name)?;
    if patch.disk_gb < current.disk_gb {
        return Err("disk shrink is refused".into());
    }
    if patch.cpus == 0 || patch.cpus > 8 {
        return Err("CPU count must be 1-8".into());
    }
    if patch.ram_mb < 512 || patch.ram_mb > MAX_TOTAL_RAM_MB {
        return Err("RAM must be 512-6144 MB".into());
    }
    let disk_grew = patch.disk_gb > current.disk_gb;
    if disk_grew && running.lock().map_err(|e| e.to_string())?.contains_key(name) {
        return Err("Stop the VM before growing its disk".into());
    }
    if patch.boot_order.is_empty() || !patch.boot_order.chars().all(|c| "acdn".contains(c)) {
        return Err("Boot order must use a, c, d or n".into());
    }
    current.cpus = patch.cpus;
    current.ram_mb = patch.ram_mb;
    current.disk_gb = patch.disk_gb;
    current.network = patch.network;
    current.clipboard = patch.clipboard;
    current.shared_folder = patch.shared_folder;
    current.usb = patch.usb;
    current.gpu = patch.gpu;
    current.firmware = patch.firmware;
    current.boot_order = patch.boot_order;
    current.iso_path = patch.iso_path;
    current.extra_nics = patch.extra_nics.min(3);
    current.ssh_forward = patch.ssh_forward;
    if disk_grew {
        let qemu_img = find_qemu_img().ok_or("qemu-img.exe not found")?;
        let status = Command::new(qemu_img)
            .args([
                "resize",
                &disk_path(name).display().to_string(),
                &format!("{}G", current.disk_gb),
            ])
            .status()
            .map_err(|e| e.to_string())?;
        if !status.success() {
            return Err("qemu-img resize failed".into());
        }
    }
    save_config(&current)?;
    Ok(current)
}

pub fn vm_action(running: &VmMap, name: &str, action: &str, arg: Option<String>) -> Result<String, String> {
    validate_name(name)?;
    let _guard = DISK_OP.lock().map_err(|e| e.to_string())?;
    let running_now = running
        .lock()
        .map_err(|e| e.to_string())?
        .contains_key(name);
    if !running_now {
        let snap = arg.clone().unwrap_or_else(|| "snap0".into());
        return match action {
            "snapshot-save" => qemu_img_snapshot(name, "-c", &snap),
            "snapshot-load" => qemu_img_snapshot(name, "-a", &snap),
            "snapshot-delete" => qemu_img_snapshot(name, "-d", &snap),
            _ => Err("VM is not running".into()),
        };
    }
    if action.starts_with("snapshot-") {
        return Err("Stop the VM before using disk snapshots".into());
    }
    let port = running
        .lock()
        .map_err(|e| e.to_string())?
        .get(name)
        .map(|v| v.qmp_port)
        .ok_or("VM is not running")?;
    let mut qmp = QmpClient::connect(port)?;
    match action {
        "pause" => {
            qmp.execute("stop", None)?;
            Ok("paused".into())
        }
        "resume" => {
            qmp.execute("cont", None)?;
            Ok("resumed".into())
        }
        "reset" => {
            qmp.execute("system_reset", None)?;
            Ok("reset".into())
        }
        "powerdown" => {
            qmp.execute("system_powerdown", None)?;
            Ok("powerdown".into())
        }
        "nic-up" => qmp.hmp("set_link net0 on"),
        "nic-down" => qmp.hmp("set_link net0 off"),
        "usb-attach" => {
            let config = load_config(name)?;
            if !config.usb {
                return Err("USB passthrough is disabled for this VM".into());
            }
            let spec = arg.ok_or("USB attach needs vendor:product")?;
            qmp.hmp(&format!(
                "device_add usb-host,id=usb-host0,vendorid=0x{},productid=0x{}",
                spec.split(':').next().unwrap_or("0000"),
                spec.split(':').nth(1).unwrap_or("0000")
            ))
        }
        "iso-attach" => {
            let iso = arg.ok_or("ISO path required")?;
            qmp.hmp(&format!("change cdrom0 \"{iso}\""))
        }
        "usb-detach" => qmp.hmp("device_del usb-host0"),
        other => Err(format!("unknown VM action: {other}")),
    }
}
