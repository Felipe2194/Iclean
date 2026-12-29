//! Biblioteca de destino: estructura de carpetas e índice global de contenido (MD5 + tamaño)
//! para que un mismo archivo —venga de iCloud, Drive o de D:\Fotos— se guarde una sola vez.
use md5::{Digest, Md5};
use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs::File;
use std::io::Read;
use std::path::{Path, PathBuf};
use walkdir::WalkDir;

pub const SOURCES: [&str; 2] = ["iCloud", "Drive"];
pub const CATEGORIES: [&str; 5] = ["Fotos", "Videos", "Documentos", "Audio", "Otros"];
const REGISTRO: &str = "_Registro";

pub fn category(name: &str) -> &'static str {
    let ext = Path::new(name)
        .extension()
        .map(|e| e.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    match ext.as_str() {
        "jpg" | "jpeg" | "png" | "heic" | "heif" | "webp" | "gif" | "bmp" | "tif" | "tiff" | "raw"
        | "dng" | "cr2" | "nef" | "arw" => "Fotos",
        "mov" | "mp4" | "m4v" | "avi" | "mkv" | "3gp" | "wmv" => "Videos",
        "pdf" | "doc" | "docx" | "xls" | "xlsx" | "ppt" | "pptx" | "txt" | "odt" | "csv" | "rtf"
        | "pages" | "numbers" | "key" => "Documentos",
        "mp3" | "m4a" | "wav" | "aac" | "flac" | "ogg" => "Audio",
        _ => "Otros",
    }
}

/// Crea `root/{iCloud,Drive}/{Fotos,Videos,...}`, `root/_Duplicados` y `root/_Registro`.
pub fn ensure_structure(root: &Path) -> std::io::Result<Vec<PathBuf>> {
    let mut made = vec![];
    for s in SOURCES {
        for c in CATEGORIES {
            let p = root.join(s).join(c);
            std::fs::create_dir_all(&p)?;
            made.push(p);
        }
    }
    for extra in ["_Duplicados", REGISTRO] {
        let p = root.join(extra);
        std::fs::create_dir_all(&p)?;
        made.push(p);
    }
    Ok(made)
}

