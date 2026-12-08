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

#[cfg(any(target_os = "android", all(test, target_os = "linux")))]
fn rename_without_replacement(source: &Path, target: &Path) -> Result<(), std::io::Error> {
    rustix::fs::renameat_with(
        rustix::fs::CWD,
        source,
        rustix::fs::CWD,
        target,
        rustix::fs::RenameFlags::NOREPLACE,
    )
    .map_err(std::io::Error::from)
}

fn publish_file(
    source: &Path,
    target: &Path,
    cancel: &CancellationToken,
) -> Result<(), EngineError> {
    if cancel.is_cancelled() {
        return Err(EngineError::Cancelled);
    }
    #[cfg(target_os = "android")]
    let result = rename_without_replacement(source, target);
    #[cfg(not(target_os = "android"))]
    let result = std::fs::hard_link(source, target);
    result.map_err(|e| filesystem_error("publish completed file", e))
}

async fn publish(
    pending: &mut PendingFile,
    target: &Path,
    cancel: &CancellationToken,
) -> Result<(), EngineError> {
    drop(pending.file.take());
    let source = pending.path.clone();
    let target = target.to_owned();
    let cancel = cancel.clone();
    // Check cancellation in the filesystem worker, including time spent queued.
    tokio::task::spawn_blocking(move || publish_file(&source, &target, &cancel))
        .await
        .map_err(|_| EngineError::Invalid("download publication worker stopped".into()))?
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
    fn cancellation_before_queued_publication_starts_preserves_staging() {
        let directory = tempfile::tempdir().unwrap();
        let source = directory.path().join("complete.part");
        let target = directory.path().join("image.png");
        std::fs::write(&source, b"complete").unwrap();
        let runtime = tokio::runtime::Builder::new_current_thread()
            .max_blocking_threads(1)
            .build()
            .unwrap();
        let (ready_tx, ready_rx) = std::sync::mpsc::channel();
        let (release_tx, release_rx) = std::sync::mpsc::channel();
        let blocker = runtime.spawn_blocking(move || {
            ready_tx.send(()).unwrap();
            release_rx.recv().unwrap();
        });
        ready_rx.recv().unwrap();
        let cancel = CancellationToken::new();
        let queued_source = source.clone();
        let queued_target = target.clone();
        let queued_cancel = cancel.clone();
        let queued = runtime
            .spawn_blocking(move || publish_file(&queued_source, &queued_target, &queued_cancel));
        cancel.cancel();
        release_tx.send(()).unwrap();
        assert!(matches!(
            runtime.block_on(queued).unwrap(),
            Err(EngineError::Cancelled)
        ));
        runtime.block_on(blocker).unwrap();
        assert!(!target.exists());
        assert_eq!(std::fs::read(source).unwrap(), b"complete");
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn android_rename_primitive_is_complete_and_preserves_existing_files_and_symlinks() {
        let directory = tempfile::tempdir().unwrap();
        let source = directory.path().join("complete.part");
        let target = directory.path().join("image.png");
        std::fs::write(&source, b"complete").unwrap();
        rename_without_replacement(&source, &target).unwrap();
        assert!(!source.exists());
        assert_eq!(std::fs::read(&target).unwrap(), b"complete");
        std::fs::write(&source, b"replacement").unwrap();
        assert_eq!(
            rename_without_replacement(&source, &target)
                .unwrap_err()
                .kind(),
            std::io::ErrorKind::AlreadyExists
        );
        assert_eq!(std::fs::read(&target).unwrap(), b"complete");
        let link = directory.path().join("link.png");
        std::os::unix::fs::symlink(&target, &link).unwrap();
        assert_eq!(
            rename_without_replacement(&source, &link)
                .unwrap_err()
                .kind(),
            std::io::ErrorKind::AlreadyExists
        );
        assert!(link.is_symlink());
        assert_eq!(std::fs::read(&target).unwrap(), b"complete");
        assert_eq!(std::fs::read(&source).unwrap(), b"replacement");
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn android_rename_primitive_has_only_one_concurrent_winner() {
        let directory = tempfile::tempdir().unwrap();
        let target = directory.path().join("image.png");
        let sources = [
            directory.path().join("a.part"),
            directory.path().join("b.part"),
        ];
        std::fs::write(&sources[0], b"complete-a").unwrap();
        std::fs::write(&sources[1], b"complete-b").unwrap();
        let barrier = std::sync::Barrier::new(2);
        let results = std::thread::scope(|scope| {
            let a = scope.spawn(|| {
                barrier.wait();
                rename_without_replacement(&sources[0], &target)
            });
            let b = scope.spawn(|| {
                barrier.wait();
                rename_without_replacement(&sources[1], &target)
            });
            [a.join().unwrap(), b.join().unwrap()]
        });
        assert_eq!(results.iter().filter(|result| result.is_ok()).count(), 1);
        assert!(
            results
                .iter()
                .filter_map(|result| result.as_ref().err())
                .all(|error| error.kind() == std::io::ErrorKind::AlreadyExists)
        );
        let bytes = std::fs::read(target).unwrap();
        assert!(bytes == b"complete-a" || bytes == b"complete-b");
        assert_eq!(sources.iter().filter(|source| source.exists()).count(), 1);
    }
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
