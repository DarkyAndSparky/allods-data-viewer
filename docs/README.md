# Documentation map

Documents are English. Frozen history and a few translations are exceptions, listed at the end.

| Where | What | Kind |
|---|---|---|
| [ROADMAP.md](ROADMAP.md) | the live plan: work queue, milestones, what waits for the owner | plan |
| [STATUS.md](STATUS.md) | what works today, per area; clients; codecs; CLI against app | state |
| [CHANGELOG.md](CHANGELOG.md) | the only history of versions, with what was and was not verified | history |
| [adr/README.md](adr/README.md) | decision log (the ADR files are in the same folder) | decisions |
| [ARCHITECTURE.md](ARCHITECTURE.md) | crates, stack, core rules | design |
| [BACKLOG.md](BACKLOG.md) | ideas not in a sprint yet (CLI, game-tooling features) | plan |
| [office-preview.md](office-preview.md), [pdf-preview.md](pdf-preview.md), [standalone-media.md](standalone-media.md) | PDF and Office document previews; standalone audio/video playback and their limits | reference |
| [HEX-VIEWER.md](HEX-VIEWER.md) | Binary Workbench: paging, search, checksums, marks, data templates, bitmap, compare, editing a copy; bounded reads and the rules for HEX work | reference |
| [CLI.md](CLI.md) | the `adv` command line: every command, input, output, flags, exit codes | reference |
| [guide/](guide/) | [install.md](guide/install.md) (install and build), [interface.md](guide/interface.md) (the window), [verify-a-build.md](guide/verify-a-build.md) (checks on your machine), [samples.md](guide/samples.md) (which samples are needed) | how-to |
| [formats/](formats/README.md) | one note per file format, with a status for every statement | specification |
| [SUPPORTED-VERSIONS.md](SUPPORTED-VERSIONS.md), [formats/client-versions.md](formats/client-versions.md) | what works on which client generation; the per-build inventory of all known builds | state |
| [REFERENCES.md](REFERENCES.md) | projects we studied, links, licences, how each may be used | references |
| [reference/tools-audit.md](reference/tools-audit.md), [tools-study.md](reference/tools-study.md) | audit of community tools (reference material) | references |
| [DEPENDENCIES.md](DEPENDENCIES.md), [THIRD-PARTY.md](THIRD-PARTY.md) | decision log of libraries; the generated licence table | dependencies |
| [SECURITY-AND-QUALITY.md](SECURITY-AND-QUALITY.md), [../SECURITY.md](../SECURITY.md) | threat model, limits, tests; how to report a problem | security |
| [engineering/WORKFLOW.md](engineering/WORKFLOW.md), [VERSIONING.md](VERSIONING.md) | rules for contributors and AI agents; version numbers | process |
| [archive/](archive/README.md) | frozen old plans and audits, kept in their original language (Russian) | archive |

Exceptions to "English only": the archive (frozen); `../README.ru.md` and `guide/install.ru.md` (Russian translations, kept for
the maintainer; the English files are the source); the interface strings in `web/src/i18n-en.ts` and `i18n-ru.ts` (Russian and
English by design).
