# Serde dependency curation, 2026-12-10

The crates.io API marks `serde`, `serde_core` and `serde_derive` 1.0.229 as yanked and identifies 1.0.230 as the current unyanked stable release of all three. The maintainer confirms the withdrawal in [upstream issue 3088](https://github.com/serde-rs/serde/issues/3088#issuecomment-7533912106). The reported issue is minimum-Rust-version metadata and Cargo fallback resolution, not a reported security vulnerability. The old core declared Rust 1.56 while its version-locked derive dependency required 1.71. The [1.0.230 changes](https://github.com/serde-rs/serde/compare/v1.0.229...v1.0.230) align that requirement at Rust 1.71, below Yasomi's tested Rust 1.99.1 toolchain.

Historical successful 1.0.229 builds remain functional checkpoints; they are not final curated dependency evidence. The Engine manifest now requires at least 1.0.230, and final client/Installer lockfiles must use the reviewed unyanked triplet as well.

[Hosted resolver run 48634633823](https://github.com/Yasomi-Image-Search/Yasomi-Image-Search-Engine/actions/runs/48634633823), source `fb14bc68337a84a6ed0e0782da5beadb07b9c826`, generated the lock patch with Cargo 1.99.1. A structural guard proved that only the three package versions/checksums changed: every other package, checksum, dependency edge and lockfile header was retained. `cargo metadata --locked` validated the resulting graph on the hosted runner. No resolver, compiler or test ran on the owner's PC.

| Package | Reviewed version | crates.io SHA-256 |
| --- | --- | --- |
| serde | 1.0.230 | 8437a8b4601ee770ce0c773480d21c760ee62f8fd64acfa662c4ab70a984f7a9 |
| serde_core | 1.0.230 | 10d1b8f4d9b0d838d1d99669695e4f1624eee663c864b8082bf19e9ee97d9d28 |
| serde_derive | 1.0.230 | b0ae7ca74a3d1f19b1f0505dd53c9be96d8f4b54175516764124da7422cfb85e |

Full Windows/Linux, release, OS-vault, audit and secret gates passed for resulting program/lock source `90681c3527c982270c5d6ba9aed0256562ef2100` in [48635758691](https://github.com/Yasomi-Image-Search/Yasomi-Image-Search-Engine/actions/runs/48635758691) before main advanced. That Engine gate records hosted stable Rust 1.100.1; the resolver's Cargo 1.99.1 result is a separate graph-validation checkpoint. Each client must qualify its own updated Engine pin and exact lockfile; one repository's graph is not substituted for another's. The one-off resolver workflow was removed after its reviewed patch was applied.
