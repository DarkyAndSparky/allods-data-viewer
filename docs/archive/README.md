# Archive

Frozen documents. They are kept for their history and for design text that later work may need; they are not
updated. The live plan is [../ROADMAP.md](../ROADMAP.md), the state is [../STATUS.md](../STATUS.md), the decisions are
[../adr/README.md](../adr/README.md). Most of these files are in Russian (translation is task Q-10 of the roadmap).

| File | What it was | Date of its last real update | Where its content went |
|---|---|---|---|
| `ROADMAP-DETAILED.md` | milestone scopes, acceptance criteria, UI layout, CLI sketch, tests, legal, risks, release | 2026-11-19 (status of 0.1.45) | milestones and "done when": roadmap section 3; the CLI sketch: `../CLI-AND-APP.md`; legal and risks: ADR-0001 to 0003 and `../SECURITY-AND-QUALITY.md` |
| `SPEC-audit-and-modding.md` | audit blocks A (hardening), B (facts from reference projects), C (writing and modding) with designs | 2026-11-20 | status of A, B, C items: roadmap sections 2 and 3 (tracks R, Q); the designs of C-01 to C-08 are the starting text for track R |
| `GAPS.md` | audit of version 0.1.0 (G-01 to G-23) plus the six bugs of 2026-12-02 | 0.1.0, bugs table 0.1.96 | open rows: roadmap Q-4, Q-5, Q-6, Q-8; the six bugs: CHANGELOG 0.1.93 |
| `FORMATS-PLAN.md` | plan per format; says that `docs/formats` wins on any disagreement | 2026-11 | `../formats/README.md` holds the format index and statuses |
| `DECISIONS.md` | decision log D-001 to D-018, open questions Q-01 to Q-11, milestone status of 0.1.33 | 2026-11 | decisions: `../adr/README.md`; open questions: roadmap section 6 and `../adr/README.md` |
| `CORE-DESIGN.md` | module layout of the core (M0), key types, error table, rules of the virtual file system | 2026-11 (M0) | the rules that the code follows are in `../ARCHITECTURE.md` (section "Core rules"); the sketch of types and the module tree were never implemented as written |
| `CLI-AND-APP.md` | the CLI and the app: proposed commands (many never built) and a first list of implemented ones | 0.1.93 | replaced by `../CLI.md` (what exists, checked by running it); the proposed commands that are still wanted are roadmap items (`adv pack` R-2, `adv verify-roundtrip` R-3, `adv doctor` D-3, `adv audio scan` A-1) |
| `SAMPLES-ANALYSIS.md` | analysis of the first sample set | 2026-11 | facts went into `../formats/` |

`PORTING-PLAN.md` was moved here earlier; its English successor is `../reference/tools-audit.md`. `CLIENTS.md` was moved here on 2026-12-23
(replaced by `../formats/client-versions.md`). Not archived yet, still live:
`../reference/tools-study.md`, `../SAMPLES_REQUEST.md`, `../COLLECT-SAMPLES.md`, `../SECURITY-AND-QUALITY.md`.
