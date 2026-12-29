use serde::Serialize;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DirEntry {
    pub name: String,
    pub path: String,
    pub is_dir: bool,
}

pub fn list_dir(root: &Path, rel: &str) -> Result<Vec<DirEntry>, String> {
    let dir = resolve(root, rel)?;
    let mut entries = Vec::new();
    for entry in fs::read_dir(&dir).map_err(|e| e.to_string())? {
        let entry = entry.map_err(|e| e.to_string())?;
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().to_string();
        if name.starts_with('.') {
            continue;
        }
        entries.push(DirEntry {
            name,
            path: rel_join(rel, &entry.file_name().to_string_lossy()),
            is_dir: path.is_dir(),
        });
    }
    entries.sort_by(|a, b| b.is_dir.cmp(&a.is_dir).then(a.name.to_lowercase().cmp(&b.name.to_lowercase())));
    Ok(entries)
}

pub fn read_text(root: &Path, rel: &str) -> Result<String, String> {
    let path = resolve(root, rel)?;
    fs::read_to_string(path).map_err(|e| e.to_string())
}

pub fn write_text(root: &Path, rel: &str, contents: &str) -> Result<(), String> {
    let path = resolve(root, rel)?;
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    fs::write(path, contents).map_err(|e| e.to_string())
}

fn resolve(root: &Path, rel: &str) -> Result<PathBuf, String> {
    let root = fs::canonicalize(root).map_err(|e| e.to_string())?;
    let mut path = root.clone();
    for part in Path::new(rel).components() {
        let std::path::Component::Normal(segment) = part else {
            return Err("path escapes workspace".into());
        };
        if segment.to_string_lossy().contains(':') {
            return Err("invalid workspace path".into());
        }
        path.push(segment);
        match fs::symlink_metadata(&path) {
            Ok(_) => {
                path = fs::canonicalize(path).map_err(|e| e.to_string())?;
                if !path.starts_with(&root) {
                    return Err("path escapes workspace".into());
                }
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => (),
            Err(e) => return Err(e.to_string()),
        }
    }
    Ok(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_paths_stay_in_the_workspace() {
        let root = std::env::current_dir().unwrap();
        let outside = root.parent().unwrap().join("outside-missing.txt");
        assert!(resolve(&root, &outside.to_string_lossy()).is_err());
        assert!(resolve(&root, "../escape").is_err());
        assert!(resolve(&root, "notes/draft..txt").is_ok());
    }
}

fn rel_join(base: &str, name: &str) -> String {
    if base.is_empty() {
        name.to_string()
    } else {
        format!("{base}/{name}")
    }
}
