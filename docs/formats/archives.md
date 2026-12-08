# Archives `.tar`, `.tar.gz`, `.tgz`, `.gz`, `.tar.xz`, `.txz`, `.xz`, `.7z`

Status: `verified` on synthetic archives (tests in `crates/core/src/archive.rs` and `crates/session`); the samples held no real archives from a user.

The viewer opens these files as folders (like `.zip` and `.pak`). Code: `adv_core::archive::Archive`; the `adv` command line does not support them yet, only the app.

**TAR.** 512 byte headers; the checksum is verified. Size: octal or base-256 (high bit), with an overflow check. Understood: regular files, GNU long names (`L`), pax extended headers (`x`: `path`, `size`) and the `prefix` field of ustar. Directories, links and other types are skipped with a reason. Paths go through `VPath` (`..` and absolute paths are forbidden); duplicates, entries that are too large and data past the end of the file are skipped with a reason. A damaged header after the first one ends the list: the entries already found stay available and the reason is kept. A damaged first header is the error "this is not a tar". Data is read on demand.

**GZ / TGZ.** The whole file is inflated into memory with the ceiling `max_inflated_size` and the compression ratio guard (`max_ratio`); several gzip members in a row are read as one. If a tar is inside (the `ustar` signature and a correct checksum), it is parsed as above. Otherwise the `.gz` is shown as a single file named without `.gz`.

**XZ / TXZ.** Like GZ: inflated into memory (`lzma-rust2`, pure Rust) with the same ceiling and ratio guard, the decoder memory limit is 256 MiB, several streams in a row are read as one. A tar inside is parsed as above, otherwise one file.

**7Z.** The list comes from the header (`sevenz-rust2`, pure Rust, no AES, bzip2 or ppmd): directories and anti-items are skipped, paths go through `VPath`, duplicates and entries larger than `max_inflated_size` are skipped with a reason, the number of entries is limited by `max_entries`. An entry is unpacked on demand with a ceiling taken from the header size. A solid block is unpacked from its start up to the wanted file, so the last file of a large solid block takes as long to read as the whole block. The methods that `lzma-rust2`/`sevenz-rust2` have without the disabled features work: LZMA, LZMA2, filters, copy; encrypted archives and bzip2, ppmd, zstd and brotli archives give an error when an entry is read. Checked on synthetic archives; not checked on real `.7z` files.

Not supported: `.tar.bz2` (the only `bzip2` crate, 0.6.1, was released in 2025, and the direct `libbz2-rs-sys` needs `unsafe`; the owner's decision), `.rar` (the only crate, `unrar`, wraps the UnRAR sources under a non-free licence; there is no free reader in Rust), tar without the `ustar` signature inside `.gz` or `.xz` (shown as one file).
