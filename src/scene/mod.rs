//! 3D scenes and simulations, a core part of Airframe.
//!
//! * [`Scene3D`]: the interactive view (camera control and drawing).
//! * [`OrbitCamera`]: where the view looks from; keep one per view in the app state.
//! * [`Scene`]: what to draw this frame, in world coordinates; [`Scene::layer`] keeps its still parts on the GPU.
//! * [`Colormap`] / [`ColorBar`]: values to colours, and their legend.
//! * [`Playback`] / [`PlaybackControls`]: time for animated simulations.
//!
//! ```ignore
//! playback.advance(ui.ctx());
//! Scene3D::new(&mut camera).extent(1.0).show(ui, |scene| {
//!   scene.grid(-1.0, 1.0, 0.1, scene.palette.scene_grid);
//!   scene.axes(1.1);
//!   scene.vector_field(&field_at(playback.time), 0.2, Colormap::Viridis, (0.0, 1.0));
//! });
//! ui.add(PlaybackControls::new(&mut playback));
//! ```



pub mod camera;
pub mod colormap;
pub mod gpu;
pub mod math;
pub mod playback;
pub mod primitives;
pub mod view;

pub use camera::OrbitCamera;
pub use colormap::{ColorBar, Colormap};
pub use math::Vec3;
pub use playback::{Playback, PlaybackControls};
pub use primitives::Scene;
pub use view::{Renderer, Scene3D};
