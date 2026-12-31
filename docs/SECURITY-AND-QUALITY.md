# Security and quality

The threat model for a program that reads other people's files, limits, tests, speed budgets and CI.

Already in the repository: `SECURITY.md`, `deny.toml`, `.github/workflows/security.yml`, `scripts/ci/check-repo.mjs` (which runs `scripts/ci/check-tracked.mjs`: a source file on disk that Git ignores or never tracked fails the check — the guard against the lost-file incidents of 2026-12-14/15), `scripts/dev/guard.mjs`, `web/scripts/a11y.mjs` (manual accessibility run), the section "Parser rules" in `docs/engineering/WORKFLOW.md`. Numbers and budgets below are marked **proposal** unless the text says they were checked against the code; there are no measurements on real data yet. Translated from Russian on 2026-12-06; the statuses that could be checked then were updated (marked "checked 2026-12-06").

## 1. Threat model

The program is offline, with no network and no accounts. The main risk is **untrusted files**. You open packs from fan servers, mods and other people's builds, so a file can be made by an attacker.

| No. | Threat | Vector | Consequence | Countermeasure |
| --- | --- | --- | --- | --- |
| T-01 | Writing outside the folder on extraction (zip-slip) | an entry name `../../x`, an absolute path, `C:\...`, a name with `\` | files of the user are overwritten | `VPath` rejects invalid paths when the archive is opened; before writing it is checked that the final path is inside the output folder; symbolic links are not followed |
| T-02 | Archive bomb | a 1 MB entry inflates to tens of GB; a double zlib layer | a full disk or memory | ZIP and inner-zlib output caps, ratio checks on both layers, disk-spooled streaming reads, and cleanup of incomplete temporary outputs |
| T-03 | Implausible lengths and offsets in formats (`count`, `str_size`, `pos`) | a damaged `.loc`, database, texture | a panic, a read past an array, a huge allocation | range checks, checked arithmetic, no `unsafe`, errors as values, fuzzing |
| T-04 | An explosion in the number of elements (`count = 4 billion`) | a header with a huge number | out of memory | no `with_capacity` from an unchecked number; `count * record size` must fit in the file |
| T-05 | Markup injection into the interface (XSS) | text from a `.loc` with `<script>` or `<img onerror>` | code runs in the app window, access to the Tauri commands | output only through `textContent`/`escapeHtml`; a strict CSP; minimal capabilities |
| T-06 | A malicious path in an IPC command | the interface asks to read an arbitrary file | other people's files are read | IPC takes a source identifier, not a path; paths come only from the file dialog |
| T-07 | Overwriting the game client | `adv pack` into the game folder | a broken client, a breach of the game's rules | new files only; refuse to write into a folder with a client without an explicit flag |
| T-08 | External programs (`lame`, `ffmpeg`, `vgmstream`) | a replaced binary on the path | foreign code runs | the path is set explicitly in the settings; arguments are passed as an array, without a shell; no file names from data on the command line |
| T-09 | A replaced dependency (supply chain) | a malicious package on crates.io or npm | code runs on the developer's machine | `Cargo.lock` and `package-lock.json` in the repository, `cargo deny`, `cargo audit`, `npm audit`, Dependabot, few direct dependencies |
| T-10 | Game data leaking into the repository | an accidental `git add` of a sample | a breach of rights and licence | `check-repo.mjs` in CI, `.gitignore`, the `samples/` folder is forbidden |
| T-11 | A replaced release | a forged binary on GitHub | malware posing as the program | build only in CI, SHA-256 checksums, SBOM, build attestation (roadmap Q-4) |

Outside the model: compromise of the administrator's machine, malicious packs aimed at "hacking a game account" (we touch neither the network nor the client).

## 2. Limits

Checked for 0.1.161: `crates/core/src/limits.rs` holds the struct `Limits` with these defaults. ZIP-layer ratio is checked when the archive is opened; nested zlib ratio is checked while reading/streaming the decoded layer. A violation gives the error `Limit`, not a panic.

| Limit | Default | Reason |
| --- | --- | --- |
| Entries in one archive (`max_entries`) | 10 000 000 | a wide margin; the known paks are far smaller |
| Length of an entry path (`max_path_len`) | 1024 bytes | leaves room on Windows (long paths need a prefix) |
| Size of one entry after the ZIP layer (`max_entry_size`) | 2 GiB | without ZIP64 there is nothing larger |
| Size after the second zlib layer (`max_inflated_size`) | 1 GiB | our largest `.loc` takes 71 577 688 bytes |
| Compression ratio for entries larger than `ratio_floor` (`max_ratio`) | 2000 : 1 | data like "many zeros" gives up to a thousand to one; to be checked on samples |
| Entries below this size are exempt from the ratio check (`ratio_floor`) | 1 MiB | |
| Pointer fixes in one pack database (`max_fixes`) | 16 000 000 | the 7.0 database holds 6 527 459 |

Proposal, not in `Limits` (some live as constants inside the readers; unchecked): depth of nested zlib layers 2; items in a `.loc` 5 000 000 (the maximum in the samples is 566 294); length of a `.loc` key 4096 bytes; length of one `.loc` text 16 MiB; texture size 16 384 × 16 384; mip levels 16; streams in a sound bank 65 536; export threads (the number of cores, `--jobs N`); the read buffer 64 KiB.

## 3. Safe extraction of files

The order of actions of `adv extract` for every entry (design; the renaming of names forbidden on Windows and the symbolic link check exist in `crates/core/src/extract.rs`, the rest is unchecked):

1. Check the path: no `..`, no leading `/` or `\`, no drive letter `X:`, no byte `0`, not empty.
2. On Windows replace the forbidden characters (`< > : " | ? *`) and the reserved names (`CON`, `NUL`, `COM1` and so on) and write the replacement into the report.
3. Build the final path = the output folder + the entry path; make sure it is inside the output folder after normalisation.
4. If the file exists: do not overwrite without `--overwrite`; on a case-insensitive system two paths that differ only by case are a collision, to the report.
5. Stream into an exclusively-created temporary sibling file; validate ZIP CRC and any inner zlib stream before publishing it by rename. Temporary names are unique per process/run and are never opened by truncating an existing path.
6. Do not create symbolic links and do not follow them.

