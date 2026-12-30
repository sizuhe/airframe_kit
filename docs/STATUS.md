# Status
Read this first, to continue without opening the whole project again. Keep it under one page: replace old text, do not add a history.

Only facts: what was approved, done and measured. The reviewer reads it, so leave out opinions about the code.

- Updated: 2026-12-30
- Start commit: 52624ba (fixes of the review; the review itself started at ee287df)
- Version ID now: not recorded (the shell sandbox fails with `apply-seccomp ... CAP_SYS_ADMIN`; the owner runs `ai_tool.py` in a terminal)
- Version ID that passed the review: none (488fbb8bc8 reviewed: 0 Critical, 0 Major, 15 Minor, 10 Observations, `ai/work/REVIEW.md`)
- Version ID that passed the tests:


## Current task
Version 0.2.1, approved by the owner: `.size(Size)` on `Toggle` and `Segmented`, on the `Button` scale (22 / 28 / 34 px), default `Size::Medium` like `Button` (visible change: Toggle was 24 px, Segmented about 30 px outer). For `Segmented` the size is the outer height of the pill. `TOGGLE_HEIGHT` and `SEGMENTED_HEIGHT` removed, no new constants. `Segmented::full_width` (equal segments) already existed. Gallery: "Sizes" card on the Buttons page. Done, not built, not reviewed, not tested.

Before it, also not built: fixes of the review of 488fbb8bc8 (P1 docs, P3, P6, P8, P11, P12, S2, S10, version 0.2.0).


## Files that matter now
Path and lines | What it does
:--|:--
`src/buttons.rs` (`Size`, `Toggle`) | `Size::height` / `text_size` now `pub(crate)`; `Toggle::size`
`src/navigation.rs` (`Segmented`) | `Segmented::size`; segment height = outer height − 2 × (margin + border)
`examples/gallery.rs` (`buttons`) | "Sizes" card: Button, Toggle, Segmented per size
`Cargo.toml:3` | Version 0.2.1; pushing it to `master` makes `.github/workflows/tag.yml` create `v0.2.1`
`src/utils/constants.rs` | Renamed `WINDOW_SIZE_DEFAULT`, `WINDOW_MIN_SIZE_DEFAULT`, `CAMERA_YAW_DEFAULT`, `CAMERA_PITCH_DEFAULT`; unit of `SCENE_ZOOM_SPEED`
`src/app_window.rs`, `src/scene/camera.rs` | Only users of the renamed constants found (not confirmed by a build)
`src/lib.rs:3`, `src/bars.rs`, `src/icons.rs`, `src/theme.rs`, `src/window/mod.rs`, `src/navigation.rs` (`Logo`), `src/scene/gpu.rs` (`shared_state`) | Doc comments fixed (S2)
`README.md`, `DEVELOPERS.md` | Release steps with the tag workflow, example tag, bench `--release`, platform notes, workflow in the layout
`.gitignore` | Template entries for other languages removed (P11)


## Done
- Version 488fbb8bc8, run by the owner on 2026-12-30: `build`, `lint` (0 warnings) and `doc` pass. `test` runs 0 tests: all 21 doc tests are `ignore`.
- Review fixes above; not built.
- S12: the `bytemuck` `derive` feature is used (`Vertex`, `Segment`, `Dot` in `src/scene/primitives.rs`), so it stays.


## Next
1. Owner: run `build`, `lint`, `doc` and `fix 52624ba`, then check the "Sizes" card in the gallery.
2. Later, as separate tasks: P4, P5 (bug fixes); S9 (unit tests); S1, S3 to S8 (formatting and renames); P7, P9, P10, P13, S11.


## Open questions for the owner
- The shell sandbox stops every command (AppArmor user namespace restriction suspected).
- macOS is in the docs but not tested.
