#!/usr/bin/env node
// Does the CLI reference describe every command of the tool? (the drift test of roadmap D-1).
// Reads the top-level variants of `enum Command` in crates/cli/src/lib.rs, turns each name
// into its kebab-case form and requires a `docs/CLI.md` section header for it: a header is a
// line `### `adv ...`` whose text after `adv ` starts with `kebab` followed by end, space or
// `<` (grouped commands are named by their group: `adv audio list ...` covers `audio`).
//
//   node scripts/ci/check-cli-docs.mjs   (exit 1 lists the missing ones; runs in check-repo)
import { readFileSync } from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..', '..');
const src = readFileSync(path.join(root, 'crates', 'cli', 'src', 'lib.rs'), 'utf8');

const block = /(?:^|\n)pub enum Command \{([\s\S]*?)\n\}\n/.exec(src)?.[1];
if (!block) {
  console.error('check-cli-docs: cannot find `enum Command` in crates/cli/src/lib.rs');
  process.exit(2);
}
const kebab = (name) => name.replaceAll(/([a-z0-9])([A-Z])/g, '$1-$2').toLowerCase();
const variants = [...block.matchAll(/\n    (\w+) \{|\n    (\w+) \(/g)]
  .map((m) => m[1] ?? m[2])
  .filter((n) => n !== 'Help');

const doc = readFileSync(path.join(root, 'docs', 'CLI.md'), 'utf8');
// The section headers, as plain strings: everything between the backticks of a `### `adv` line.
const headers = [...doc.matchAll(/^#{2,3} `(adv[^`]*)`/gm)].map((m) => m[1]);
const covered = (k) =>
  headers.some((h) => {
    const rest = h.slice(4); // after "adv "
    return rest === k || rest.startsWith(`${k} `) || rest.startsWith(`${k}<`);
  });

const missing = variants.filter((v) => !covered(kebab(v)));
if (missing.length > 0) {
  console.error(
    'check-cli-docs: commands without a section in docs/CLI.md:\n' +
      missing.map((v) => `  ${v} -> \`adv ${kebab(v)}\``).join('\n'),
  );
  process.exit(1);
}
console.log(`check-cli-docs: ok (${variants.length} commands documented)`);
