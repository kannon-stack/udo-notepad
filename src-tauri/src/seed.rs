use std::fs;
use std::path::Path;

const SECTOR: usize = 2048;

pub fn write_nocloud_iso(path: &Path, hostname: &str) -> Result<(), String> {
    let meta = format!(
        "instance-id: udo-{hostname}\nlocal-hostname: {hostname}\n"
    );
    let user = user_data(hostname);
    let image = build_iso(&[
        ("meta-data", meta.as_bytes()),
        ("user-data", user.as_bytes()),
    ])?;
    fs::write(path, image).map_err(|e| e.to_string())
}

fn user_data(hostname: &str) -> String {
    format!(
        r#"#cloud-config
hostname: {hostname}
fqdn: {hostname}
manage_etc_hosts: true
ssh_pwauth: false
disable_root: false
packages:
  - openssh-server
  - sudo
runcmd:
  - [ sh, -c, "mkdir -p /etc/udo-notepad && printf '%s\n' '$udo-N0tepad guest' 'Debian nocloud serial ttyS0' > /etc/udo-notepad/release" ]
  - [ sh, -c, "systemctl enable --now ssh || systemctl enable --now sshd || true" ]
  - [ sh, -c, "systemctl enable --now serial-getty@ttyS0 || true" ]
  - [ sh, -c, "growpart /dev/vda 1 || true; resize2fs /dev/vda1 || true" ]
final_message: "$udo-N0tepad guest {hostname} ready"
"#
    )
}

fn build_iso(files: &[(&str, &[u8])]) -> Result<Vec<u8>, String> {
    let mut file_lbas = Vec::new();
    let mut next_lba = 21u32;
    for (_, data) in files {
        file_lbas.push(next_lba);
        next_lba += sectors_for(data.len()) as u32;
    }
    let total_sectors = next_lba as usize;
    let mut image = vec![0u8; total_sectors * SECTOR];

    write_pvd(&mut image, total_sectors as u32);
    write_vdst(&mut image);
    write_path_table(&mut image, false);
    write_path_table(&mut image, true);
    write_root_dir(&mut image, files, &file_lbas);

    for (i, (_, data)) in files.iter().enumerate() {
        let offset = file_lbas[i] as usize * SECTOR;
        image[offset..offset + data.len()].copy_from_slice(data);
    }
    Ok(image)
}

fn sectors_for(len: usize) -> usize {
    len.div_ceil(SECTOR).max(1)
}

fn write_pvd(image: &mut [u8], total_sectors: u32) {
    let pvd = &mut image[16 * SECTOR..17 * SECTOR];
    pvd[0] = 1;
    pvd[1..6].copy_from_slice(b"CD001");
    pvd[6] = 1;
    pad_both(pvd, 8, 32, b"UDO-N0TEPAD");
    pad_both(pvd, 40, 32, b"CIDATA");
    both_endian_u32(pvd, 80, total_sectors);
    both_endian_u16(pvd, 120, 1);
    both_endian_u16(pvd, 124, 1);
    both_endian_u16(pvd, 128, SECTOR as u16);
    both_endian_u32(pvd, 132, 10);
    pvd[140..144].copy_from_slice(&18u32.to_le_bytes());
    pvd[148..152].copy_from_slice(&19u32.to_be_bytes());
    write_dir_record(&mut pvd[156..190], 20, SECTOR as u32, true, &[0], true);
    pad_both(pvd, 190, 128, b"");
    pad_both(pvd, 318, 128, b"");
    pad_both(pvd, 446, 128, b"UDO-N0TEPAD");
    pad_both(pvd, 574, 128, b"");
    pad_both(pvd, 702, 128, b"");
    pad_both(pvd, 813, 17, b"2026122900000000");
    pvd[830] = 0;
    pvd[881] = 1;
}

fn write_vdst(image: &mut [u8]) {
    let rec = &mut image[17 * SECTOR..18 * SECTOR];
    rec[0] = 255;
    rec[1..6].copy_from_slice(b"CD001");
    rec[6] = 1;
}

fn write_path_table(image: &mut [u8], msb: bool) {
    let lba = if msb { 19 } else { 18 };
    let table = &mut image[lba * SECTOR..(lba + 1) * SECTOR];
    table[0] = 1;
    table[1] = 0;
    if msb {
        table[2..6].copy_from_slice(&20u32.to_be_bytes());
        table[6..8].copy_from_slice(&1u16.to_be_bytes());
    } else {
        table[2..6].copy_from_slice(&20u32.to_le_bytes());
        table[6..8].copy_from_slice(&1u16.to_le_bytes());
    }
    table[8] = 0;
}

