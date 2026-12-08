use crate::{
    model::{EngineError, Media},
    network,
};
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};
use tokio::io::AsyncWriteExt;
use tokio_util::sync::CancellationToken;

pub const MAX_DOWNLOAD_BYTES: u64 = 100 * 1024 * 1024;
fn filesystem_error(operation: &'static str, source: std::io::Error) -> EngineError {
    EngineError::DownloadIo { operation, source }
}
pub fn safe_filename(name: &str) -> Result<(), EngineError> {
    let stem = name.split('.').next().unwrap_or("").to_uppercase();
    if name.is_empty()
        || name.len() > 180
        || name.ends_with(['.', ' '])
        || name.starts_with('.')
        || name
            .chars()
            .any(|c| c.is_control() || "/\\:<>\"|?*".contains(c))
        || matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        || (1..=9).any(|n| stem == format!("COM{n}") || stem == format!("LPT{n}"))
    {
        return Err(EngineError::Invalid("unsafe download filename".into()));
    }
    Ok(())
}
pub fn image_signature(bytes: &[u8]) -> bool {
    bytes.starts_with(b"\x89PNG\r\n\x1a\n")
        || bytes.starts_with(b"\xff\xd8\xff")
        || bytes.starts_with(b"GIF87a")
        || bytes.starts_with(b"GIF89a")
        || (bytes.starts_with(b"RIFF") && bytes.get(8..12) == Some(b"WEBP"))
}
#[derive(Debug)]
pub struct DownloadReceipt {
    pub path: PathBuf,
    pub bytes: u64,
    pub sha256: String,
}

struct PendingFile {
    path: PathBuf,
    file: Option<tokio::fs::File>,
}
impl Drop for PendingFile {
    fn drop(&mut self) {
        drop(self.file.take());
        let _ = std::fs::remove_file(&self.path);
    }
}
async fn publish(
    pending: &mut PendingFile,
    target: &Path,
    cancel: &CancellationToken,
) -> Result<(), EngineError> {
    drop(pending.file.take());
    if cancel.is_cancelled() {
        return Err(EngineError::Cancelled);
    }
    // Same-directory hard linking publishes a complete file atomically without overwrite.
    tokio::fs::hard_link(&pending.path, target)
        .await
        .map_err(|e| filesystem_error("publish completed file", e))?;
    Ok(())
}

