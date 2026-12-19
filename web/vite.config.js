// The console test reads docs/CLI.md (outside web/) with `?raw`; Vite must be allowed to serve it.
export default {
  server: { fs: { allow: [".."] } },
};