fn write_root_dir(image: &mut [u8], files: &[(&str, &[u8])], lbas: &[u32]) {
    let dir = &mut image[20 * SECTOR..21 * SECTOR];
    let mut offset = 0usize;
    offset += write_root_self_record(&mut dir[offset..], &[0], true);
    offset += write_root_self_record(&mut dir[offset..], &[1], false);
    for (i, (name, data)) in files.iter().enumerate() {
        let ident = iso_ident(name);
        let rec_start = offset;
        let _ = write_dir_record(
            &mut dir[offset..],
            lbas[i],
            data.len() as u32,
            false,
            ident.as_bytes(),
            false,
        );
        let nm = rock_ridge_nm(name);
        let su_start = rec_start + 33 + ident.len() + (if ident.len() % 2 == 0 { 1 } else { 0 });
        dir[su_start..su_start + nm.len()].copy_from_slice(&nm);
        dir[rec_start] = (dir_record_len(ident.len(), false) + nm.len()) as u8;
        offset = rec_start + dir[rec_start] as usize;
    }
}

fn iso_ident(name: &str) -> String {
    format!("{};1", name.replace('-', "_").to_ascii_uppercase())
}

fn dir_record_len(ident_len: usize, is_dir_self: bool) -> usize {
    let base = 33 + ident_len + if ident_len % 2 == 0 { 1 } else { 0 };
    if is_dir_self {
        34
    } else {
        base
    }
}

fn write_root_self_record(dest: &mut [u8], ident: &[u8], with_sp: bool) -> usize {
    let mut len = write_dir_record(dest, 20, SECTOR as u32, true, ident, true);
    if with_sp {
        dest[len..len + 7].copy_from_slice(&[b'S', b'P', 7, 1, 0xBE, 0xEF, 0]);
        len += 7;
        dest[0] = len as u8;
    }
    len
}

fn write_dir_record(
    dest: &mut [u8],
    lba: u32,
    size: u32,
    is_dir: bool,
    ident: &[u8],
    self_record: bool,
) -> usize {
    let ident_len = if self_record { 1 } else { ident.len() };
    let mut len = 33 + ident_len;
    if ident_len % 2 == 0 {
        len += 1;
    }
    dest[2..6].copy_from_slice(&lba.to_le_bytes());
    dest[6..10].copy_from_slice(&lba.to_be_bytes());
    dest[10..14].copy_from_slice(&size.to_le_bytes());
    dest[14..18].copy_from_slice(&size.to_be_bytes());
    dest[18..25].copy_from_slice(&[0x7E, 12, 29, 0, 0, 0, 0]);
    dest[25] = if is_dir { 0x02 } else { 0x00 };
    dest[28..30].copy_from_slice(&1u16.to_le_bytes());
    dest[30..32].copy_from_slice(&1u16.to_be_bytes());
    dest[32] = ident_len as u8;
    dest[33..33 + ident_len].copy_from_slice(ident);
    if !self_record {
        let nm = rock_ridge_nm(std::str::from_utf8(ident).unwrap_or("file"));
        let _ = nm;
    }
    dest[0] = len as u8;
    len
}

fn rock_ridge_nm(name: &str) -> Vec<u8> {
    let mut entry = Vec::with_capacity(5 + name.len());
    entry.extend_from_slice(b"NM");
    entry.push((5 + name.len()) as u8);
    entry.push(1);
    entry.push(0);
    entry.extend_from_slice(name.as_bytes());
    entry
}

fn pad_both(buf: &mut [u8], offset: usize, len: usize, value: &[u8]) {
    for i in 0..len {
        buf[offset + i] = b' ';
    }
    let copy = value.len().min(len);
    buf[offset..offset + copy].copy_from_slice(&value[..copy]);
}

fn both_endian_u16(buf: &mut [u8], offset: usize, value: u16) {
    buf[offset..offset + 2].copy_from_slice(&value.to_le_bytes());
    buf[offset + 2..offset + 4].copy_from_slice(&value.to_be_bytes());
}

fn both_endian_u32(buf: &mut [u8], offset: usize, value: u32) {
    buf[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
    buf[offset + 4..offset + 8].copy_from_slice(&value.to_be_bytes());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn seed_never_sets_a_shared_password() {
        let data = user_data("test");
        assert!(!data.contains("passwd:") && !data.contains("NOPASSWD"));
        assert!(!data.contains("ssh_pwauth: true"));
    }

    #[test]
    fn nocloud_iso_has_cidata_label() {
        let iso = build_iso(&[
            ("meta-data", b"instance-id: test\n"),
            ("user-data", b"#cloud-config\nhostname: test\n"),
        ])
        .unwrap();
        assert_eq!(&iso[16 * SECTOR + 1..16 * SECTOR + 6], b"CD001");
        let label = String::from_utf8_lossy(&iso[16 * SECTOR + 40..16 * SECTOR + 72]);
        assert!(label.starts_with("CIDATA"));
        assert!(iso.windows(9).any(|w| w == b"user-data"));
        assert!(iso.windows(9).any(|w| w == b"meta-data"));
        let path = std::env::temp_dir().join("udo-seed-test.iso");
        write_nocloud_iso(&path, "work").unwrap();
        assert!(path.exists());
    }
}
