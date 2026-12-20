#!/usr/bin/env node
// Is every source file the build needs really tracked by Git? (the DAS-Forge pattern,
// scripts/check-tracked.mjs). The incident this guards against, which happened twice on
// 2026-12-15: a new file existed on disk, was never `git add`-ed, silently missed a diff,
// and a build broke with "cannot find module".
//
//   node scripts/ci/check-tracked.mjs   (exit 1 on a finding; also runs in check-repo)
//
// In a checkout, no source file in the source folders may be IGNORED or simply untracked
// while present on disk. Untracked-but-new is the pre-commit state of the maintainer's
// working copy, so untracked files are only listed when CHECK_TRACKED_STRICT is set.
import { readdirSync, existsSync, statSync } from 'node:fs';
import { execFileSync } from 'node:child_process';
import { join, relative, sep } from 'node:path';
import { fileURLToPath } from 'node:url';
import path from 'node:path';

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..', '..');
const SKIP_DIR = new Set(['.git', 'target', 'node_modules', 'dist', '.zcode', 'coverage', 'gen']);
const SOURCE_EXT = /\.(?:rs|toml|js|mjs|cjs|ts|json|md|html|css|ps1|sh|yml|yaml|svg)$/i;
const DIRS = ['crates', 'docs', 'scripts', 'web/src', 'web/scripts', '.github', '.claude'];

function walk(dir, out = []) {
  if (!existsSync(dir)) return out;
  for (const e of readdirSync(dir, { withFileTypes: true })) {
    if (SKIP_DIR.has(e.name)) continue;
    const p = join(dir, e.name);
    if (statSync(p).isDirectory()) walk(p, out);
    else if (SOURCE_EXT.test(e.name)) out.push(relative(root, p).split(sep).join('/'));
  }
  return out;
}

let listed;
try {
  listed = execFileSync('git', ['ls-files'], { cwd: root, encoding: 'utf8', stdio: ['ignore', 'pipe', 'ignore'] });
} catch {
  // An unpacked archive has no .git: there is nothing to compare the files with.
  console.log('check-tracked: skipped (not a git repository)');
  process.exit(0);
}
const tracked = new Set(listed.split('\n'));
const problems = [];
const untracked = [];
for (const f of walk(root)) {
  if (tracked.has(f)) continue;
  let ignored = false;
  try {
    execFileSync('git', ['check-ignore', '-q', f], { cwd: root });
    ignored = true;
  } catch {
    ignored = false;
  }
  if (ignored) problems.push(`${f}: present on disk but IGNORED by .gitignore`);
  else untracked.push(`${f}: present on disk but not tracked (git add -N it before a diff)`);
}
if (process.env.CHECK_TRACKED_STRICT) problems.push(...untracked);
for (const p of problems) console.error(p);
if (problems.length > 0) {
  console.error(`${problems.length} file(s) are ignored but needed; fix .gitignore or move them`);
  process.exit(1);
}
if (!process.env.CHECK_TRACKED_STRICT) {
  if (untracked.length > 0) console.log(`note: ${untracked.length} untracked file(s); set CHECK_TRACKED_STRICT=1 to fail on them`);
}
console.log('check-tracked: ok');
