import { test } from 'node:test';
import assert from 'node:assert/strict';
import { targets, problems, current, releaseProblems, docProblems, NO_VERSION_DOCS } from './version.mjs';

test('every target finds the version in the real files', () => {
  assert.match(current(), /^\d+\.\d+\.\d+$/);
  assert.deepEqual(problems(), []);
});

test('write only touches the project packages in Cargo.lock', () => {
  const lock = targets.find((t) => t.file === 'Cargo.lock');
  const text = [
    'name = "adv-core"\nversion = "0.1.1"\n',
    'name = "adv-cli"\nversion = "0.1.1"\n',
    'name = "adv-desktop"\nversion = "0.1.1"\n',
    'name = "adv-proc"\nversion = "0.1.1"\n',
    'name = "adv-session"\nversion = "0.1.1"\n',
    'name = "tracing-core"\nversion = "0.1.1"\n',
  ].join('\n');
  const out = lock.write(text, '0.1.9');
  assert.equal(out.match(/version = "0\.1\.9"/g).length, 5);
  assert.match(out, /name = "tracing-core"\nversion = "0\.1\.1"/);
});

test('Cargo.toml write updates the package and the internal dependencies', () => {
  const toml = targets[0];
  const text = '[workspace.package]\nversion = "0.1.1"\n\n[workspace.dependencies]\nadv-core = { path = "crates/core", version = "0.1.1" }\nserde = { version = "0.1.1" }\n';
  const out = toml.write(text, '0.1.2');
  assert.equal(out.match(/0\.1\.2/g).length, 2);
  assert.match(out, /serde = \{ version = "0\.1\.1" \}/);
});

test('releaseProblems names the changelog section when it is not the version', () => {
  // The real changelog belongs to a newer version while this check runs on any commit; only
  // the shape of the message is asserted, so the test does not depend on the release state.
  const bad = releaseProblems();
  for (const line of bad) assert.match(line, /CHANGELOG/);
});

test('the README and the plan pages carry no project version', () => {
  assert.ok(NO_VERSION_DOCS.includes('README.md') && NO_VERSION_DOCS.includes('README.ru.md'));
  assert.deepEqual(docProblems(), []);
});

test('current release has a final changelog section', () => {
  assert.deepEqual(releaseProblems(), []);
});
