# Status
Read this first, to continue without opening the whole project again. Keep it under one page: replace old text, do not add a history.

Only facts: what was approved, done and measured. The reviewer reads it, so leave out opinions about the code.

- Updated: 2027-01-01
- Start commit: def5647
- Version ID now: 5d9057a025
- Version ID that passed the review: none (488fbb8bc8 reviewed: 0 Critical, 0 Major, 15 Minor, 10 Observations)
- Version ID that passed the tests:


## Current task
Version 0.2.4, approved by the owner: the PDF export of `Chart2D` is vector; the one of `Scene3D` stays a picture. Both always use the Classic light colours (the app's fonts and sizes stay). No public API change. New dependencies `pdf-writer` 0.16, `subsetter` 0.2.6 (without variable fonts) and `skrifa` 0.49 (the version egui already uses), approved as option A.

- Chart: in the frame after the click, the chart is drawn in Classic light, on the CPU (no GPU series) and without hover or buttons; its shapes on its layer are recorded and written as PDF paths and text (fonts embedded as subsets, Identity-H, with a map back to characters). It shows in Classic light on screen for that frame.
- 3D: the screenshot frame is drawn with the Classic light palette; the scene is rebuilt for it.
- Not in a chart's PDF: GPU paint callbacks, colour emoji; images are not detected (drawn as their plain fill).

Not built yet after the fix of 3 compile errors (first build by the owner: `match` arms in `ExportTheme::end`, `ByteIndex` in the section lookup, `Shape::Clear` not handled). Not reviewed, not tested. `Cargo.lock` gets the new crates at the first build.


## Files that matter now
Path and lines | What it does
:--|:--
`src/vector_pdf.rs` | New: shapes to vector PDF, font subsets
`src/overlay.rs` (`ExportContent`, `PdfExport::load`, `record`, `next_shape`, `corner_buttons`) | Picture or shapes; no screenshot for charts
`src/theme.rs` (`ExportTheme`) | Classic light while a view is exported
`src/charts.rs` (`Chart2D::show`) | Export theme, no GPU series while capturing, recording after the legend
`src/scene/view.rs` (`Scene3D::show`) | Export theme for the screenshot frame
`src/utils/constants.rs` (VECTOR PDF) | `PDF_CIRCLE_CONTROL`, `PDF_GLYPH_UNITS`, `PDF_FONT_STEM_V`
`docs/references.md` | New: `ISO32000` (unverified)
`Cargo.toml`, `Cargo.lock` | Version 0.2.4, dependencies
`README.md`, `DEVELOPERS.md` | Export described


## Next
1. Owner: run `build`, `lint` and `doc`. Then export each chart of the gallery in dark mode and with the Warm preset: the PDF must be in Classic light, stay sharp at 800 % zoom, and its text must be selectable and searchable; export a 3D view: a picture in Classic light.
2. Owner: `docs/PROJECT.md` is read-only for the agent; the proposed lines are in the answer of this task.


## Open questions for the owner
- macOS is in the docs but not tested.
