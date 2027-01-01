//! [`DockGroup`]: docks whose panels the user moves to each other, also to a dock on another page, or pops out to their own window, where they are still docked.
//!
//! Each dock works as an `egui_dock` dock: drag a tab to stack it with other tabs or to split a panel, and drag the gaps to resize. Right-clicking a tab opens "Move to" (the other docks and the open windows, named automatically) and, when the panel is away from its first place, "Reset". The arrow at the right end of each tab bar pops the shown panel out to its own window, which holds a dock of its own: more panels can be moved into it and rearranged there.
//!
//! ```ignore
//! fn panels() -> DockGroup<Panel> {
//!   DockGroup::new("main")
//!     .dock(Page::Charts, DockLayout::new(vec![Panel::Signal, Panel::Notes]))
//!     .dock(Page::Simulation, DockLayout::new(vec![Panel::Profile]))
//! }
//! // In a page:
//! panels().show(ui, Page::Charts, |panel| panel.title().into(), |ui, panel| self.draw_panel(ui, panel));
//! // Once per frame, after the pages:
//! panels().show_windows(ui.ctx(), |panel| panel.title().into(), |ui, panel| self.draw_panel(ui, panel));
//! ```
//!
//! Airframe keeps the docks and the windows in egui's memory while the app runs (not between runs), so the app keeps no state for them and its drawing closure can use the app freely. [`DockGroup::docking`] locks every dock of the group, and [`DockGroup::reset`] puts every panel back where it started. A single dock is a group with one dock.



use std::any::type_name;
use std::hash::{DefaultHasher, Hash, Hasher};

use eframe::egui;
use egui::{
  Align, Align2, Context, Id, Layout, Pos2, Rect, RichText, Sense, Stroke, StrokeKind, TextStyle, Ui, UiBuilder, Vec2, ViewportBuilder, ViewportClass, ViewportId, WidgetText,
};
use egui_dock::{Node, NodeIndex, NodePath, TabIndex};

use crate::buttons::IconButton;
use crate::choice::Choice;
use crate::dock::{DockLayout, show_clipped, style};
use crate::icons::{ARROW_COUNTER_CLOCKWISE, ARROW_SQUARE_OUT};
use crate::navigation::MenuItem;
use crate::theme::{Theme, palette};
use crate::utils::constants::{
  BORDER_WIDTH, DOCK_EMPTY_NOTE, DOCK_MENU_MOVE_TO, DOCK_MENU_NO_TARGET, DOCK_MENU_RESET, DOCK_POP_OUT_INSET, DOCK_POP_OUT_TOOLTIP, DOCK_WINDOW_MIN_SIZE, DOCK_WINDOW_PREFIX,
};





// ==================== FUNCTIONS ====================
/// Hash of a panel, which names it in egui's ids without needing `Debug`. `DefaultHasher::new` has fixed keys, so it is the same in every frame.
fn hash_panel(panel: &impl Hash) -> u64 {
  let mut hasher = DefaultHasher::new();
  panel.hash(&mut hasher);
  hasher.finish()
}


/// Title of a window: the title of its first panel, and how many more it holds.
fn make_window_title<Panel>(layout: &DockLayout<Panel>, title: &mut impl FnMut(&Panel) -> String) -> String {
  let mut tabs = layout.iter_all_tabs();
  let Some((_, first)) = tabs.next() else {
    return String::new();
  };
  let first = title(first);
  let others = tabs.count();
  if others == 0 {
    first
  } else {
    format!("{first} +{others}")
  }
}


/// Whether a dock or window holds no panel.
fn is_layout_empty<Panel>(layout: &DockLayout<Panel>) -> bool {
  layout.iter_all_tabs().next().is_none()
}


/// Where `panel` is in `layout`: its part of the dock, its place among the tabs there, and the direction of every split above it (`true`: side by side).
fn find_position<Panel: PartialEq>(layout: &DockLayout<Panel>, panel: &Panel) -> Option<(NodeIndex, usize, Vec<bool>)> {
  let path = layout.find_tab(panel)?;
  let tree = layout.main_surface();
  let mut splits = Vec::new();
  let mut node = path.node;
  while let Some(parent) = node.parent() {
    splits.push(tree[parent].is_horizontal());
    node = parent;
  }
  Some((path.node, path.tab.0, splits))
}


