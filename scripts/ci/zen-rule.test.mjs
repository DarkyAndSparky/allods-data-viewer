// "Viewer only" mode hides everything in a preview except the picture, stage and video. The Hex
// workspace (`.hx`) must stay visible: with the plain rule it was an empty pane.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';

test('viewer-only mode keeps the Hex workspace', () => {
  const css = readFileSync(new URL('../../web/src/style.css', import.meta.url), 'utf8');
  const rule = css.split('\n').find((l) => l.startsWith('main.split.zen .fill > :not('));
  assert.ok(rule, 'the viewer-only hiding rule exists');
  assert.ok(rule.includes(':not(.hx)'), 'the rule excludes .hx');
  assert.ok(!css.includes('main.split.zen .adv-hex-workspace'), 'no weaker special case for the workspace');
});
