# Versioning

Format `0.1.X`. Owner's decision (2026-11-10): keep to the third digit for now, do not change the second.

- Every new delivery (an archive, a release) raises only the **third digit**: `0.1.0`, `0.1.1`, `0.1.2` and so on.
- The second digit (`0.2.0`) changes only by an explicit decision of the owner. The first (`1.0.0`) too.
- Change the version only with `node scripts/ci/version.mjs set X.Y.Z` (the check is `node scripts/ci/version.mjs check`, which also runs in CI).
- The archive is built only after `node scripts/ci/version.mjs release` passes: the versions agree **and** the newest `docs/CHANGELOG.md` section is this version and is not marked "(unreleased)". The script updates and checks every authoritative copy of the app version: `Cargo.toml` (workspace package version and internal `adv-*` path-dependency versions), `Cargo.lock` (all five first-party packages: `adv-cli`, `adv-core`, `adv-desktop`, `adv-proc`, `adv-session`), `web/package.json`, both root version fields in `web/package-lock.json` (`version` and `packages[""].version`), and `crates/desktop/tauri.conf.json` (the version shown in the desktop app metadata). Crate manifests under `crates/*/Cargo.toml` inherit `version.workspace = true`; there is no separate root `package.json`. Third-party lockfile versions are never rewritten. The changelog section is maintained manually and validated by the `release` command. The target list is covered by `scripts/ci/version.test.mjs`.
- The archive is named `allods-data-viewer-<version>.zip`.
- The version of the JSON output of the CLI (`schema`) and the version of the project are independent.
- The history of versions is [CHANGELOG.md](CHANGELOG.md): a section for the new version is added before the archive is built, facts only (what was added, changed, fixed, and what was not verified). There is no second list of versions here on purpose.
