# Versioning

Format `0.1.X`. Owner's decision (2026-11-10): keep to the third digit for now, do not change the second.

- Every new delivery (an archive, a release) raises only the **third digit**: `0.1.0`, `0.1.1`, `0.1.2` and so on.
- The second digit (`0.2.0`) changes only by an explicit decision of the owner. The first (`1.0.0`) too.
- Change the version only with `node scripts/ci/version.mjs set X.Y.Z` (the check is `node scripts/ci/version.mjs check`, which also runs in CI).
- The archive is built only after `node scripts/ci/version.mjs release` passes: the versions agree **and** the newest `docs/CHANGELOG.md` section is this version and is not marked "(unreleased)". The script touches only our own `adv-*` packages in `Cargo.lock`; other crates with the same number are left alone (a `sed` replacement over the whole file once broke `tracing-core`). The version lives in several places: `Cargo.toml` (the package and the `adv-core` dependency), `Cargo.lock` (`adv-core`, `adv-cli` and the other `adv-*` packages), `web/package.json` and `web/package-lock.json`. They change together; `cargo test` and `npm run build` show a mismatch.
- The archive is named `allods-data-viewer-<version>.zip`.
- The version of the JSON output of the CLI (`schema`) and the version of the project are independent.
- The history of versions is [CHANGELOG.md](CHANGELOG.md): a section for the new version is added before the archive is built, facts only (what was added, changed, fixed, and what was not verified). There is no second list of versions here on purpose.