/// Whether `node` is `ancestor` or one of its children, at any depth.
fn is_under(mut node: NodeIndex, ancestor: NodeIndex) -> bool {
  loop {
    if node == ancestor {
      return true;
    }
    match node.parent() {
      Some(parent) => node = parent,
      None => return false,
    }
  }
}


/// Smallest part of the dock that holds all of `nodes`.
fn find_common_ancestor(nodes: &[NodeIndex]) -> Option<NodeIndex> {
  let (&first, others) = nodes.split_first()?;
  let mut common = first;
  for &other in others {
    let mut other = other;
    // The parent always has the smaller index, so the deeper one climbs until they meet.
    while common != other {
      if common.0 > other.0 {
        common = common.parent().unwrap_or(NodeIndex::root());
      } else {
        other = other.parent().unwrap_or(NodeIndex::root());
      }
    }
  }
  Some(common)
}


/// Puts `panel` back where it was in `start`, as near as the present layout allows: among the tabs it started with if any of them is still there (after those that were before it); else split again, on its first side and with its first size, next to the panels that shared its first split; else in the first part of the dock.
fn restore<Panel: Clone + PartialEq>(layout: &mut DockLayout<Panel>, start: &DockLayout<Panel>, panel: Panel) {
  let Some(start_path) = start.find_tab(&panel) else {
    layout.push_to_first_leaf(panel);
    return;
  };
  let tree = start.main_surface();

  // Among the tabs it started with: after the last one that was before it, or else before the first one that was after it.
  if let Some(tabs) = tree[start_path.node].tabs() {
    let (before, after) = (&tabs[..start_path.tab.0], &tabs[(start_path.tab.0 + 1)..]);
    let companion = tabs.iter().filter(|companion| **companion != panel).find_map(|companion| layout.find_tab(companion));
    if let Some(path) = companion
      && let Ok(leaf) = layout.leaf_mut(NodePath::new(path.surface, path.node))
    {
      let index = leaf
        .tabs
        .iter()
        .rposition(|tab| before.contains(tab))
        .map(|last_before| last_before + 1)
        .or_else(|| leaf.tabs.iter().position(|tab| after.contains(tab)))
        .unwrap_or(leaf.len());
      leaf.insert_tab(TabIndex(index), panel);
      leaf.active = TabIndex(index);
      return;
    }
  }

  // Next to what shared a split with it, from the nearest split up.
  let mut node = start_path.node;
  while let Some(parent) = node.parent() {
    let sibling = if node.is_left() {
      parent.right()
    } else {
      parent.left()
    };
    let relatives: Vec<NodeIndex> = start
      .iter_all_tabs()
      .filter(|(path, _)| is_under(path.node, sibling))
      .filter_map(|(_, relative)| layout.find_tab(relative))
      .map(|path| path.node)
      .collect();
    if let Some(target) = find_common_ancestor(&relatives) {
      let surface = layout.main_surface_mut();
      match &tree[parent] {
        Node::Horizontal(split) if node.is_left() => {
          surface.split_left(target, split.fraction, vec![panel]);
        }
        Node::Horizontal(split) => {
          surface.split_right(target, split.fraction, vec![panel]);
        }
        Node::Vertical(split) if node.is_left() => {
          surface.split_above(target, split.fraction, vec![panel]);
        }
        Node::Vertical(split) => {
          surface.split_below(target, split.fraction, vec![panel]);
        }
        _ => layout.push_to_first_leaf(panel),
      }
      return;
    }
    node = parent;
  }
  layout.push_to_first_leaf(panel);
}


