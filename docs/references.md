# References
Sources of the values and formulas in this project. The code cites them by key.


## Active
### ISO32000
ISO 32000-1:2008, *Document management — Portable document format — Part 1: PDF 1.7*. ISO.

- Used for: units of glyph space in the vector PDF export (font widths and bounding boxes per 1000 units of text space), Type 0 fonts with Identity-H encoding, and the six-letter tag of fonts embedded as subsets.
- Values: 1000 glyph units per unit of text space.
- Place: section 9 "Text", place not checked.
- Status: unverified


### XDGPORTAL
XDG Desktop Portal, *Settings* interface (`org.freedesktop.portal.Settings`). Flatpak project. https://flatpak.github.io/xdg-desktop-portal/docs/doc-org.freedesktop.portal.Settings.html

- Used for: the light / dark mode preferred by the Linux desktop, which "System" follows (winit does not report it on Linux).
- Values: key `color-scheme` in the namespace `org.freedesktop.appearance`, type `u`: 0 no preference, 1 prefer dark, 2 prefer light; unknown values count as 0. `ReadOne()` was added in version 2 of the interface; `Read()` is deprecated.
- Place: "Settings" section (the `color-scheme` key) and "Methods" section (`Read`, `ReadOne`).
- Status: checked on 2027-01-01 (online page, no version number)


## Not used