## 4. The Tauri app

- **CSP** in `tauri.conf.json`, as it is (checked 2026-12-06): `default-src 'self'; img-src 'self' blob: data:; media-src 'self' blob:; style-src 'self' 'unsafe-inline'; font-src 'self'; connect-src ipc: http://ipc.localhost blob:`. `blob:` in `connect-src` is needed because three.js reads the embedded pictures of glTF with `fetch` on a `blob:` address (without it models are white; since 0.1.88). There is no `unsafe-eval`; `style-src` has `unsafe-inline`, which the original proposal did not have (to be reviewed). The text is still to be compared with the Tauri 2.12 documentation (not checked).
- **Capabilities:** `crates/desktop/capabilities/default.json` exists; the aim is only the commands of our plugins and the file dialog, no `fs` access from the interface, no `shell` or `http` (the file lists `core:default`, the window permissions for fullscreen, maximize, size, close and destroy (closing goes through `destroy()`), and the open and save dialogs; re-read 2026-12-17).
- **Network:** the window does not load external addresses; navigation to external links is forbidden (the GitHub link in "About" opens in the system browser from an allow-list).
- **Data in the interface:** keys and texts from the game are shown only through `textContent`; `about.ts` already has `escapeHtml` with a test.
- **Video:** played through a `blob:` address from data that the core gave; the webview must handle Theora (on Linux it depends on system packages, not checked).

## 5. Test levels