/// Whether `panel`, in its first dock, is away from the place "Reset" would give it: it is taken out of a copy of the layout and put back, and the two places are compared. So a panel that only shifted because another one left is not "moved".
fn is_away_from_start<Panel: Clone + PartialEq>(layout: &DockLayout<Panel>, start: &DockLayout<Panel>, panel: &Panel) -> bool {
  let mut restored = layout.clone();
  let Some(path) = restored.find_tab(panel) else {
    return false;
  };
  restored.remove_tab(path);
  restore(&mut restored, start, panel.clone());
  find_position(layout, panel) != find_position(&restored, panel)
}


/// What an empty dock shows in its place: where its panels can come from.
fn show_empty(ui: &mut Ui) {
  let colors = palette(ui);
  let theme = Theme::get(ui.ctx());
  let (rect, _) = ui.allocate_exact_size(ui.available_size(), Sense::hover());
  ui.painter().rect_stroke(rect, theme.radius, Stroke::new(BORDER_WIDTH, colors.border), StrokeKind::Inside);
  let font = TextStyle::Body.resolve(ui.style());
  ui.painter().text(rect.center(), Align2::CENTER_CENTER, DOCK_EMPTY_NOTE, font, colors.text_weak);
}



// ==================== TRAITS ====================
/// What names a dock of a [`DockGroup`]: a page of the app (any [`Choice`], named by its label), a page and a number for several docks on one page (`(Page::Charts, 2)`, "Charts 2"), or a text (`&str` or `String`).
pub trait DockKey {
  /// Identity of the dock within its group.
  fn dock_key(&self) -> String;

  /// Name of the dock in the "Move to" menu.
  fn dock_label(&self) -> String;
}


impl<Page: Choice> DockKey for Page {
  fn dock_key(&self) -> String {
    let index = Page::ALL.iter().position(|page| page == self).unwrap_or(usize::MAX);
    format!("{}#{index}", type_name::<Page>())
  }


  fn dock_label(&self) -> String {
    Choice::label(*self).to_owned()
  }
}


impl<Page: Choice> DockKey for (Page, usize) {
  fn dock_key(&self) -> String {
    format!("{}#{}", self.0.dock_key(), self.1)
  }


  fn dock_label(&self) -> String {
    format!("{} {}", Choice::label(self.0), self.1)
  }
}


impl DockKey for &str {
  fn dock_key(&self) -> String {
    (*self).to_owned()
  }


  fn dock_label(&self) -> String {
    (*self).to_owned()
  }
}


impl DockKey for String {
  fn dock_key(&self) -> String {
    self.clone()
  }


  fn dock_label(&self) -> String {
    self.clone()
  }
}



// ==================== STRUCTS ====================
/// Where a panel is.
#[derive(Clone, PartialEq, Hash, Debug)]
enum Place {
  /// In the dock with this key.
  Dock(String),
  /// In the window with this number.
  Window(u64),
}


/// What the group remembers about one panel.
#[derive(Clone)]
struct PanelRecord<Panel> {
  panel: Panel,
  /// Dock where it started: "Reset" puts it back there.
  home: String,
  /// Last dock it was in: closing its window puts it back there.
  last_dock: String,
  /// Outer position and inner size \[px\] of its last window, for the next time it pops out.
  window_position: Option<Pos2>,
  window_size: Option<Vec2>,
}


/// A popped-out window and its own dock.
#[derive(Clone)]
struct DockWindow<Panel> {
  id: u64,
  layout: DockLayout<Panel>,
  /// Outer position when it opens; `None`: placed by the system.
  position: Option<Pos2>,
  /// Inner size when it opens \[px\].
  size: Vec2,
  /// Outer position and inner size seen in the last frame.
  seen: Option<Rect>,
}


/// The docks, windows and panels of one group, kept in egui's memory while the app runs.
#[derive(Clone)]
struct GroupState<Panel> {
  docks: Vec<(String, DockLayout<Panel>)>,
  windows: Vec<DockWindow<Panel>>,
  records: Vec<PanelRecord<Panel>>,
  next_window: u64,
}


impl<Panel> Default for GroupState<Panel> {
  fn default() -> Self {
    GroupState {
      docks: Vec::new(),
      windows: Vec::new(),
      records: Vec::new(),
      next_window: 0,
    }
  }
}


