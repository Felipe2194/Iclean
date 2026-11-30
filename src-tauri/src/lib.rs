pub mod core;
pub mod drive;
pub mod library;

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use tauri::{Emitter, Manager};
use tauri_plugin_opener::OpenerExt;

#[derive(Default)]
struct AppState {
    /// (raíz de la biblioteca, índice global de contenido)
    lib: Mutex<Option<(PathBuf, library::Index)>>,
    cancel: AtomicBool,
}

#[tauri::command]
async fn scan_folder(path: String) -> Result<core::ScanResult, String> {
    let p = PathBuf::from(&path);
    if !p.is_dir() {
        return Err(format!("No es una carpeta: {path}"));
    }
    tauri::async_runtime::spawn_blocking(move || core::scan_duplicates(&p))
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn drive_status() -> bool {
    drive::is_logged_in()
}

#[tauri::command]
async fn drive_login(app: tauri::AppHandle) -> Result<(), String> {
    drive::login(|url| {
        app.opener()
            .open_url(url, None::<&str>)
            .map_err(|e| e.to_string())
    })
    .await
}

#[tauri::command]
async fn drive_scan() -> Result<drive::DriveScan, String> {
    drive::scan().await
}

#[tauri::command]
async fn drive_thumbnail(url: String) -> Result<String, String> {
    drive::thumbnail(&url).await
}

#[derive(serde::Serialize)]
struct ArchiveResult {
    /// "guardado" | "ya_existia"
    status: String,
    path: String,
}

/// Crea la estructura de carpetas y carga el índice de la biblioteca.
#[tauri::command]
fn library_init(state: tauri::State<AppState>, root: String) -> Result<Vec<String>, String> {
    let root = PathBuf::from(root);
    let made = library::ensure_structure(&root).map_err(|e| e.to_string())?;
    *state.lib.lock().unwrap() = Some((root.clone(), library::Index::load(&root)));
    Ok(made.iter().map(|p| p.to_string_lossy().into_owned()).collect())
}

/// Indexa la biblioteca y las carpetas extra (p. ej. D:\Fotos) para detectar coincidencias. Solo lectura.
#[tauri::command]
async fn library_index(
    state: tauri::State<'_, AppState>,
    extra_roots: Vec<String>,
) -> Result<library::IndexStats, String> {
    let (root, mut idx) = state
        .lib
        .lock()
        .unwrap()
        .take()
        .ok_or("Primero inicializa la biblioteca")?;
    let mut roots = vec![root.clone()];
    roots.extend(extra_roots.into_iter().map(PathBuf::from));
    let (stats, idx, root) = tauri::async_runtime::spawn_blocking(move || {
        let s = idx.scan(&roots);
        let _ = idx.save(&root);
        (s, idx, root)
    })
    .await
    .map_err(|e| e.to_string())?;
    *state.lib.lock().unwrap() = Some((root, idx));
    Ok(stats)
}

/// Guarda un archivo de Drive en la biblioteca SOLO si su contenido no existe ya
/// (en iCloud, Drive o D:\Fotos). Si ya existía, no descarga nada.
/// `trash_after` manda el original a la papelera de Drive tras comprobar que hay copia local.
#[tauri::command]
async fn drive_archive(
    state: tauri::State<'_, AppState>,
    id: String,
    md5: String,
    size: u64,
    name: String,
    trash_after: bool,
) -> Result<ArchiveResult, String> {
    let (root, existing) = {
        let g = state.lib.lock().unwrap();
        let (root, idx) = g.as_ref().ok_or("Primero inicializa la biblioteca")?;
        (root.clone(), idx.find(&md5, size).cloned())
    };
    let result = if let Some(path) = existing {
        ArchiveResult { status: "ya_existia".into(), path }
    } else {
        let dir = library::dest_dir(&root, "Drive", &name);
        let p = drive::download_verified(&id, &md5, &name, &dir).await?;
        if let Some((r, idx)) = state.lib.lock().unwrap().as_mut() {
            idx.insert(&p, &md5, size);
            let _ = idx.save(r);
        }
        ArchiveResult { status: "guardado".into(), path: p.to_string_lossy().into_owned() }
    };
    if trash_after {
        drive::trash(&id).await?;
    }
    Ok(result)
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct LocalMatch {
    file: drive::DriveFile,
    local_path: String,
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct CompareReport {
    in_local_count: usize,
    in_local_bytes: u64,
    missing_count: usize,
    missing_bytes: u64,
    no_hash_count: usize,
    /// Ya guardados en el PC (mismo MD5 y tamaño): se pueden quitar de Drive sin descargar.
    in_local: Vec<LocalMatch>,
    /// Solo existen en Drive: hay que guardarlos antes de borrar.
    missing: Vec<drive::DriveFile>,
}

/// Informe de SOLO LECTURA: compara cada archivo de Drive con el índice local. No descarga ni borra.
#[tauri::command]
async fn drive_vs_local(state: tauri::State<'_, AppState>) -> Result<CompareReport, String> {
    let all = drive::list_all().await?;
    let g = state.lib.lock().unwrap();
    let (_, idx) = g.as_ref().ok_or("Primero inicializa la biblioteca")?;
    let (mut in_local, mut missing, mut no_hash_count) = (vec![], vec![], 0usize);
    for f in all {
        let Some(md5) = f.md5_checksum.clone() else {
            no_hash_count += 1;
            continue;
        };
        match idx.find(&md5, f.bytes()) {
            Some(p) => in_local.push(LocalMatch { local_path: p.clone(), file: f }),
            None => missing.push(f),
        }
    }
    let in_local_bytes = in_local.iter().map(|m| m.file.bytes()).sum();
    let missing_bytes = missing.iter().map(|f| f.bytes()).sum();
    let (in_local_count, missing_count) = (in_local.len(), missing.len());
    in_local.sort_by_key(|m| std::cmp::Reverse(m.file.bytes()));
    missing.sort_by_key(|f| std::cmp::Reverse(f.bytes()));
    in_local.truncate(200);
    missing.truncate(200);
    Ok(CompareReport {
        in_local_count,
        in_local_bytes,
        missing_count,
        missing_bytes,
        no_hash_count,
        in_local,
        missing,
    })
}

#[derive(serde::Serialize, Clone)]
#[serde(rename_all = "camelCase")]
struct Progress {
    done: usize,
    total: usize,
    skipped: usize,
    errors: usize,
    bytes_done: u64,
    bytes_total: u64,
    current: String,
    finished: bool,
    /// Solo en la exportación de docs de Google: tipos que Drive no deja exportar.
    unsupported: usize,
}

/// Escribe (o borra, si no hubo errores) un registro de errores en `_Registro`.
fn write_errors(root: &Path, file: &str, errs: &[String]) {
    let p = root.join("_Registro").join(file);
    if errs.is_empty() {
        // Una corrida limpia no debe dejar a la vista los errores de una anterior.
        let _ = std::fs::remove_file(&p);
    } else {
        let _ = std::fs::write(&p, errs.join("\n"));
    }
}

#[tauri::command]
fn drive_backup_cancel(state: tauri::State<AppState>) {
    state.cancel.store(true, Ordering::SeqCst);
}

/// Respalda TODO Drive (archivos con hash) en la biblioteca. Verifica MD5, salta lo ya guardado,
/// reanudable (volver a lanzarlo continua). NO borra nada de Drive.
#[tauri::command]
async fn drive_backup_all(app: tauri::AppHandle) -> Result<Progress, String> {
    let state = app.state::<AppState>();
    state.cancel.store(false, Ordering::SeqCst);
    // Reindexar la carpeta Drive con el contenido REAL del disco antes de decidir qué falta.
    let (root0, mut idx0) = state
        .lib
        .lock()
        .unwrap()
        .take()
        .ok_or("Primero inicializa la biblioteca")?;
    let (idx0, root0) = tauri::async_runtime::spawn_blocking(move || {
        idx0.scan(&[root0.join("Drive")]);
        let _ = idx0.save(&root0);
        (idx0, root0)
    })
    .await
    .map_err(|e| e.to_string())?;
    *state.lib.lock().unwrap() = Some((root0, idx0));
    let all = drive::list_all().await?;
    let mut skipped = 0usize;
    let (root, todo) = {
        let g = state.lib.lock().unwrap();
        let (root, idx) = g.as_ref().ok_or("Primero inicializa la biblioteca")?;
        let mut todo = vec![];
        for f in all {
            let Some(md5) = f.md5_checksum.clone() else { continue };
            if idx.find(&md5, f.bytes()).is_some() {
                skipped += 1;
            } else {
                todo.push(f);
            }
        }
        (root.clone(), todo)
    };
    let total = todo.len();
    let bytes_total: u64 = todo.iter().map(|f| f.bytes()).sum();
    let done = Arc::new(AtomicUsize::new(0));
    let errors = Arc::new(AtomicUsize::new(0));
    let bytes_done = Arc::new(AtomicU64::new(0));
    let err_log = Arc::new(Mutex::new(Vec::<String>::new()));
    let sem = Arc::new(tokio::sync::Semaphore::new(4));
    let mut set = tokio::task::JoinSet::new();
    let snapshot = |cur: &str, fin: bool, d: &AtomicUsize, e: &AtomicUsize, b: &AtomicU64| Progress {
        done: d.load(Ordering::SeqCst),
        total,
        skipped,
        errors: e.load(Ordering::SeqCst),
        bytes_done: b.load(Ordering::SeqCst),
        bytes_total,
        current: cur.to_string(),
        finished: fin,
        unsupported: 0,
    };
    for f in todo {
        let permit = sem.clone().acquire_owned().await.map_err(|e| e.to_string())?;
        if app.state::<AppState>().cancel.load(Ordering::SeqCst) {
            break;
        }
        let (app2, root, done, errors, bytes_done, err_log) =
            (app.clone(), root.clone(), done.clone(), errors.clone(), bytes_done.clone(), err_log.clone());
        set.spawn(async move {
            let _p = permit;
            let md5 = f.md5_checksum.clone().unwrap_or_default();
            let dir = library::dest_dir(&root, "Drive", &f.name);
            match drive::download_verified(&f.id, &md5, &f.name, &dir).await {
                Ok(p) => {
                    let st = app2.state::<AppState>();
                    let n = done.fetch_add(1, Ordering::SeqCst) + 1;
                    bytes_done.fetch_add(f.bytes(), Ordering::SeqCst);
                    if let Some((r, idx)) = st.lib.lock().unwrap().as_mut() {
                        idx.insert(&p, &md5, f.bytes());
                        if n % 100 == 0 {
                            let _ = idx.save(r);
                        }
                    }
                }
                Err(e) => {
                    errors.fetch_add(1, Ordering::SeqCst);
                    err_log.lock().unwrap().push(format!("{} ({}): {e}", f.name, f.id));
                }
            }
            let _ = app2.emit(
                "backup-progress",
                Progress {
                    done: done.load(Ordering::SeqCst),
                    total,
                    skipped,
                    errors: errors.load(Ordering::SeqCst),
                    bytes_done: bytes_done.load(Ordering::SeqCst),
                    bytes_total,
                    current: f.name.clone(),
                    finished: false,
                    unsupported: 0,
                },
            );
        });
    }
    while set.join_next().await.is_some() {}
    if let Some((r, idx)) = state.lib.lock().unwrap().as_ref() {
        let _ = idx.save(r);
    }
    let errs = err_log.lock().unwrap().clone();
    write_errors(&root, "backup_errors.txt", &errs);
    let last = snapshot("", true, &done, &errors, &bytes_done);
    let _ = app.emit("backup-progress", last.clone());
    Ok(last)
}

#[derive(serde::Serialize, serde::Deserialize, Clone)]
struct ExportRec {
    modified_time: String,
    path: String,
}

fn save_exports(root: &Path, m: &HashMap<String, ExportRec>) {
    let p = root.join("_Registro").join("exports.json");
    let tmp = p.with_extension("tmp");
    if std::fs::write(&tmp, serde_json::to_vec(m).unwrap_or_default()).is_ok() {
        let _ = std::fs::rename(tmp, p);
    }
}

/// Exporta los documentos nativos de Google (Docs/Sheets/Slides/Dibujos) a Office/PDF en
/// `Drive/Documentos/Google`. No tienen hash, así que se lleva un registro por id + fecha de
/// modificación: reanudable, y un documento editado se vuelve a exportar. NO borra nada de Drive.
#[tauri::command]
async fn drive_export_docs(app: tauri::AppHandle) -> Result<Progress, String> {
    let state = app.state::<AppState>();
    state.cancel.store(false, Ordering::SeqCst);
    let root = state
        .lib
        .lock()
        .unwrap()
        .as_ref()
        .map(|(r, _)| r.clone())
        .ok_or("Primero inicializa la biblioteca")?;
    let all = drive::list_all().await?;
    let manifest: HashMap<String, ExportRec> =
        std::fs::read_to_string(root.join("_Registro").join("exports.json"))
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default();
    let (mut todo, mut skipped, mut unsupported) = (vec![], 0usize, 0usize);
    for f in all {
        if f.md5_checksum.is_some() {
            continue;
        }
        let Some((mime, ext)) = drive::export_format(&f.mime_type) else {
            unsupported += 1;
            continue;
        };
        let prev = manifest.get(&f.id).cloned();
        if let Some(p) = &prev {
            if Some(&p.modified_time) == f.modified_time.as_ref() && Path::new(&p.path).is_file() {
                skipped += 1;
                continue;
            }
        }
        todo.push((f, mime, ext, prev.map(|p| PathBuf::from(p.path))));
    }
    let total = todo.len();
    let dir = root.join("Drive").join("Documentos").join("Google");
    let manifest = Arc::new(Mutex::new(manifest));
    let done = Arc::new(AtomicUsize::new(0));
    let errors = Arc::new(AtomicUsize::new(0));
    let err_log = Arc::new(Mutex::new(Vec::<String>::new()));
    let sem = Arc::new(tokio::sync::Semaphore::new(4));
    let mut set = tokio::task::JoinSet::new();
    for (f, mime, ext, prev) in todo {
        let permit = sem.clone().acquire_owned().await.map_err(|e| e.to_string())?;
        if state.cancel.load(Ordering::SeqCst) {
            break;
        }
        let (app2, root, dir, manifest, done, errors, err_log) = (
            app.clone(),
            root.clone(),
            dir.clone(),
            manifest.clone(),
            done.clone(),
            errors.clone(),
            err_log.clone(),
        );
        set.spawn(async move {
            let _p = permit;
            match drive::export_native(&f.id, &f.name, mime, ext, &dir, prev.as_deref()).await {
                Ok(p) => {
                    let n = done.fetch_add(1, Ordering::SeqCst) + 1;
                    let mut m = manifest.lock().unwrap();
                    m.insert(
                        f.id.clone(),
                        ExportRec {
                            modified_time: f.modified_time.clone().unwrap_or_default(),
                            path: p.to_string_lossy().into_owned(),
                        },
                    );
                    if n % 50 == 0 {
                        save_exports(&root, &m);
                    }
                }
                Err(e) => {
                    errors.fetch_add(1, Ordering::SeqCst);
                    err_log.lock().unwrap().push(format!("{} ({}): {e}", f.name, f.id));
                }
            }
            let _ = app2.emit(
                "backup-progress",
                Progress {
                    done: done.load(Ordering::SeqCst),
                    total,
                    skipped,
                    errors: errors.load(Ordering::SeqCst),
                    bytes_done: 0,
                    bytes_total: 0,
                    current: f.name.clone(),
                    finished: false,
                    unsupported,
                },
            );
        });
    }
    while set.join_next().await.is_some() {}
    save_exports(&root, &manifest.lock().unwrap());
    write_errors(&root, "export_errors.txt", &err_log.lock().unwrap());
    let last = Progress {
        done: done.load(Ordering::SeqCst),
        total,
        skipped,
        errors: errors.load(Ordering::SeqCst),
        bytes_done: 0,
        bytes_total: 0,
        current: String::new(),
        finished: true,
        unsupported,
    };
    let _ = app.emit("backup-progress", last.clone());
    Ok(last)
}

/// Manda a la papelera de Drive todo archivo propio cuyo contenido ya está en el PC.
/// Antes de tocar cada uno vuelve a calcular el MD5 de la copia local (no se fía del índice).
/// Papelera = recuperable ~30 días. Deja constancia en `_Registro/trash_log.txt`.
#[tauri::command]
async fn drive_trash_backed_up(app: tauri::AppHandle) -> Result<Progress, String> {
    let state = app.state::<AppState>();
    state.cancel.store(false, Ordering::SeqCst);
    let all = drive::list_all().await?;
    let mut skipped = 0usize;
    let (root, todo) = {
        let g = state.lib.lock().unwrap();
        let (root, idx) = g.as_ref().ok_or("Primero inicializa la biblioteca")?;
        let mut todo = vec![];
        for f in all {
            let Some(md5) = f.md5_checksum.clone() else { continue };
            if f.owned_by_me == Some(false) {
                continue;
            }
            match idx.find(&md5, f.bytes()) {
                Some(p) => todo.push((f, md5, p.clone())),
                None => skipped += 1,
            }
        }
        (root.clone(), todo)
    };
    let total = todo.len();
    let bytes_total: u64 = todo.iter().map(|(f, _, _)| f.bytes()).sum();
    let done = Arc::new(AtomicUsize::new(0));
    let errors = Arc::new(AtomicUsize::new(0));
    let bytes_done = Arc::new(AtomicU64::new(0));
    let err_log = Arc::new(Mutex::new(Vec::<String>::new()));
    let ok_log = Arc::new(Mutex::new(Vec::<String>::new()));
    let sem = Arc::new(tokio::sync::Semaphore::new(4));
    let mut set = tokio::task::JoinSet::new();
    for (f, md5, local) in todo {
        let permit = sem.clone().acquire_owned().await.map_err(|e| e.to_string())?;
        if state.cancel.load(Ordering::SeqCst) {
            break;
        }
        let (app2, done, errors, bytes_done, err_log, ok_log) = (
            app.clone(),
            done.clone(),
            errors.clone(),
            bytes_done.clone(),
            err_log.clone(),
            ok_log.clone(),
        );
        set.spawn(async move {
            let _p = permit;
            let (local2, md5b) = (local.clone(), md5.clone());
            let same = tauri::async_runtime::spawn_blocking(move || {
                library::md5_file(Path::new(&local2))
                    .map(|h| h.eq_ignore_ascii_case(&md5b))
                    .unwrap_or(false)
            })
            .await
            .unwrap_or(false);
            let res = if same {
                drive::trash(&f.id).await
            } else {
                Err("la copia local ya no coincide (MD5); no se tocó Drive".to_string())
            };
            match res {
                Ok(()) => {
                    done.fetch_add(1, Ordering::SeqCst);
                    bytes_done.fetch_add(f.bytes(), Ordering::SeqCst);
                    ok_log.lock().unwrap().push(format!("{}\t{}\t{}\t{local}", now_secs(), f.id, f.name));
                }
                Err(e) => {
                    errors.fetch_add(1, Ordering::SeqCst);
                    err_log.lock().unwrap().push(format!("{} ({}): {e}", f.name, f.id));
                }
            }
            let _ = app2.emit(
                "backup-progress",
                Progress {
                    done: done.load(Ordering::SeqCst),
                    total,
                    skipped,
                    errors: errors.load(Ordering::SeqCst),
                    bytes_done: bytes_done.load(Ordering::SeqCst),
                    bytes_total,
                    current: f.name.clone(),
                    finished: false,
                    unsupported: 0,
                },
            );
        });
    }
    while set.join_next().await.is_some() {}
    let oks = ok_log.lock().unwrap().clone();
    if !oks.is_empty() {
        use std::io::Write;
        if let Ok(mut fh) = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(root.join("_Registro").join("trash_log.txt"))
        {
            let _ = writeln!(fh, "{}", oks.join("\n"));
        }
    }
    write_errors(&root, "trash_errors.txt", &err_log.lock().unwrap());
    let last = Progress {
        done: done.load(Ordering::SeqCst),
        total,
        skipped,
        errors: errors.load(Ordering::SeqCst),
        bytes_done: bytes_done.load(Ordering::SeqCst),
        bytes_total,
        current: String::new(),
        finished: true,
        unsupported: 0,
    };
    let _ = app.emit("backup-progress", last.clone());
    Ok(last)
}

fn now_secs() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// Mover a la papelera sin descargar (para duplicados que decides borrar).
#[tauri::command]
async fn drive_trash(id: String) -> Result<(), String> {
    drive::trash(&id).await
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .manage(AppState::default())
        .plugin(tauri_plugin_opener::init())
        .invoke_handler(tauri::generate_handler![
            scan_folder,
            drive_status,
            drive_login,
            drive_scan,
            drive_thumbnail,
            library_init,
            library_index,
            drive_archive,
            drive_vs_local,
            drive_backup_all,
            drive_backup_cancel,
            drive_export_docs,
            drive_trash_backed_up,
            drive_trash
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
