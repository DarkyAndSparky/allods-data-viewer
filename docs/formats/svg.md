# SVG: safe viewing

Status: `verified` (the behaviour of the sanitizer is checked by tests; display in the browser and in `adv-desktop` on Windows is not checked).

There are no game `.svg` files in the samples; a file can come from a mod or from the user, so it is treated as untrusted. Implementation: `crates/core/src/svg.rs`.

Order: the file is read by a small XML parser; then a **new document is written** from allowed elements, attributes and values only (an allow-list). Everything else is cut out and counted; the user is shown what was removed. A file that does not parse (unclosed tags, a DOCTYPE with a subset or entities, a root that is not `svg`, nesting deeper than 128, more than 200000 elements, more than 4 MiB) is not shown as a picture but opened as text.

Allowed: shapes, text, groups, `defs`, `symbol`, `use` (only `#fragment`), gradients, `pattern`, `clipPath`, `mask`, `marker`, `filter` and the safe primitives (`feGaussianBlur`, `feOffset`, `feColorMatrix` and others), `image` only with `data:image/png|jpeg|gif|webp;base64`. Forbidden: `script`, `foreignObject`, `animate`/`set`, `style`, `a`, `iframe`, `on*` handlers, external references, `url()` that is not `#fragment`, `javascript:`, `expression(`, `@import`.

Second line of defence: the clean copy is drawn through `<img>` (a blob of `image/svg+xml`); in that mode the browser does not run scripts and does not load external resources.
