//! Cloud destination upload via WebDAV PUT (works with Nextcloud, generic
//! WebDAV servers, and S3-compatible gateways exposing WebDAV).
//! Local/network folder destinations (SMB, sync folders) already work as
//! plain paths everywhere; this adds authenticated remote upload.

use std::path::Path;

/// Join a base URL and a file name with exactly one slash.
pub fn join_url(base: &str, file_name: &str) -> String {
    let base = base.trim_end_matches('/');
    let name = file_name.rsplit(['/', '\\']).next().unwrap_or(file_name);
    format!("{}/{}", base, name)
}

/// Upload one file with HTTP PUT + Basic auth. Returns bytes sent.
/// The file is read into memory (simple, reliable for image parts);
/// for multi-GB images prefer a local/network destination path.
pub fn upload_file_webdav(url: &str, username: &str, password: &str, file_path: &str) -> Result<u64, String> {
    let path = Path::new(file_path);
    let file_name = path.file_name().map(|n| n.to_string_lossy().to_string())
        .ok_or_else(|| format!("Invalid file path: {file_path}"))?;
    let bytes = std::fs::read(path).map_err(|e| format!("Cannot read {}: {e}", file_path))?;
    let target = join_url(url, &file_name);
    let client = reqwest::blocking::Client::builder()
        .timeout(std::time::Duration::from_secs(600))
        .build()
        .map_err(|e| format!("Cannot create HTTP client: {e}"))?;
    let resp = client
        .put(&target)
        .basic_auth(username, Some(password))
        .body(bytes.clone())
        .send()
        .map_err(|e| format!("Upload to {target} failed: {e}"))?;
    if !resp.status().is_success() {
        return Err(format!("Upload rejected by server: HTTP {} for {}", resp.status(), target));
    }
    Ok(bytes.len() as u64)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn join_url_normalizes_slashes_and_strips_paths() {
        assert_eq!(join_url("https://nas.example/webdav/backups", "a.scimg"), "https://nas.example/webdav/backups/a.scimg");
        assert_eq!(join_url("https://nas.example/webdav/backups/", "a.scimg"), "https://nas.example/webdav/backups/a.scimg");
        assert_eq!(join_url("https://nas.example/dav", "C:\\images\\a.scimg"), "https://nas.example/dav/a.scimg");
    }
}