impl<Panel: Clone + PartialEq> GroupState<Panel> {
  /// Layout of the dock or window at `place`, if it exists.
  fn layout_mut(&mut self, place: &Place) -> Option<&mut DockLayout<Panel>> {
    match place {
      Place::Dock(key) => self.docks.iter_mut().find(|(dock, _)| dock == key).map(|(_, layout)| layout),
      Place::Window(id) => self.windows.iter_mut().find(|window| window.id == *id).map(|window| &mut window.layout),
    }
  }


  /// What the group remembers about `panel`.
  fn record_mut(&mut self, panel: &Panel) -> Option<&mut PanelRecord<Panel>> {
    self.records.iter_mut().find(|record| record.panel == *panel)
  }


  /// Keeps where a window of `panel` was and how big, for the next time it pops out.
  fn remember_window(&mut self, panel: &Panel, seen: Option<Rect>) {
    if let Some(seen) = seen
      && let Some(record) = self.record_mut(panel)
    {
      record.window_position = Some(seen.min);
      record.window_size = Some(seen.size());
    }
  }


  /// Removes `panel` from `place`; a window left without panels closes. Returns whether the panel was there.
  fn take(&mut self, place: &Place, panel: &Panel) -> bool {
    let Some(layout) = self.layout_mut(place) else {
      return false;
    };
    let Some(path) = layout.find_tab(panel) else {
      return false;
    };
    layout.remove_tab(path);

    match place {
      Place::Dock(key) => {
        if let Some(record) = self.record_mut(panel) {
          record.last_dock = key.clone();
        }
      }
      Place::Window(id) => {
        let index = self.windows.iter().position(|window| window.id == *id);
        if let Some(index) = index
          && is_layout_empty(&self.windows[index].layout)
        {
          let window = self.windows.remove(index);
          self.remember_window(panel, window.seen);
        }
      }
    }
    true
  }


  /// Adds `panel` to the focused part of the dock or window at `place`.
  fn put(&mut self, place: &Place, panel: Panel) {
    if let Some(layout) = self.layout_mut(place) {
      layout.push_to_focused_leaf(panel);
    }
  }


  /// Closes a window: each of its panels goes back to the last dock it was in.
  fn close_window(&mut self, id: u64) {
    let Some(index) = self.windows.iter().position(|window| window.id == id) else {
      return;
    };
    let window = self.windows.remove(index);
    for (_, panel) in window.layout.iter_all_tabs() {
      self.remember_window(panel, window.seen);
      let last_dock = self.records.iter().find(|record| record.panel == *panel).map(|record| record.last_dock.clone());
      // A panel always has a record; the first dock is only a guard so that it is never lost.
      let back = last_dock.or_else(|| self.docks.first().map(|(key, _)| key.clone()));
      if let Some(back) = back {
        self.put(&Place::Dock(back), panel.clone());
      }
    }
  }
}


/// A dock as the app named it.
struct DockSpec<Panel> {
  key: String,
  label: String,
  /// Layout at the start, before the user moves anything.
  start: DockLayout<Panel>,
}


/// What the right-click menu of every tab lists, made once per call.
struct Menu<Panel> {
  /// Every dock and open window, with its name.
  targets: Vec<(Place, String)>,
  /// Each panel and the dock where it started.
  homes: Vec<(Panel, Place)>,
}


/// What the user asked for in a dock or a window, applied after it is drawn.
enum Action<Panel> {
  MoveTo {
    panel: Panel,
    from: Place,
    to: Place,
  },
  Reset {
    panel: Panel,
    from: Place,
  },
  /// Pop out, with the size of its part of the dock \[px\].
  PopOut {
    panel: Panel,
    from: Place,
    size: Vec2,
  },
  CloseWindow(u64),
}


/// Adapter from the closures of [`DockGroup::show`] to `egui_dock`'s tab viewer, with the "Move to" and "Reset" menu.
struct Viewer<'a, Panel, Title, Contents> {
  group_id: Id,
  here: Place,
  menu: &'a Menu<Panel>,
  /// Panels of this dock away from their first place, which get "Reset".
  moved: Vec<Panel>,
  /// Part of the dock its parent shows \[px\]: the panels' contents take no input outside it.
  visible: Rect,
  title: Title,
  contents: Contents,
  action: Option<Action<Panel>>,
}


