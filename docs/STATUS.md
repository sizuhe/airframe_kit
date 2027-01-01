# Status
Read this first, to continue without opening the whole project again. Keep it under one page: replace old text, do not add a history.

Only facts: what was approved, done and measured. The reviewer reads it, so leave out opinions about the code.

- Updated: 2026-12-31
- Start commit: a9490dc
- Version ID now: b08158024e
- Version ID that passed the review: none (488fbb8bc8 reviewed: 0 Critical, 0 Major, 15 Minor, 10 Observations)
- Version ID that passed the tests:


## Current task
Version 0.2.3, approved by the owner:
- `Chart2D::cursor(x)`: vertical line across the whole height (egui_plot `VLine`), accent colour, `CHART_CURSOR_WIDTH`; last call wins; NaN or infinite draws nothing; it widens the automatic x range to stay in view.
- `Chart2D::span(label, start, end)`: shaded range of x (egui_plot `Span`), accent tint `CHART_SPAN_ALPHA`, label at the top; several allowed; ends in any order; NaN or infinite skipped; does not change the range.
- Both: under the data, no legend entry, no hover, kept in the PDF export. No colour option (owner's decision).
- `IconButton::enabled(bool)`, default true: greyed with the theme's disabled alpha (icon and fill), no click and no hover fill; the tooltip still shows.
- Gallery: span and fixed cursor on "Line and scatter" (a cursor following the playback would not move on the Charts page); a disabled icon button on the Buttons page.

Done, not built, not reviewed, not tested.


## Files that matter now
Path and lines | What it does
:--|:--
`src/charts.rs` (`MarkedSpan`, `Chart2D::cursor`, `span`, start of `show`) | Cursor and spans
`src/buttons.rs` (`IconButton`) | `enabled` field, method and drawing
`src/utils/constants.rs` (CHART) | `CHART_CURSOR_WIDTH`, `CHART_SPAN_ALPHA`
`examples/gallery.rs` (`buttons`, `charts`) | Examples
`Cargo.toml:3`, `Cargo.lock` | Version 0.2.3
`DEVELOPERS.md`, `README.md` | Charts, buttons and checks


## Next
1. Owner: run `build`, `lint` and `doc`, then check the gallery: on "Line and scatter", the "Interior" span (−200 to 200 mm) and the cursor at 300 mm, neither in the legend nor hovered, both in the PDF; on Buttons, the disabled cube icon is grey, does not react to clicks and shows "Disabled".


## Open questions for the owner
- macOS is in the docs but not tested.
