//! Conector de Google Drive: OAuth (PKCE + loopback), listado, descarga verificada y papelera.
use base64::{
    Engine,
    engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD},
};
use md5::Md5;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

const SCOPE: &str = "https://www.googleapis.com/auth/drive";
const API: &str = "https://www.googleapis.com/drive/v3";

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_secs()
}

// ---------- credenciales y tokens ----------

fn secrets_dir() -> Result<PathBuf, String> {
    if let Ok(p) = std::env::var("ICLEAN_SECRETS") {
        return Ok(PathBuf::from(p));
    }
    if let Ok(appdata) = std::env::var("APPDATA") {
        let c = PathBuf::from(appdata).join("Iclean").join("secrets");
        if c.is_dir() {
            return Ok(c);
        }
    }
    let mut dir = std::env::current_dir().map_err(|e| e.to_string())?;
    loop {
        let c = dir.join("secrets");
        if c.is_dir() {
            return Ok(c);
        }
        if !dir.pop() {
            return Err("No encuentro la carpeta 'secrets' (o define ICLEAN_SECRETS)".into());
        }
    }
}

#[derive(Deserialize)]
struct ClientFile {
    installed: Client,
}
#[derive(Deserialize, Clone)]
struct Client {
    client_id: String,
    client_secret: String,
    token_uri: String,
    auth_uri: String,
}

fn client() -> Result<Client, String> {
    let dir = secrets_dir()?;
    let f = std::fs::read_dir(&dir)
        .map_err(|e| e.to_string())?
        .filter_map(Result::ok)
        .find(|e| {
            let n = e.file_name().to_string_lossy().to_string();
            n.starts_with("client_secret") && n.ends_with(".json")
        })
        .ok_or("No hay client_secret*.json en secrets/")?;
    let txt = std::fs::read_to_string(f.path()).map_err(|e| e.to_string())?;
    Ok(serde_json::from_str::<ClientFile>(&txt)
        .map_err(|e| e.to_string())?
        .installed)
}

#[derive(Serialize, Deserialize, Default)]
struct Tokens {
    refresh_token: String,
    access_token: String,
    expires_at: u64,
}

fn token_path() -> Result<PathBuf, String> {
    Ok(secrets_dir()?.join("drive_token.json"))
}
fn load_tokens() -> Option<Tokens> {
    serde_json::from_str(&std::fs::read_to_string(token_path().ok()?).ok()?).ok()
}
fn save_tokens(t: &Tokens) -> Result<(), String> {
    std::fs::write(token_path()?, serde_json::to_string(t).unwrap()).map_err(|e| e.to_string())
}

pub fn is_logged_in() -> bool {
    load_tokens().map(|t| !t.refresh_token.is_empty()).unwrap_or(false)
}

#[derive(Deserialize)]
struct TokenResp {
    access_token: String,
    expires_in: u64,
    refresh_token: Option<String>,
}

fn rand_b64(n: usize) -> String {
    let mut b = vec![0u8; n];
    for x in b.iter_mut() {
        *x = rand::random();
    }
    URL_SAFE_NO_PAD.encode(b)
}

pub fn pkce_challenge(verifier: &str) -> String {
    URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes()))
}

pub fn parse_query(req_line: &str) -> HashMap<String, String> {
    let target = req_line.split_whitespace().nth(1).unwrap_or("");
    let q = target.split_once('?').map(|x| x.1).unwrap_or("");
    q.split('&')
        .filter_map(|kv| kv.split_once('='))
        .map(|(k, v)| {
            (
                k.to_string(),
                urlencoding::decode(v).unwrap_or_default().into_owned(),
            )
        })
        .collect()
}

