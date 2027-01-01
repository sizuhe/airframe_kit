# Status
Read this first, to continue without opening the whole project again. Keep it under one page: replace old text, do not add a history.

Only facts: what was approved, done and measured. The reviewer reads it, so leave out opinions about the code.

- Updated: 2026-12-31
- Start commit: e7d297e
- Version ID now: 464a905f85
- Version ID that passed the review: none (488fbb8bc8 reviewed: 0 Critical, 0 Major, 15 Minor, 10 Observations)
- Version ID that passed the tests:


## Current task
Version 0.2.2, approved by the owner: `PlaybackControls` gets `.speeds(&[f64])` (speeds of the picker \[simulation seconds per real second\], default 0.1, 0.25, 0.5, 1, 2, 4) and `.id_salt(...)` (default `PLAYBACK_ID`), and the speed is clamped: negative, NaN and infinite speeds become 0, in `Playback::advance` and in the picker; at speed 0 playback pauses: `advance` sets `playing` to false, and Play does not start it (R01). English-only texts stay as they are (owner's decision). Done, not built, not reviewed, not tested.

Before it, also not built: version 0.2.1 (`.size(Size)` on `Toggle` and `Segmented`) and the fixes of the review of 488fbb8bc8.


## Files that matter now
Path and lines | What it does
:--|:--
`src/scene/playback.rs` | `clamp_speed`, `Playback::advance`, `PlaybackControls::speeds` and `id_salt`
`DEVELOPERS.md` ("3D views") | Documents `.speeds(...)`, the clamp, `.unit(...)` and `.id_salt(...)`
`src/utils/constants.rs` (PLAYBACK) | `PLAYBACK_ID` (new), `PLAYBACK_SPEEDS`


## Done
- Version 488fbb8bc8, run by the owner on 2026-12-30: `build`, `lint` (0 warnings) and `doc` pass. `test` runs 0 tests: all 21 doc tests are `ignore`.
- Review fixes above; not built.
- S12: the `bytemuck` `derive` feature is used (`Vertex`, `Segment`, `Dot` in `src/scene/primitives.rs`), so it stays.


## Next
1. Owner: run `build`, `lint`, `doc` and `fix 52624ba`, then check the "Sizes" card and the 3D page of the gallery (the speed picker still lists 0.1× to 4×, and play / pause and the speeds work).
2. Later, as separate tasks: P4, P5 (bug fixes); S9 (unit tests); S1, S3 to S8 (formatting and renames); P7, P9, P10, P13, S11.


## Open questions for the owner
- macOS is in the docs but not tested.
