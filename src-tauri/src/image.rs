use crate::host::{golden_image_path, images_dir};
use sha2::{Digest, Sha512};
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::Path;

const IMAGE_URL: &str =
    "https://cloud.debian.org/images/cloud/trixie/latest/debian-13-nocloud-amd64.qcow2";
const IMAGE_SHA512: &str = "614fad3eb62fa8863cff30e27dd5728e61a815f07d31e1c369da9afa00f5109ce5cfbb156a62136872f488d6e1537be4939213af180664154528173596a4437a";

pub fn ensure_image() -> Result<String, String> {
    fs::create_dir_all(images_dir()).map_err(|e| e.to_string())?;
    let dest = golden_image_path();
    if dest.exists() {
        verify_sha512(&dest)?;
        return Ok(dest.display().to_string());
    }
    download_image(&dest)?;
    verify_sha512(&dest)?;
    Ok(dest.display().to_string())
}

fn download_image(dest: &Path) -> Result<(), String> {
    let tmp = dest.with_extension("qcow2.part");
    let mut last_err = String::from("image download failed");
    for _ in 0..4 {
        match reqwest::blocking::get(IMAGE_URL) {
            Ok(mut response) => {
                if !response.status().is_success() {
                    last_err = format!("image download failed: HTTP {}", response.status());
                    continue;
                }
                let mut file = File::create(&tmp).map_err(|e| e.to_string())?;
                match response.copy_to(&mut file) {
                    Ok(_) => {
                        file.flush().map_err(|e| e.to_string())?;
                        fs::rename(&tmp, dest).map_err(|e| e.to_string())?;
                        return Ok(());
                    }
                    Err(err) => last_err = format!("image download write failed: {err}"),
                }
            }
            Err(err) => last_err = err.to_string(),
        }
    }
    Err(last_err)
}

fn verify_sha512(path: &Path) -> Result<(), String> {
    let mut file = File::open(path).map_err(|e| e.to_string())?;
    let mut hasher = Sha512::new();
    let mut buf = [0u8; 1024 * 64];
    loop {
        let n = file.read(&mut buf).map_err(|e| e.to_string())?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    let digest = hex::encode(hasher.finalize());
    if digest != IMAGE_SHA512 {
        return Err("Debian guest image checksum mismatch".into());
    }
    Ok(())
}