pub async fn login(open: impl Fn(&str) -> Result<(), String>) -> Result<(), String> {
    let c = client()?;
    let listener = TcpListener::bind("127.0.0.1:0").await.map_err(|e| e.to_string())?;
    let port = listener.local_addr().unwrap().port();
    let redirect = format!("http://127.0.0.1:{port}");
    let verifier = rand_b64(48);
    let state = rand_b64(16);
    let url = format!(
        "{}?client_id={}&redirect_uri={}&response_type=code&scope={}&code_challenge={}&code_challenge_method=S256&access_type=offline&prompt=consent&state={}",
        c.auth_uri,
        urlencoding::encode(&c.client_id),
        urlencoding::encode(&redirect),
        urlencoding::encode(SCOPE),
        pkce_challenge(&verifier),
        state
    );
    open(&url)?;

    let (mut sock, _) =
        tokio::time::timeout(std::time::Duration::from_secs(300), listener.accept())
            .await
            .map_err(|_| "Tiempo agotado esperando el inicio de sesión".to_string())?
            .map_err(|e| e.to_string())?;
    let mut buf = vec![0u8; 8192];
    let n = sock.read(&mut buf).await.map_err(|e| e.to_string())?;
    let req = String::from_utf8_lossy(&buf[..n]).to_string();
    let q = parse_query(req.lines().next().unwrap_or(""));
    let body = "<html><body style=\"font-family:sans-serif\"><h3>Listo, ya puedes cerrar esta pesta&ntilde;a y volver a iclean.</h3></body></html>";
    let _ = sock
        .write_all(
            format!(
                "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            )
            .as_bytes(),
        )
        .await;
    if let Some(e) = q.get("error") {
        return Err(format!("Google rechazó el acceso: {e}"));
    }
    if q.get("state") != Some(&state) {
        return Err("Estado OAuth inválido".into());
    }
    let code = q.get("code").ok_or("Respuesta sin código")?;

    let resp: TokenResp = reqwest::Client::new()
        .post(&c.token_uri)
        .form(&[
            ("code", code.as_str()),
            ("client_id", &c.client_id),
            ("client_secret", &c.client_secret),
            ("redirect_uri", &redirect),
            ("grant_type", "authorization_code"),
            ("code_verifier", &verifier),
        ])
        .send()
        .await
        .map_err(|e| e.to_string())?
        .error_for_status()
        .map_err(|e| e.to_string())?
        .json()
        .await
        .map_err(|e| e.to_string())?;
    save_tokens(&Tokens {
        refresh_token: resp.refresh_token.ok_or("Google no devolvió refresh_token")?,
        access_token: resp.access_token,
        expires_at: now() + resp.expires_in,
    })
}

async fn access_token() -> Result<String, String> {
    let t = load_tokens().ok_or("No has iniciado sesión en Drive")?;
    if t.expires_at > now() + 60 {
        return Ok(t.access_token);
    }
    let c = client()?;
    let resp: TokenResp = reqwest::Client::new()
        .post(&c.token_uri)
        .form(&[
            ("client_id", c.client_id.as_str()),
            ("client_secret", &c.client_secret),
            ("refresh_token", &t.refresh_token),
            ("grant_type", "refresh_token"),
        ])
        .send()
        .await
        .map_err(|e| e.to_string())?
        .error_for_status()
        .map_err(|e| e.to_string())?
        .json()
        .await
        .map_err(|e| e.to_string())?;
    save_tokens(&Tokens {
        refresh_token: t.refresh_token,
        access_token: resp.access_token.clone(),
        expires_at: now() + resp.expires_in,
    })?;
    Ok(resp.access_token)
}

// ---------- listado y duplicados ----------

#[derive(Deserialize, Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct DriveFile {
    pub id: String,
    pub name: String,
    pub mime_type: String,
    #[serde(default)]
    pub size: Option<String>,
    #[serde(default)]
    pub md5_checksum: Option<String>,
    #[serde(default)]
    pub modified_time: Option<String>,
    #[serde(default)]
    pub thumbnail_link: Option<String>,
    #[serde(default)]
    pub owned_by_me: Option<bool>,
}

