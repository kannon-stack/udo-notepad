use serde::Serialize;
use std::path::{Path, PathBuf};
use std::process::Command;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HostStatus {
    pub qemu_path: Option<String>,
    pub qemu_img_path: Option<String>,
    pub qemu_version: Option<String>,
    pub firmware_code: Option<String>,
    pub firmware_vars: Option<String>,
    pub accel: String,
    pub whpx_available: bool,
    pub hypervisor_present: bool,
    pub free_disk_gb: f64,
    pub image_ready: bool,
    pub image_path: String,
    pub warnings: Vec<String>,
}

pub fn data_dir() -> PathBuf {
    let base = std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));
    base.join("udo-N0tepad")
}

pub fn images_dir() -> PathBuf {
    data_dir().join("images")
}

pub fn vms_dir() -> PathBuf {
    data_dir().join("vms")
}

pub fn golden_image_path() -> PathBuf {
    images_dir().join("debian-13-nocloud-amd64.qcow2")
}

pub fn find_qemu() -> Option<PathBuf> {
    find_tool("qemu-system-x86_64.exe")
}

pub fn find_qemu_img() -> Option<PathBuf> {
    find_tool("qemu-img.exe")
}

fn find_tool(name: &str) -> Option<PathBuf> {
    let candidates = [
        data_dir().join("qemu-official").join(name),
        PathBuf::from(r"C:\Program Files\qemu").join(name),
        PathBuf::from(r"C:\Program Files\QEMU").join(name),
        data_dir().join("qemu").join(name),
    ];
    if let Some(path) = candidates.into_iter().find(|p| p.exists()) {
        return Some(path);
    }
    which(name).ok()
}

fn which(name: &str) -> Result<PathBuf, ()> {
    let output = Command::new("where.exe").arg(name).output().map_err(|_| ())?;
    if !output.status.success() {
        return Err(());
    }
    let text = String::from_utf8_lossy(&output.stdout);
    let first = text.lines().next().unwrap_or("").trim();
    if first.is_empty() {
        Err(())
    } else {
        Ok(PathBuf::from(first))
    }
}

pub fn qemu_share_dir(qemu: &Path) -> PathBuf {
    qemu.parent()
        .map(|p| p.join("share"))
        .unwrap_or_else(|| PathBuf::from(r"C:\Program Files\qemu\share"))
}

pub fn find_firmware(qemu: &Path) -> (Option<PathBuf>, Option<PathBuf>) {
    let share = qemu_share_dir(qemu);
    let code_names = [
        "edk2-x86_64-code.fd",
        "OVMF_CODE.fd",
        "edk2-x86_64-secure-code.fd",
    ];
    let vars_names = ["edk2-x86_64-vars.fd", "edk2-i386-vars.fd", "OVMF_VARS.fd"];
    let search_dirs = [
        share.clone(),
        data_dir().join("qemu-official").join("share"),
        data_dir().join("qemu").join("share"),
        PathBuf::from(r"C:\Program Files\qemu\share"),
    ];
    let code = search_dirs.iter().find_map(|dir| {
        code_names.iter().map(|n| dir.join(n)).find(|p| p.exists())
    });
    let vars = search_dirs.iter().find_map(|dir| {
        vars_names.iter().map(|n| dir.join(n)).find(|p| p.exists())
    });
    (code, vars)
}

fn run_qemu(qemu: &Path, args: &[&str]) -> Option<String> {
    let mut child = Command::new(qemu)
        .args(args)
        .current_dir(qemu.parent().unwrap_or_else(|| Path::new(".")))
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .ok()?;
    let start = std::time::Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(_)) => {
                let output = child.wait_with_output().ok()?;
                return Some(format!(
                    "{}{}",
                    String::from_utf8_lossy(&output.stdout),
                    String::from_utf8_lossy(&output.stderr)
                ));
            }
            Ok(None) if start.elapsed() > std::time::Duration::from_secs(8) => {
                let _ = child.kill();
                let _ = child.wait();
                return None;
            }
            Ok(None) => std::thread::sleep(std::time::Duration::from_millis(50)),
            Err(_) => return None,
        }
    }
}

pub fn qemu_version(qemu: &Path) -> Option<String> {
    let text = run_qemu(qemu, &["--version"])?;
    text.lines().next().map(|s| s.trim().to_string())
}

pub fn accel_help_has_whpx(qemu: &Path) -> bool {
    run_qemu(qemu, &["-accel", "help"])
        .map(|text| text.to_lowercase().contains("whpx"))
        .unwrap_or(false)
}

pub fn hypervisor_present() -> bool {
    let output = Command::new("systeminfo").output();
    match output {
        Ok(out) => {
            let text = String::from_utf8_lossy(&out.stdout).to_lowercase();
            text.contains("a hypervisor has been detected")
                || text.contains("hyper-v requirements")
        }
        Err(_) => false,
    }
}

pub fn free_disk_gb() -> f64 {
    let output = Command::new("powershell")
        .args([
            "-NoProfile",
            "-Command",
            "[math]::Round((Get-PSDrive -Name C).Free/1GB,1)",
        ])
        .output();
    match output {
        Ok(out) => String::from_utf8_lossy(&out.stdout)
            .trim()
            .parse::<f64>()
            .unwrap_or(0.0),
        Err(_) => 0.0,
    }
}

pub fn collect_status() -> HostStatus {
    let qemu = find_qemu();
    let qemu_img = find_qemu_img();
    let mut warnings = Vec::new();
    let (firmware_code, firmware_vars) = qemu
        .as_ref()
        .map(|q| find_firmware(q))
        .unwrap_or((None, None));
    let whpx_available = qemu
        .as_ref()
        .map(|q| accel_help_has_whpx(q))
        .unwrap_or(false);
    let hypervisor_present = hypervisor_present();
    let image_path = golden_image_path();
    let image_ready = image_path.exists();
    let free = free_disk_gb();

    if qemu.is_none() {
        warnings.push("QEMU is not installed. Install QEMU for Windows, then restart $udo-N0tepad.".into());
    }
    if qemu.is_some() && !whpx_available {
        warnings.push("This QEMU build does not list WHPX. VMs will use slower TCG emulation.".into());
    }
    if qemu.is_some() && firmware_code.is_none() {
        warnings.push("UEFI firmware was not found next to QEMU. The VM will try SeaBIOS.".into());
    }
    if !image_ready {
        warnings.push("The Debian guest image is missing. Use $udo image to download it.".into());
    }
    if free < 8.0 {
        warnings.push("Less than 8 GB free on C:. VM disks need more space.".into());
    }
    if !hypervisor_present {
        warnings.push(
            "Windows did not report a running hypervisor. Enable Windows Hypervisor Platform and reboot for WHPX acceleration.".into(),
        );
    }

    let accel = if whpx_available && hypervisor_present {
        "whpx".into()
    } else if qemu.is_some() {
        "tcg".into()
    } else {
        "none".into()
    };

    HostStatus {
        qemu_path: qemu.map(|p| p.display().to_string()),
        qemu_img_path: qemu_img.map(|p| p.display().to_string()),
        qemu_version: find_qemu().and_then(|p| qemu_version(&p)),
        firmware_code: firmware_code.map(|p| p.display().to_string()),
        firmware_vars: firmware_vars.map(|p| p.display().to_string()),
        accel,
        whpx_available,
        hypervisor_present,
        free_disk_gb: free,
        image_ready,
        image_path: image_path.display().to_string(),
        warnings,
    }
}