| Level | What | Where it runs | Status |
| --- | --- | --- | --- |
| 1. Synthetic | small inputs built in the test (valid, truncated, damaged, huge headers) | locally and CI, `cargo test` | in use: 324 tests in `adv-core` (1 ignored), 56 in `adv-session`, 41 in `adv-cli`, 2 in `adv-desktop` (counted 2026-12-23; desktop not re-run) |
| 2. Properties | `proptest`: "no byte array makes the parser crash"; "write then read gives the original" | CI | in use: `crates/core/src/roundtrip.rs` (pak, WAV, PNG, DDS, GLB round trips; roadmap R-4) |
| 3. Fuzz | `cargo fuzz` for every reader as it appears | a nightly run, no required result per branch | not started (roadmap Q-6) |
| 4. Output snapshots | `insta`: the output of `adv` on synthetic inputs and the JSON schemas | CI | not started |
| 5. External samples | real files from `ADV_SAMPLES`: "every element parsed, no remainder" | only on your machine (the files are not in the repository) | in use: `scripts/local/samples-test` |
| 6. Comparison with a reference | the result is compared with the output of another tool (for example an MIT project for databases and textures, vgmstream for sound) on the same samples | only on your machine | in use for sound (Vorbis, CELT, IMA) |
| 7. Interface | `vitest`: i18n, `escapeHtml`, formatting; `playwright`: screens with IPC replaced | CI | `vitest`: 176 tests (counted 2026-12-23); `playwright`: not started |
| 8. Scripts | `node --test`: the guard, `check-repo`, `version`, `third-party` | CI | 9 tests (`node --test scripts/ci/*.test.mjs`, counted 2026-12-23) |

Rule: a new reader is not accepted without levels 1 and 2; moving a format to `verified` needs level 5.

## 6. Speed and memory budgets (proposal, not measured)

| Operation | Target |
| --- | --- |
| Open the client folder and show the list of files | up to 2 s on an ordinary SSD (only the central directory of every pak is read) |
| Search by file names | under 100 ms on a million entries |
| Parse a `.loc` with 300 000 items | under 1 s, with no memory peak above twice the file size |
| Texture preview | under 200 ms for 2048 × 2048 |
| Batch export | speed close to the speed of the disk and CPU; memory does not grow with the number of files |
| Interface response when scrolling a list | 60 frames per second on a million entries (virtualisation) |

Checking needs `criterion` and real paks: without them these numbers cannot be verified. The only measurement made so far is the decoding speed of CELT and Vorbis (`docs/CHANGELOG.md`, 0.1.94).

## 7. CI matrix

| Job | OS | Status |
| --- | --- | --- |
| `cargo fmt`, `clippy -D warnings`, `cargo test --locked` | Windows, Linux | in `ci.yml` (matrix over the two systems; checked 2026-12-06; `--locked` and the `version.mjs check` step added 0.1.121) |
| `npm run typecheck`, `npm test`, `npm run build` | Linux | in `ci.yml` |
| `check-repo` (now runs `check-tracked` inside), the guard tests, `third-party check`, `version check` | Linux | `security.yml`; a docs-only change skips `ci.yml` (`paths-ignore`, 0.1.121), a concurrency group cancels superseded runs |
| ShellCheck of `scripts/**/*.sh` | Linux | `shellcheck.yml` (0.1.121, the Duplicati pattern) |
| `check-repo`, the guard tests, `third-party check`, `version check` | Linux | `security.yml` |
| `cargo deny`, `cargo audit`, `npm audit` | Linux | `security.yml` |
| Build of the Tauri shell and an installer | Windows, Linux | milestone M5 and later; no release workflow yet (roadmap Q-4) |
| Fuzz (nightly) | Linux | after the first readers (roadmap Q-6) |
| SBOM and build attestation | Linux | roadmap Q-4 |

Actions are pinned by tag, not by SHA (roadmap Q-8). If the versions of the GitHub Actions in the workflows become out of date by the rule "of this year", Dependabot proposes updates.

## 8. Open questions

- What is our threshold for a "suspicious" compression ratio: 2000 : 1 is a guessed number, real paks are needed.
- Whether the app needs an operation journal (who extracted what and where); borrowed from the audit of the core, for a single-user program it is probably not needed (proposal: no journal, only `manifest.json` for `adv verify`; roadmap R-1 builds the manifest).
- Signing of Windows binaries: a certificate costs money; without it SmartScreen will warn at launch.
