import "./style.css";
import { start } from "./app";
import { attachWorkDir } from "./workdir";

const host = document.querySelector<HTMLDivElement>("#app");
if (host) {
  // Join the work folder that the console and `adv` share (a file next to the program).
  void start(host, import.meta.env.BASE_URL).then((app) => (app.api ? attachWorkDir(app.api) : undefined));
}