pub fn dest_dir(root: &Path, source: &str, file_name: &str) -> PathBuf {
    root.join(source).join(category(file_name))
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct FileRec {
    pub md5: String,
    pub size: u64,
    pub mtime: u64,
}

#[derive(Serialize, Deserialize, Default)]
pub struct Index {
    /// ruta -> huella
    pub files: HashMap<String, FileRec>,
    #[serde(skip)]
    by_hash: HashMap<(String, u64), String>,
}

#[derive(Serialize, Default, Debug)]
pub struct IndexStats {
    pub files: usize,
    pub newly_hashed: usize,
    pub duplicate_files: usize,
    pub duplicate_bytes: u64,
}

pub fn md5_file(path: &Path) -> std::io::Result<String> {
    let mut f = File::open(path)?;
    let mut h = Md5::new();
    let mut buf = vec![0u8; 1 << 20];
    loop {
        let n = f.read(&mut buf)?;
        if n == 0 {
            break;
        }
        h.update(&buf[..n]);
    }
    Ok(h.finalize().iter().map(|b| format!("{b:02x}")).collect())
}

fn mtime(md: &std::fs::Metadata) -> u64 {
    md.modified()
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

impl Index {
    fn path(root: &Path) -> PathBuf {
        root.join(REGISTRO).join("index.json")
    }

    pub fn load(root: &Path) -> Index {
        let mut idx: Index = std::fs::read_to_string(Self::path(root))
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default();
        idx.rebuild();
        idx
    }

    pub fn save(&self, root: &Path) -> Result<(), String> {
        std::fs::create_dir_all(root.join(REGISTRO)).map_err(|e| e.to_string())?;
        let tmp = Self::path(root).with_extension("tmp");
        std::fs::write(&tmp, serde_json::to_vec(self).map_err(|e| e.to_string())?)
            .map_err(|e| e.to_string())?;
        std::fs::rename(tmp, Self::path(root)).map_err(|e| e.to_string())
    }

    fn rebuild(&mut self) {
        self.by_hash = self
            .files
            .iter()
            .map(|(p, r)| ((r.md5.clone(), r.size), p.clone()))
            .collect();
    }

    /// Ruta ya existente con el mismo contenido (se comprueba que el archivo siga ahí).
    pub fn find(&self, md5: &str, size: u64) -> Option<&String> {
        let p = self.by_hash.get(&(md5.to_lowercase(), size))?;
        let ok = std::fs::metadata(p).map(|m| m.len() == size).unwrap_or(false);
        ok.then_some(p)
    }

    pub fn insert(&mut self, path: &Path, md5: &str, size: u64) {
        let p = path.to_string_lossy().into_owned();
        let md5 = md5.to_lowercase();
        self.by_hash.entry((md5.clone(), size)).or_insert_with(|| p.clone());
        self.files.insert(p, FileRec { md5, size, mtime: 0 });
    }

    /// Indexa (incrementalmente) todas las carpetas dadas. Solo lee, no modifica archivos.
    pub fn scan(&mut self, roots: &[PathBuf]) -> IndexStats {
        let mut todo: Vec<(String, u64, u64)> = vec![];
        let mut seen = 0usize;
        for r in roots {
            for e in WalkDir::new(r).into_iter().filter_map(Result::ok) {
                if !e.file_type().is_file() {
                    continue;
                }
                let name = e.file_name().to_string_lossy();
                if name.ends_with(".iclean-part") || name.eq_ignore_ascii_case("desktop.ini") {
                    continue;
                }
                let Ok(md) = e.metadata() else { continue };
                seen += 1;
                let p = e.path().to_string_lossy().into_owned();
                let (size, mt) = (md.len(), mtime(&md));
                if self.files.get(&p).map(|r| r.size == size && r.mtime == mt) != Some(true) {
                    todo.push((p, size, mt));
                }
            }
        }
        let hashed: Vec<(String, FileRec)> = todo
            .into_par_iter()
            .filter_map(|(p, size, mt)| {
                md5_file(Path::new(&p)).ok().map(|md5| (p, FileRec { md5, size, mtime: mt }))
            })
            .collect();
        let newly_hashed = hashed.len();
        self.files.extend(hashed);
        self.rebuild();

        let mut groups: HashMap<(&str, u64), usize> = HashMap::new();
        for r in self.files.values() {
            *groups.entry((r.md5.as_str(), r.size)).or_default() += 1;
        }
        let (mut duplicate_files, mut duplicate_bytes) = (0, 0);
        for ((_, size), n) in groups {
            if n > 1 {
                duplicate_files += n - 1;
                duplicate_bytes += size * (n as u64 - 1);
            }
        }
        IndexStats { files: seen, newly_hashed, duplicate_files, duplicate_bytes }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classifies_by_extension() {
        assert_eq!(category("IMG_1.HEIC"), "Fotos");
        assert_eq!(category("a.MOV"), "Videos");
        assert_eq!(category("x.pdf"), "Documentos");
        assert_eq!(category("zzz.bin"), "Otros");
    }

    #[test]
    fn creates_structure_and_dedups_across_sources() {
        let root = std::env::temp_dir().join("iclean_lib_test");
        let _ = std::fs::remove_dir_all(&root);
        ensure_structure(&root).unwrap();
        assert!(root.join("iCloud/Fotos").is_dir() && root.join("Drive/Documentos").is_dir());
        assert!(root.join("_Duplicados").is_dir() && root.join("_Registro").is_dir());

        let a = root.join("iCloud/Fotos/a.jpg");
        std::fs::write(&a, "misma foto").unwrap();
        let mut idx = Index::default();
        let stats = idx.scan(&[root.clone()]);
        assert_eq!(stats.files, 1);
        let h = md5_file(&a).unwrap();
        // La "misma foto" llegando desde Drive ya existe
        assert_eq!(idx.find(&h, 10).map(PathBuf::from), Some(a.clone()));
        // Otro contenido no coincide
        assert!(idx.find("0000", 10).is_none());
        idx.save(&root).unwrap();
        assert_eq!(Index::load(&root).files.len(), 1);
        let _ = std::fs::remove_dir_all(&root);
    }
}
