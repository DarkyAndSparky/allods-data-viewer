// @vitest-environment jsdom
import apiSource from "./api.ts?raw";
import rustSource from "../../crates/desktop/src/commands.rs?raw";
import { describe, expect, it } from "vitest";

const called = new Set<string>();
for (const m of (apiSource as string).matchAll(/invoke<[^>]*(?:<[^>]*>[^>]*)*>\(\s*"([a-z_]+)"/g)) called.add(m[1] ?? "");

const registered = new Set<string>();
const block = /generate_handler!\[([\s\S]*?)\]/.exec(rustSource as string)?.[1] ?? "";
for (const m of block.matchAll(/[a-z_][a-z_0-9]*/g)) registered.add(m[0]);

describe("the page and the Tauri backend agree", () => {
  it("finds the commands on both sides", () => {
    expect(called.size).toBeGreaterThan(30);
    expect(registered.size).toBeGreaterThan(30);
  });

  it("every command the page invokes is registered in generate_handler!", () => {
    for (const name of called) expect(registered.has(name), `${name} is invoked but not registered`).toBe(true);
  });
});
