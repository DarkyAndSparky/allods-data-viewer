---
name: research-note
description: Investigate a question against primary sources and capture findings as a Markdown note in docs/ (TOOLS-STUDY, REFERENCES, formats).
---
Method adapted from Matt Pocock's research skill (MIT, 2026), adapted to this repo's doc conventions.

Investigate against primary sources — official docs, source code of reference projects (BUILDS\adv-ref), specs, hex dumps the maintainer provides — not secondary write-ups. Follow every claim back to what owns it; if only a secondary source is available, say so and lower the claim's confidence.

Write findings where the repo keeps them: tool studies in docs/reference/tools-study.md, license/source pointers in docs/REFERENCES.md, format facts in docs/formats/<format>.md with per-claim status. Every claim carries its source (path or URL) and a status word (`verified`, `draft`, `unknown`) exactly as `format-note` defines. Quote at most a few identifying bytes from game data; never paste game content or GPL/AGPL code into notes.

Separate what was checked from what was assumed: end the note with "open questions" for the maintainer. Long scans follow the workspace rules — sample first, background run with a progress file, one client per job.

For a big study, run it as a background agent with a fresh context and deliver the single Markdown note; keep the main session free. Do not invent versions, offsets or dates; an unknown stays `unknown`.
