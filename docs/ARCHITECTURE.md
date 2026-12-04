# Architecture

```
  crates/cli (adv)      crates/desktop (Tauri 2)  <->  web/ (TypeScript, Vite, Three.js)
        |                        |
        |                 crates/session   virtual tree over a folder and its .pak files
        |                        |
        +-----------+------------+
                    v
              crates/core        format readers, no UI, no policy
```

| Crate | Role |
|---|---|
| `adv-core` | readers of all formats and the limits they obey; no UI, no file system layout |
| `adv-session` | one tree over real folders and `.pak` archives (a `.pak` behaves like a folder), previews, the game version lookup |
| `adv-desktop` | Tauri 2 commands over the session; contains no format code |
| `adv-cli` | the `adv` command line tool over the core |

## Principles

- **`core` knows nothing about UI or the file system layout.** Readers take a byte
  source (anything that is `Read + Seek`) and return plain data. This keeps them
  testable and reusable in the CLI, in the desktop app and in the browser.
- **Read only.** Nothing in the project writes to game files.
- **Errors are values.** Readers return `Result`, they never panic on bad input.
  Broken files are reported and skipped, the rest keeps working.
- **No unsafe code** (`unsafe_code = "forbid"` for the whole workspace).
- **Tests use synthetic data** built in code. Tests on real files (`crates/core/tests/samples.rs`) run only when `ADV_SAMPLES` points to a folder; nothing from it is copied into the repository.

## Stack

| Layer | Choice |
|---|---|
| Core and CLI | Rust (stable, edition 2024) |
| UI | TypeScript, Vite, Three.js |
| Desktop shell | Tauri 2 |
| Tests | `cargo test`, Vitest |
| CI | GitHub Actions on Linux and Windows |