/// A bounded download, with DNS addresses pinned after public-address validation.
/// Call from a background worker; source terms must permit persistence.
pub async fn download(
    media: &Media,
    directory: &Path,
    filename: &str,
    cancel: &CancellationToken,
    progress: impl Fn(u64, Option<u64>),
) -> Result<DownloadReceipt, EngineError> {
    if !media.download_allowed
        || !matches!(
            media.provider.as_str(),
            "openverse" | "wikimedia" | "artic" | "met"
        )
        || !media
            .license
            .as_deref()
            .is_some_and(crate::providers::reusable_license)
    {
        return Err(EngineError::Invalid(
            "provider does not permit this download".into(),
        ));
    }
    safe_filename(filename)?;
    let raw = media
        .original_url
        .as_deref()
        .ok_or_else(|| EngineError::Invalid("no original media URL".into()))?;
    let mut response = network::media_response(raw, cancel).await?;
    let total = response.content_length();
    if total.is_some_and(|n| n > MAX_DOWNLOAD_BYTES) {
        return Err(EngineError::TooLarge);
    }
    tokio::fs::create_dir_all(directory)
        .await
        .map_err(|e| filesystem_error("create destination directory", e))?;
    let directory = tokio::fs::canonicalize(directory)
        .await
        .map_err(|e| filesystem_error("resolve destination directory", e))?;
    let target = directory.join(filename);
    let staging = directory.join(format!(".yasomi-{}.part", crate::accounts::random_secret()));
    let file = tokio::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&staging)
        .await
        .map_err(|e| filesystem_error("create staging file", e))?;
    let mut pending = PendingFile {
        path: staging,
        file: Some(file),
    };
    let mut bytes = 0u64;
    let mut hash = Sha256::new();
    let mut header = Vec::new();
    loop {
        let chunk = tokio::select! { _=cancel.cancelled()=>return Err(EngineError::Cancelled),r=response.chunk()=>r.map_err(EngineError::Network)?};
        let Some(chunk) = chunk else {
            break;
        };
        bytes = bytes.saturating_add(chunk.len() as u64);
        if bytes > MAX_DOWNLOAD_BYTES {
            return Err(EngineError::TooLarge);
        }
        if header.len() < 16 {
            header.extend_from_slice(&chunk[..chunk.len().min(16 - header.len())]);
        }
        hash.update(&chunk);
        pending
            .file
            .as_mut()
            .expect("pending file open")
            .write_all(&chunk)
            .await
            .map_err(|e| filesystem_error("write staging file", e))?;
        progress(bytes, total);
    }
    if !image_signature(&header) {
        return Err(EngineError::Invalid(
            "download is not a supported raster image".into(),
        ));
    }
    pending
        .file
        .as_ref()
        .expect("pending file open")
        .sync_all()
        .await
        .map_err(|e| filesystem_error("sync completed staging file", e))?;
    if total.is_some_and(|expected| expected != bytes) {
        return Err(EngineError::Invalid("download length mismatch".into()));
    }
    publish(&mut pending, &target, cancel).await?;
    Ok(DownloadReceipt {
        path: target.clone(),
        bytes,
        sha256: format!("{:x}", hash.finalize()),
    })
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rejects_traversal_and_devices() {
        for name in [
            "../escape",
            "C:\\bad",
            "CON.png",
            "LPT1.jpg",
            ".hidden",
            "bad.exe:",
            "trailing.",
        ] {
            assert!(safe_filename(name).is_err(), "{name}");
        }
        assert!(safe_filename("moon-1.jpg").is_ok());
    }
    #[test]
    fn rejects_html_disguised_as_image() {
        assert!(!image_signature(b"<html>bad"));
        assert!(image_signature(b"\x89PNG\r\n\x1a\nrest"));
    }
    #[tokio::test]
    async fn publish_is_complete_and_never_overwrites() {
        let dir = tempfile::tempdir().unwrap();
        let target = dir.path().join("image.png");
        let staging = dir.path().join("staging.part");
        tokio::fs::write(&staging, b"complete").await.unwrap();
        let mut pending = PendingFile {
            path: staging.clone(),
            file: None,
        };
        assert!(!target.exists());
        let cancel = CancellationToken::new();
        publish(&mut pending, &target, &cancel).await.unwrap();
        assert_eq!(tokio::fs::read(&target).await.unwrap(), b"complete");
        drop(pending);
        assert!(!staging.exists());
        tokio::fs::write(&staging, b"different").await.unwrap();
        let mut pending = PendingFile {
            path: staging.clone(),
            file: None,
        };
        let error = publish(&mut pending, &target, &cancel).await.unwrap_err();
        assert!(matches!(
            error,
            EngineError::DownloadIo {
                operation: "publish completed file",
                source
            } if source.kind() == std::io::ErrorKind::AlreadyExists
        ));
        assert_eq!(tokio::fs::read(&target).await.unwrap(), b"complete");
        drop(pending);
        assert!(!staging.exists());
    }
    #[tokio::test]
    async fn cancellation_after_transfer_prevents_publication_and_cleans_staging() {
        let dir = tempfile::tempdir().unwrap();
        let target = dir.path().join("image.png");
        let staging = dir.path().join("staging.part");
        tokio::fs::write(&staging, b"complete").await.unwrap();
        let mut pending = PendingFile {
            path: staging.clone(),
            file: Some(tokio::fs::File::open(&staging).await.unwrap()),
        };
        let cancel = CancellationToken::new();
        cancel.cancel();
        assert!(matches!(
            publish(&mut pending, &target, &cancel).await,
            Err(EngineError::Cancelled)
        ));
        assert!(!target.exists());
        drop(pending);
        assert!(!staging.exists());
    }
}
