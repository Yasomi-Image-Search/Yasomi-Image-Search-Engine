use crate::{
    model::{EngineError, Media},
    network,
};
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};
use tokio::io::AsyncWriteExt;
use tokio_util::sync::CancellationToken;

pub const MAX_DOWNLOAD_BYTES: u64 = 100 * 1024 * 1024;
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

/// A bounded download, with DNS addresses pinned after public-address validation.
/// Call from a background worker; source terms must permit persistence.
pub async fn download(
    media: &Media,
    directory: &Path,
    filename: &str,
    cancel: &CancellationToken,
    progress: impl Fn(u64, Option<u64>),
) -> Result<DownloadReceipt, EngineError> {
    if !media.download_allowed || media.provider == "giphy" {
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
    tokio::fs::create_dir_all(directory).await?;
    let directory = tokio::fs::canonicalize(directory).await?;
    let target = directory.join(filename);
    // create_new reserves the destination, never replacing an existing file or symlink.
    let mut file = tokio::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&target)
        .await?;
    let result=async {
        let mut bytes=0u64;let mut hash=Sha256::new();let mut header=Vec::new();
        loop{
            let chunk=tokio::select!{ _=cancel.cancelled()=>return Err(EngineError::Cancelled),r=response.chunk()=>r.map_err(EngineError::Network)?};
            let Some(chunk)=chunk else{break;};bytes=bytes.saturating_add(chunk.len() as u64);
            if bytes>MAX_DOWNLOAD_BYTES{return Err(EngineError::TooLarge);}
            if header.len()<16{header.extend_from_slice(&chunk[..chunk.len().min(16-header.len())]);}
            hash.update(&chunk);file.write_all(&chunk).await?;progress(bytes,total);
        }
        if !image_signature(&header){return Err(EngineError::Invalid("download is not a supported raster image".into()));}
        file.sync_all().await?;
        Ok(DownloadReceipt{path:target.clone(),bytes,sha256:format!("{:x}",hash.finalize())})
    }.await;
    drop(file);
    if result.is_err() {
        let _ = tokio::fs::remove_file(&target).await;
    }
    result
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
}
