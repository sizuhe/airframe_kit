# Decisions
A decision record explains why something important was built one way and not another. Without it, a new session can "fix" something that was done on purpose.

Use one file per decision, numbered in order: `001-serial-protocol.md`, `002-storage-format.md`. An agent proposes them and the owner accepts them. An accepted record is not rewritten: a new one replaces it.


## List
Add one line for each accepted decision. The agents use this list to find them.

File | Decision | Status
:--|:--|:--
[001-dock-group-only-dock.md](001-dock-group-only-dock.md) | Every dock belongs to a `DockGroup`; `Dock` is removed (0.3.0) | accepted


## Text to copy into a new file
```markdown
# 001 Title of the decision
- Status: proposed / accepted by the owner / replaced by 002
- Date:


## Problem


## Decision and reason


## Alternatives and why not


## What gets worse
```
