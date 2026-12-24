// @vitest-environment jsdom
import { describe, expect, it } from "vitest";
import type { Ui } from "./ctx";
import { t } from "./i18n";
import { makeDock } from "./layout";

describe("the sound dock", () => {
  it("fills the seek bar to the end when a sound has finished", () => {
    const { dock, audio } = makeDock({ tr: (k: never) => t("en", k) } as unknown as Ui);
    Object.defineProperty(audio, "duration", { value: 7.4, configurable: true });
    Object.defineProperty(audio, "ended", { value: true, configurable: true });
    audio.currentTime = 6.9;
    audio.dispatchEvent(new Event("ended"));
    const seek = dock.querySelector<HTMLInputElement>(".dock-seek")!;
    expect(Number(seek.value)).toBe(Number(seek.max));
    expect(dock.querySelector(".dock-time")?.textContent).toBe("0:07.40 / 0:07.40");
  });
});