impl<Panel, Title, Contents> egui_dock::TabViewer for Viewer<'_, Panel, Title, Contents>
where
  Panel: Clone + PartialEq + Hash,
  Title: FnMut(&Panel) -> String,
  Contents: FnMut(&mut Ui, &mut Panel),
{
  type Tab = Panel;


  fn id(&mut self, panel: &mut Panel) -> Id {
    self.group_id.with(hash_panel(&*panel))
  }


  fn title(&mut self, panel: &mut Panel) -> WidgetText {
    (self.title)(panel).into()
  }


  // `egui_dock` names a panel's body after the dock it is in, so the contents get a name of their own: what they keep (a chart's zoom, a text field) stays when the panel moves to another dock or window. They are also clipped to what the parent shows, so a part scrolled under a bar takes no clicks.
  fn ui(&mut self, ui: &mut Ui, panel: &mut Panel) {
    let scope_id = self.group_id.with(("airframe_dock_panel", hash_panel(&*panel)));
    ui.scope_builder(UiBuilder::new().scope_id(scope_id), |ui| {
      ui.shrink_clip_rect(self.visible);
      (self.contents)(ui, panel);
    });
  }


  // No close button and no "Close" item: a panel is only moved, never lost.
  fn is_closeable(&self, _panel: &Panel) -> bool {
    false
  }


  // No `egui_dock` floating windows and no "Eject": the group's own windows replace them.
  fn allowed_in_windows(&self, _panel: &mut Panel) -> bool {
    false
  }


  fn context_menu(&mut self, ui: &mut Ui, panel: &mut Panel, _path: NodePath) {
    let colors = palette(ui);
    let targets: Vec<&(Place, String)> = self.menu.targets.iter().filter(|(place, _)| *place != self.here).collect();
    let reset = self.moved.contains(panel).then(|| {
      let home = self.menu.homes.iter().find(|(owner, _)| *owner == *panel).map(|(_, home)| home);
      let name = self
        .menu
        .targets
        .iter()
        .find(|(place, _)| Some(place) == home)
        .map_or_else(String::new, |(_, label)| label.clone());
      MenuItem::new(format!("{DOCK_MENU_RESET} {name}")).icon(ARROW_COUNTER_CLOCKWISE)
    });

    // As wide as the widest item: menu items otherwise take all the width they are offered.
    let mut width = ui.spacing().interact_size.x;
    for (_, label) in &targets {
      width = width.max(MenuItem::new(label).needed_width(ui));
    }
    if let Some(item) = &reset {
      width = width.max(item.needed_width(ui));
    }
    ui.set_width(width);

    ui.label(RichText::new(DOCK_MENU_MOVE_TO).color(colors.text_weak));
    for (place, label) in &targets {
      if ui.add(MenuItem::new(label)).clicked() {
        self.action = Some(Action::MoveTo {
          panel: panel.clone(),
          from: self.here.clone(),
          to: place.clone(),
        });
        ui.close();
      }
    }
    if targets.is_empty() {
      ui.label(RichText::new(DOCK_MENU_NO_TARGET).color(colors.text_weak));
    }

    if let Some(item) = reset {
      ui.separator();
      if ui.add(item).clicked() {
        self.action = Some(Action::Reset {
          panel: panel.clone(),
          from: self.here.clone(),
        });
        ui.close();
      }
    }
  }
}


/// Docks whose panels the user moves to each other (also to docks on other pages) or pops out to their own window with a dock of its own. `Panel` is the app's own type naming each panel, usually an enum deriving `Clone`, `PartialEq`, `Eq` and `Hash`; each panel starts in one dock only.
#[must_use = "call `.show(ui, key, ...)` and `.show_windows(ctx, ...)`"]
pub struct DockGroup<Panel> {
  id: Id,
  docks: Vec<DockSpec<Panel>>,
  docking: bool,
}