impl DriveFile {
    pub fn bytes(&self) -> u64 {
        self.size.as_deref().and_then(|s| s.parse().ok()).unwrap_or(0)
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ListResp {
    #[serde(default)]
    files: Vec<DriveFile>,
    next_page_token: Option<String>,
}

#[derive(Serialize)]
pub struct DriveGroup {
    pub md5: String,
    pub size: u64,
    pub files: Vec<DriveFile>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DriveScan {
    pub total_files: usize,
    pub total_bytes: u64,
    pub groups: Vec<DriveGroup>,
    pub reclaimable_bytes: u64,
    /// Archivos nativos de Google (Docs/Sheets...): no tienen tamaño ni hash.
    pub native_docs: usize,
    pub biggest: Vec<DriveFile>,
}

pub async fn scan() -> Result<DriveScan, String> {
    Ok(analyze(list_all().await?))
}

pub async fn list_all() -> Result<Vec<DriveFile>, String> {
    let http = reqwest::Client::new();
    let mut all: Vec<DriveFile> = vec![];
    let mut page: Option<String> = None;
    loop {
        let tok = access_token().await?;
        let mut req = http.get(format!("{API}/files")).bearer_auth(tok).query(&[
            (
                "q",
                "trashed=false and mimeType!='application/vnd.google-apps.folder'",
            ),
            ("pageSize", "1000"),
            (
                "fields",
                "nextPageToken,files(id,name,mimeType,size,md5Checksum,modifiedTime,thumbnailLink,ownedByMe)",
            ),
        ]);
        if let Some(p) = &page {
            req = req.query(&[("pageToken", p)]);
        }
        let r: ListResp = req
            .send()
            .await
            .map_err(|e| e.to_string())?
            .error_for_status()
            .map_err(|e| e.to_string())?
            .json()
            .await
            .map_err(|e| e.to_string())?;
        all.extend(r.files);
        page = r.next_page_token;
        if page.is_none() {
            break;
        }
    }
    Ok(all)
}

pub fn analyze(all: Vec<DriveFile>) -> DriveScan {
    let total_files = all.len();
    let total_bytes = all.iter().map(|f| f.bytes()).sum();
    let native_docs = all.iter().filter(|f| f.md5_checksum.is_none()).count();
    let mut by_md5: HashMap<String, Vec<DriveFile>> = HashMap::new();
    for f in &all {
        if let (Some(h), true) = (&f.md5_checksum, f.owned_by_me.unwrap_or(true)) {
            by_md5.entry(h.clone()).or_default().push(f.clone());
        }
    }
    let mut groups: Vec<DriveGroup> = by_md5
        .into_iter()
        .filter(|(_, v)| v.len() > 1)
        .map(|(md5, files)| DriveGroup {
            md5,
            size: files[0].bytes(),
            files,
        })
        .collect();
    groups.sort_by_key(|g| std::cmp::Reverse(g.size * (g.files.len() as u64 - 1)));
    let reclaimable_bytes = groups
        .iter()
        .map(|g| g.size * (g.files.len() as u64 - 1))
        .sum();
    let mut biggest = all;
    biggest.sort_by_key(|f| std::cmp::Reverse(f.bytes()));
    biggest.truncate(100);
    DriveScan {
        total_files,
        total_bytes,
        groups,
        reclaimable_bytes,
        native_docs,
        biggest,
    }
}

// ---------- miniaturas, descarga verificada, papelera ----------

pub async fn thumbnail(url: &str) -> Result<String, String> {
    let tok = access_token().await?;
    let r = reqwest::Client::new()
        .get(url)
        .bearer_auth(tok)
        .send()
        .await
        .map_err(|e| e.to_string())?
        .error_for_status()
        .map_err(|e| e.to_string())?;
    let mime = r
        .headers()
        .get("content-type")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("image/jpeg")
        .to_string();
    let bytes = r.bytes().await.map_err(|e| e.to_string())?;
    Ok(format!("data:{mime};base64,{}", STANDARD.encode(bytes)))
}

fn safe_name(name: &str) -> String {
    name.chars()
        .map(|c| {
            if "<>:\"/\\|?*".contains(c) || c.is_control() {
                '_'
            } else {
                c
            }
        })
        .collect()
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

static NAME_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

async fn try_download(id: &str, md5_expected: &str, name: &str, dest_dir: &Path, part: &Path) -> Result<(), String> {
    let tok = access_token().await?;
    let mut resp = reqwest::Client::new()
        .get(format!("{API}/files/{id}"))
        .query(&[("alt", "media")])
        .bearer_auth(tok)
        .send()
        .await
        .map_err(|e| e.to_string())?
        .error_for_status()
        .map_err(|e| e.to_string())?;
    let mut file = tokio::fs::File::create(part).await.map_err(|e| e.to_string())?;
    let mut hasher = Md5::new();
    while let Some(chunk) = resp.chunk().await.map_err(|e| e.to_string())? {
        hasher.update(&chunk);
        file.write_all(&chunk).await.map_err(|e| e.to_string())?;
    }
    file.flush().await.map_err(|e| e.to_string())?;
    let got = hex(&hasher.finalize());
    if !got.eq_ignore_ascii_case(md5_expected) {
        return Err(format!("Verificación fallida para {name}: MD5 {got} != {md5_expected}"));
    }
    let _ = dest_dir;
    Ok(())
}

/// Descarga a `dest_dir`, verifica el MD5 contra el de Drive y solo entonces coloca el archivo.
/// Temporal único por id (sin choques entre descargas paralelas) y jamás sobrescribe un archivo existente.
pub async fn download_verified(
    id: &str,
    md5_expected: &str,
    name: &str,
    dest_dir: &Path,
) -> Result<PathBuf, String> {
    tokio::fs::create_dir_all(dest_dir).await.map_err(|e| e.to_string())?;
    let part = dest_dir.join(format!("{id}.iclean-part"));
    let mut last = String::new();
    for attempt in 1..=3u64 {
        match try_download(id, md5_expected, name, dest_dir, &part).await {
            Ok(()) => {
                let final_path = {
                    let _g = NAME_LOCK.lock().unwrap();
                    let mut p = dest_dir.join(safe_name(name));
                    if p.exists() {
                        p = dest_dir.join(format!("{}__{}", &id[..id.len().min(8)], safe_name(name)));
                    }
                    if p.exists() {
                        let _ = std::fs::remove_file(&part);
                        return Err(format!("Ya existe {}", p.display()));
                    }
                    std::fs::rename(&part, &p).map_err(|e| e.to_string())?;
                    p
                };
                return Ok(final_path);
            }
            Err(e) => {
                let _ = tokio::fs::remove_file(&part).await;
                last = e;
                if last.starts_with("Verificación fallida") {
                    break;
                }
                tokio::time::sleep(std::time::Duration::from_secs(2 * attempt)).await;
            }
        }
    }
    Err(last)
}

/// Formato de exportación para documentos nativos de Google: (mimeType de exportación, extensión).
/// `None` = tipo que Drive no permite exportar a archivo (formularios, sitios, mapas, accesos directos…).
pub fn export_format(mime_type: &str) -> Option<(&'static str, &'static str)> {
    match mime_type {
        "application/vnd.google-apps.document" => Some((
            "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
            "docx",
        )),
        "application/vnd.google-apps.spreadsheet" => Some((
            "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
            "xlsx",
        )),
        "application/vnd.google-apps.presentation" => Some((
            "application/vnd.openxmlformats-officedocument.presentationml.presentation",
            "pptx",
        )),
        "application/vnd.google-apps.drawing" => Some(("application/pdf", "pdf")),
        _ => None,
    }
}

async fn try_export(id: &str, export_mime: &str, part: &Path) -> Result<(), String> {
    let tok = access_token().await?;
    let mut resp = reqwest::Client::new()
        .get(format!("{API}/files/{id}/export"))
        .query(&[("mimeType", export_mime)])
        .bearer_auth(tok)
        .send()
        .await
        .map_err(|e| e.to_string())?;
    if !resp.status().is_success() {
        let status = resp.status();
        let body = resp.text().await.unwrap_or_default();
        let reason = if body.contains("exportSizeLimitExceeded") {
            "demasiado grande para exportar (límite de Google: 10 MB)".to_string()
        } else {
            body.chars().take(200).collect()
        };
        return Err(format!("HTTP {status}: {reason}"));
    }
    let mut file = tokio::fs::File::create(part).await.map_err(|e| e.to_string())?;
    while let Some(chunk) = resp.chunk().await.map_err(|e| e.to_string())? {
        file.write_all(&chunk).await.map_err(|e| e.to_string())?;
    }
    file.flush().await.map_err(|e| e.to_string())
}

/// Exporta un documento nativo de Google a `dest_dir` como archivo de Office/PDF.
/// `replace` = exportación anterior de ESTE mismo documento (se sustituye por la versión nueva);
/// cualquier otro archivo existente jamás se sobrescribe.
pub async fn export_native(
    id: &str,
    name: &str,
    export_mime: &str,
    ext: &str,
    dest_dir: &Path,
    replace: Option<&Path>,
) -> Result<PathBuf, String> {
    tokio::fs::create_dir_all(dest_dir).await.map_err(|e| e.to_string())?;
    let part = dest_dir.join(format!("{id}.iclean-part"));
    let mut last = String::new();
    for attempt in 1..=3u64 {
        match try_export(id, export_mime, &part).await {
            Ok(()) => {
                let _g = NAME_LOCK.lock().unwrap();
                let base = safe_name(name);
                let file_name = if base.to_lowercase().ends_with(&format!(".{ext}")) {
                    base
                } else {
                    format!("{base}.{ext}")
                };
                let p = match replace {
                    Some(old) if old.is_file() => {
                        std::fs::remove_file(old).map_err(|e| e.to_string())?;
                        old.to_path_buf()
                    }
                    _ => {
                        let mut p = dest_dir.join(&file_name);
                        if p.exists() {
                            p = dest_dir.join(format!("{}__{file_name}", &id[..id.len().min(8)]));
                        }
                        if p.exists() {
                            let _ = std::fs::remove_file(&part);
                            return Err(format!("Ya existe {}", p.display()));
                        }
                        p
                    }
                };
                std::fs::rename(&part, &p).map_err(|e| e.to_string())?;
                return Ok(p);
            }
            Err(e) => {
                let _ = tokio::fs::remove_file(&part).await;
                last = e;
                if last.contains("demasiado grande") {
                    break;
                }
                tokio::time::sleep(std::time::Duration::from_secs(2 * attempt)).await;
            }
        }
    }
    Err(last)
}

/// Mueve a la papelera de Drive (recuperable ~30 días). Nunca borra definitivamente.
pub async fn trash(id: &str) -> Result<(), String> {
    let tok = access_token().await?;
    reqwest::Client::new()
        .patch(format!("{API}/files/{id}"))
        .bearer_auth(tok)
        .json(&serde_json::json!({ "trashed": true }))
        .send()
        .await
        .map_err(|e| e.to_string())?
        .error_for_status()
        .map_err(|e| e.to_string())?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pkce_matches_rfc7636_example() {
        let v = "dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk";
        assert_eq!(
            pkce_challenge(v),
            "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM"
        );
    }

    #[test]
    fn parses_redirect_query() {
        let q = parse_query("GET /?code=4%2F0abc&state=xyz HTTP/1.1");
        assert_eq!(q["code"], "4/0abc");
        assert_eq!(q["state"], "xyz");
    }

    fn f(id: &str, md5: Option<&str>, size: &str) -> DriveFile {
        DriveFile {
            id: id.into(),
            name: id.into(),
            mime_type: "x".into(),
            size: Some(size.into()),
            md5_checksum: md5.map(String::from),
            modified_time: None,
            thumbnail_link: None,
            owned_by_me: Some(true),
        }
    }

    #[test]
    fn picks_export_format_for_native_docs() {
        assert_eq!(export_format("application/vnd.google-apps.document").unwrap().1, "docx");
        assert_eq!(export_format("application/vnd.google-apps.spreadsheet").unwrap().1, "xlsx");
        assert!(export_format("application/vnd.google-apps.form").is_none());
        assert!(export_format("image/jpeg").is_none());
    }

    #[test]
    fn groups_duplicates_by_md5() {
        let s = analyze(vec![
            f("a", Some("h1"), "100"),
            f("b", Some("h1"), "100"),
            f("c", Some("h2"), "50"),
            f("d", None, "0"),
        ]);
        assert_eq!(s.groups.len(), 1);
        assert_eq!(s.reclaimable_bytes, 100);
        assert_eq!(s.native_docs, 1);
    }
}
