//! Núcleo común: escaneo de carpetas, hashing y detección de duplicados exactos.
use rayon::prelude::*;
use serde::Serialize;
use std::collections::HashMap;
use std::fs::File;
use std::io::Read;
use std::path::Path;
use walkdir::WalkDir;

#[derive(Serialize, Clone, Debug)]
pub struct FileEntry {
    pub path: String,
    pub size: u64,
    pub modified: Option<u64>,
}

#[derive(Serialize, Debug)]
pub struct DuplicateGroup {
    pub hash: String,
    pub size: u64,
    pub files: Vec<FileEntry>,
}

#[derive(Serialize, Debug)]
pub struct ScanResult {
    pub total_files: usize,
    pub total_bytes: u64,
    pub groups: Vec<DuplicateGroup>,
    /// Bytes que se liberarían quitando todo salvo una copia por grupo.
    pub reclaimable_bytes: u64,
}

pub fn list_files(root: &Path) -> Vec<FileEntry> {
    WalkDir::new(root)
        .into_iter()
        .filter_map(Result::ok)
        .filter(|e| e.file_type().is_file())
        .filter_map(|e| {
            let md = e.metadata().ok()?;
            let modified = md
                .modified()
                .ok()
                .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                .map(|d| d.as_secs());
            Some(FileEntry {
                path: e.path().to_string_lossy().into_owned(),
                size: md.len(),
                modified,
            })
        })
        .collect()
}

pub fn hash_file(path: &str) -> std::io::Result<String> {
    let mut f = File::open(path)?;
    let mut hasher = blake3::Hasher::new();
    let mut buf = vec![0u8; 1 << 20];
    loop {
        let n = f.read(&mut buf)?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(hasher.finalize().to_hex().to_string())
}

/// Agrupa por tamaño primero (barato) y solo hashea los candidatos.
pub fn scan_duplicates(root: &Path) -> ScanResult {
    let files = list_files(root);
    let total_files = files.len();
    let total_bytes = files.iter().map(|f| f.size).sum();

    let mut by_size: HashMap<u64, Vec<FileEntry>> = HashMap::new();
    for f in files {
        if f.size > 0 {
            by_size.entry(f.size).or_default().push(f);
        }
    }
    let candidates: Vec<FileEntry> = by_size
        .into_values()
        .filter(|v| v.len() > 1)
        .flatten()
        .collect();

    let hashed: Vec<(String, FileEntry)> = candidates
        .into_par_iter()
        .filter_map(|f| hash_file(&f.path).ok().map(|h| (h, f)))
        .collect();

    let mut by_hash: HashMap<String, Vec<FileEntry>> = HashMap::new();
    for (h, f) in hashed {
        by_hash.entry(h).or_default().push(f);
    }
    let mut groups: Vec<DuplicateGroup> = by_hash
        .into_iter()
        .filter(|(_, v)| v.len() > 1)
        .map(|(hash, files)| DuplicateGroup {
            hash,
            size: files[0].size,
            files,
        })
        .collect();
    groups.sort_by_key(|g| std::cmp::Reverse(g.size * (g.files.len() as u64 - 1)));
    let reclaimable_bytes = groups.iter().map(|g| g.size * (g.files.len() as u64 - 1)).sum();

    ScanResult { total_files, total_bytes, groups, reclaimable_bytes }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn finds_exact_duplicates_only() {
        let dir = std::env::temp_dir().join("iclean_test_dups");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("sub")).unwrap();
        fs::write(dir.join("a.txt"), "hola mundo").unwrap();
        fs::write(dir.join("sub/b.txt"), "hola mundo").unwrap();
        fs::write(dir.join("c.txt"), "hola mundo!").unwrap(); // distinto tamaño
        fs::write(dir.join("d.txt"), "hola mundX").unwrap(); // mismo tamaño, distinto contenido
        let r = scan_duplicates(&dir);
        assert_eq!(r.total_files, 4);
        assert_eq!(r.groups.len(), 1);
        assert_eq!(r.groups[0].files.len(), 2);
        assert_eq!(r.reclaimable_bytes, 10);
        let _ = fs::remove_dir_all(&dir);
    }
}