impl<Panel: Clone + Eq + Hash + Send + Sync + 'static> DockGroup<Panel> {
  /// `id_salt` must be unique among the dock groups of the app: it keeps where the panels are.
  pub fn new(id_salt: impl egui::AsIdSalt) -> Self {
    DockGroup {
      id: Id::unique(("airframe_dock_group", id_salt)),
      docks: Vec::new(),
      docking: true,
    }
  }


  /// Whether panels can be moved: dragged, moved with the right-click menu and popped out (default). Off, every dock and window of the group is locked and only the gaps between panels still resize them.
  pub fn docking(mut self, docking: bool) -> Self {
    self.docking = docking;
    self
  }


  /// Puts every panel back in the layout its dock started with, and closes the windows.
  pub fn reset(&self, ctx: &Context) {
    ctx.data_mut(|data| data.remove::<GroupState<Panel>>(self.id));
    ctx.request_repaint();
  }


  /// Adds a dock named by `key` (see [`DockKey`]) and the layout it starts with. Every dock of the group is a "Move to" target from the first frame, also before its page is shown.
  pub fn dock(mut self, key: impl DockKey, start: DockLayout<Panel>) -> Self {
    self.docks.push(DockSpec {
      key: key.dock_key(),
      label: key.dock_label(),
      start,
    });
    self
  }


  /// Replaces the automatic name of the last dock added (e.g. "Charts · left").
  pub fn label(mut self, label: impl Into<String>) -> Self {
    if let Some(dock) = self.docks.last_mut() {
      dock.label = label.into();
    }
    self
  }


  /// Draws the dock `key` in the remaining space. `title` names a panel (shown on its tab); `contents` draws it. A key not added with [`DockGroup::dock`] shows a note instead.
  pub fn show(&self, ui: &mut Ui, key: impl DockKey, mut title: impl FnMut(&Panel) -> String, mut contents: impl FnMut(&mut Ui, &mut Panel)) {
    let mut state = self.load(ui.ctx());
    let key = key.dock_key();
    let Some(index) = state.docks.iter().position(|(dock, _)| *dock == key) else {
      let colors = palette(ui);
      ui.label(RichText::new(format!("No dock \"{key}\" in this group: add it with `.dock(...)`")).color(colors.text_weak));
      return;
    };

    let menu = self.build_menu(&state, &mut title);
    let action = self.show_layout(ui, &mut state.docks[index].1, Place::Dock(key), &menu, &mut title, &mut contents);
    self.apply(ui.ctx(), state, action);
  }


  /// Draws each popped-out window with its dock. Call it once per frame, after the pages, so the windows stay open whichever page is shown. Closing a window puts each of its panels back in the last dock it was in.
  pub fn show_windows(&self, ctx: &Context, mut title: impl FnMut(&Panel) -> String, mut contents: impl FnMut(&mut Ui, &mut Panel)) {
    let mut state = self.load(ctx);
    let menu = self.build_menu(&state, &mut title);
    let mut action = None;

    for window in &mut state.windows {
      let id = window.id;
      let mut builder = ViewportBuilder::default()
        .with_title(make_window_title(&window.layout, &mut title))
        .with_min_inner_size(DOCK_WINDOW_MIN_SIZE)
        .with_inner_size(window.size);
      if let Some(position) = window.position {
        builder = builder.with_position(position);
      }

      let (shown, seen) = ctx.show_viewport_immediate(ViewportId::from_hash_of((self.id, id)), builder, |ui, class| {
        let colors = palette(ui);
        let theme = Theme::get(ui.ctx());
        let mut shown = None;

        // A native window gets the background of the gaps between panels and a margin; inside the app window (no native windows), egui's window already has them.
        if class == ViewportClass::EmbeddedWindow {
          ui.set_min_size(window.size);
          shown = self.show_layout(ui, &mut window.layout, Place::Window(id), &menu, &mut title, &mut contents);
        } else {
          egui::Frame::new().fill(colors.background).inner_margin(theme.card_margin).show(ui, |ui| {
            ui.set_min_size(ui.available_size());
            shown = self.show_layout(ui, &mut window.layout, Place::Window(id), &menu, &mut title, &mut contents);
          });
        }

        let (outer, inner, closing) = ui.input(|input| (input.viewport().outer_rect, input.viewport().inner_rect, input.viewport().close_requested()));
        if closing {
          shown = Some(Action::CloseWindow(id));
        }
        let seen = match (outer, inner) {
          (Some(outer), Some(inner)) => Some(Rect::from_min_size(outer.min, inner.size())),
          _ => None,
        };
        (shown, seen)
      });

      if seen.is_some() {
        window.seen = seen;
      }
      if action.is_none() {
        action = shown;
      }
    }

    self.apply(ctx, state, action);
  }


  /// Draws one dock or window: the `egui_dock` area, then the pop-out button over the right end of each tab bar, so it is on top. Returns what the user asked for.
  fn show_layout(
    &self,
    ui: &mut Ui,
    layout: &mut DockLayout<Panel>,
    here: Place,
    menu: &Menu<Panel>,
    title: &mut impl FnMut(&Panel) -> String,
    contents: &mut impl FnMut(&mut Ui, &mut Panel),
  ) -> Option<Action<Panel>> {
    if is_layout_empty(layout) {
      show_empty(ui);
      return None;
    }
    // A window with one panel has nothing to pop out, and a locked group moves nothing.
    let pop_out = self.docking && (matches!(here, Place::Dock(_)) || layout.iter_all_tabs().nth(1).is_some());

    let moved = layout
      .iter_all_tabs()
      .filter(|(_, panel)| self.is_moved(layout, &here, menu, panel))
      .map(|(_, panel)| panel.clone())
      .collect();

    // With the pointer over a part of the dock its parent hides (e.g. under a bar) and nothing being dragged, the tabs and gaps take no input, so the bar gets the click. `egui_dock` clips its tab bars to the dock only, so they would take it. Disabled widgets are drawn at full opacity, so nothing changes on screen.
    let visible = ui.clip_rect();
    let pointer_hidden = ui.ctx().pointer_latest_pos().is_some_and(|pointer| !visible.contains(pointer));
    let input_off = pointer_hidden && ui.ctx().dragged_id().is_none();

    let area_id = self.id.with(&here);
    let mut viewer = Viewer {
      group_id: self.id,
      here: here.clone(),
      menu,
      moved,
      visible,
      title,
      contents,
      action: None,
    };
    let area = egui_dock::DockArea::new(layout)
      .id(area_id)
      .style(style(ui))
      .draggable_tabs(self.docking)
      .tab_context_menus(self.docking)
      .show_close_buttons(false)
      .show_leaf_close_all_buttons(false)
      .show_leaf_collapse_buttons(false);
    show_clipped(ui, |ui| {
      ui.scope(|ui| {
        if input_off {
          ui.visuals_mut().disabled_alpha = 1.0;
          ui.disable();
        }
        area.show_inside(ui, &mut viewer);
      });
    });
    let mut action = viewer.action;

    if !pop_out {
      return action;
    }
    for (path, leaf) in layout.iter_leaves() {
      let Some(panel) = leaf.tabs.get(leaf.active.0) else {
        continue;
      };
      let bar = Rect::from_min_max(leaf.rect.min, egui::pos2(leaf.rect.max.x, leaf.viewport.min.y));
      if leaf.tab_bar_hidden || !bar.is_positive() {
        continue;
      }
      let slot = bar.shrink(DOCK_POP_OUT_INSET);
      let mut buttons = ui.new_child(
        UiBuilder::new()
          .id_salt(area_id.with(("pop_out", path.node.0)))
          .max_rect(slot)
          .layout(Layout::right_to_left(Align::Center)),
      );
      if buttons.add(IconButton::new(ARROW_SQUARE_OUT).tooltip(DOCK_POP_OUT_TOOLTIP)).clicked() {
        action = Some(Action::PopOut {
          panel: panel.clone(),
          from: here.clone(),
          size: leaf.rect.size(),
        });
      }
    }
    action
  }


  /// Whether `panel`, now in `layout` at `here`, is away from its first place: in another dock or a window, or in its first dock but elsewhere than "Reset" would put it.
  fn is_moved(&self, layout: &DockLayout<Panel>, here: &Place, menu: &Menu<Panel>, panel: &Panel) -> bool {
    let home = menu.homes.iter().find(|(owner, _)| owner == panel).map(|(_, home)| home);
    let Some(Place::Dock(home)) = home else {
      return false;
    };
    if *here != Place::Dock(home.clone()) {
      return true;
    }
    let start = self.docks.iter().find(|spec| spec.key == *home).map(|spec| &spec.start);
    start.is_some_and(|start| is_away_from_start(layout, start, panel))
  }


  /// Every dock and open window with the name "Move to" shows, and where each panel started.
  fn build_menu(&self, state: &GroupState<Panel>, title: &mut impl FnMut(&Panel) -> String) -> Menu<Panel> {
    let mut targets = Vec::new();
    for spec in &self.docks {
      targets.push((Place::Dock(spec.key.clone()), spec.label.clone()));
    }
    for window in &state.windows {
      targets.push((Place::Window(window.id), format!("{DOCK_WINDOW_PREFIX} {}", make_window_title(&window.layout, title))));
    }
    let homes = state.records.iter().map(|record| (record.panel.clone(), Place::Dock(record.home.clone()))).collect();
    Menu { targets, homes }
  }


  /// The state kept from the last frame; a dock named for the first time gets its start layout, and its panels remember it as their first dock.
  fn load(&self, ctx: &Context) -> GroupState<Panel> {
    let mut state: GroupState<Panel> = ctx.data(|data| data.get_temp(self.id)).unwrap_or_default();
    for spec in &self.docks {
      if state.docks.iter().any(|(key, _)| *key == spec.key) {
        continue;
      }
      state.docks.push((spec.key.clone(), spec.start.clone()));
      for (_, panel) in spec.start.iter_all_tabs() {
        if state.records.iter().any(|record| record.panel == *panel) {
          continue;
        }
        state.records.push(PanelRecord {
          panel: panel.clone(),
          home: spec.key.clone(),
          last_dock: spec.key.clone(),
          window_position: None,
          window_size: None,
        });
      }
    }
    state
  }


  /// Applies what the user asked for, keeps the state for the next frame and redraws when something moved.
  fn apply(&self, ctx: &Context, mut state: GroupState<Panel>, action: Option<Action<Panel>>) {
    let changed = action.is_some();
    match action {
      // The target is checked first, so that a panel is never taken out with nowhere to go.
      Some(Action::MoveTo { panel, from, to }) => {
        if state.layout_mut(&to).is_some() && state.take(&from, &panel) {
          state.put(&to, panel);
        }
      }
      // Back to its first place in its first dock.
      Some(Action::Reset { panel, from }) => {
        let home = state.records.iter().find(|record| record.panel == panel).map(|record| Place::Dock(record.home.clone()));
        let start = self.docks.iter().find(|spec| home == Some(Place::Dock(spec.key.clone()))).map(|spec| &spec.start);
        if let (Some(home), Some(start)) = (home, start)
          && state.layout_mut(&home).is_some()
          && state.take(&from, &panel)
          && let Some(layout) = state.layout_mut(&home)
        {
          restore(layout, start, panel);
        }
      }
      Some(Action::PopOut { panel, from, size }) => {
        // Where and how big its last window was, or as big as its part of the dock.
        let record = state.records.iter().find(|record| record.panel == panel);
        let position = record.and_then(|record| record.window_position);
        let size = record.and_then(|record| record.window_size).unwrap_or(size.max(DOCK_WINDOW_MIN_SIZE));
        if state.take(&from, &panel) {
          let id = state.next_window;
          state.next_window += 1;
          state.windows.push(DockWindow {
            id,
            layout: DockLayout::new(vec![panel]),
            position,
            size,
            seen: None,
          });
        }
      }
      Some(Action::CloseWindow(id)) => state.close_window(id),
      None => {}
    }

    ctx.data_mut(|data| data.insert_temp(self.id, state));
    if changed {
      ctx.request_repaint();
    }
  }
}
