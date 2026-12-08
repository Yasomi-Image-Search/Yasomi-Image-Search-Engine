# Android publication candidate

This branch prepares an Android-compatible atomic publication path while the hosted emulator identifies the exact cause of its observed download permission error. It is not evidence that the Android workflow passes. The diagnostic source pin is `880e01b`; publication is unchanged in that diagnostic revision.

The candidate uses the existing locked rustix 1.1.6 safe `renameat_with` API with `RenameFlags::NOREPLACE` on Android. Its checksum-verified source calls the kernel syscall on Android and does not require the Android API 30 libc wrapper. There is no check-then-overwriting rename, copy-to-final fallback, permission weakening or handwritten unsafe syscall. Unsupported kernels/filesystems return an error. Desktop publication retains the existing no-overwrite hard link.

Cancellation is checked inside the filesystem worker immediately before publication begins, including time queued for a blocking worker. Once atomic publication starts, success is reported as a completed receipt; cancellation does not delete a committed file. Validated bytes are synchronized before publication, and staging cleanup remains owned by `PendingFile`.

Hosted tests must verify queued cancellation, complete output, existing-file and symlink preservation, and exactly one concurrent no-replace winner. Linux exercises the same exclusive-rename primitive; it does not substitute for actual Android ABI builds and emulator publication/duplicate/cancellation tests. The Android workflow and full platform/audit gates must pass before this candidate advances to main.

The dependency resolution was performed on Actions in run 48143107062. Only the engine's direct dependency edge was added; all existing package versions, checksums and transitive Windows edges were retained and checked using `cargo metadata --locked`.
