import { save, saved } from "./state";

/** Applies the remembered volume to a media element and remembers every later change. */
export function rememberVolume(a: HTMLMediaElement): void {
  const v = Number(saved("adv.volume"));
  if (saved("adv.volume") !== null && Number.isFinite(v) && v >= 0 && v <= 1) a.volume = v;
  a.muted = saved("adv.muted") === "1";
  a.addEventListener("volumechange", () => {
    save("adv.volume", String(a.volume));
    save("adv.muted", a.muted ? "1" : "0");
  });
}
