//! 3D: the reapers and husks, their looks and motions, and the scenes they
//! stand in, drawn by `leptoskit_3d` on the host.
//!
//! The Flutter game drew on Flutter GPU (`flutter_scene`) with its own
//! shaders. Here a scene lives on the host, which loads the models,
//! animates them on its own display clock and draws them; this module says
//! what is in each scene, with ops, and keeps the little state that must
//! outlive a render.

pub mod appearance;
pub mod arms;
pub mod camera;
pub mod cloth;
pub mod curves;
pub mod effects;
pub mod gait;
pub mod husk;
pub mod juice;
#[cfg(test)]
pub mod model;
pub mod orb;
pub mod parts;
pub mod playback;
pub mod pointer;
pub mod print;
pub mod puppet;
pub mod reaction;
pub mod rig;
pub mod scene;
pub mod silhouette;
pub mod spring;
pub mod stage;
#[cfg(any(
	test,
	all(target_arch = "wasm32", any(feature = "web", feature = "native"))
))]
mod submissions;
pub mod swings;
pub mod ticker;
pub mod turn;
pub mod viewmodel;
#[cfg(test)]
mod viewmodel_budget;

/// The factor an Android hunt's scene is drawn smaller by, then scaled back
/// up by its native view.
pub const ANDROID_SCENE_SCALE: f64 = 1.5;

/// The class of a 3D scene that covers its parent exactly.
pub const FULL_SCENE_CLASS: &str = "absolute inset-0 w-full h-full";

/// The class of a 3D scene drawn into a texture two thirds of the screen in
/// each direction and scaled back over it. Android scales a view about its
/// centre, so the inset and the scale cancel out.
pub const ANDROID_SCENE_CLASS: &str =
	"absolute left-[16.6667%] top-[16.6667%] w-[66.6667%] h-[66.6667%] scale-[1.5]";

/// The class a hunt's 3D scene and the arms over it are drawn in: full screen
/// everywhere but Android, where the GPU fills four ninths of the pixels and
/// the native view scales the picture back up. The HUD beside them stays
/// sharp.
pub const fn scene_class() -> &'static str {
	if cfg!(feature = "android") {
		ANDROID_SCENE_CLASS
	} else {
		FULL_SCENE_CLASS
	}
}

/// How much a scene's drag must be magnified to turn the view as the same
/// finger would on screen: on Android the scene's own layout units are two
/// thirds of the screen's, so a drag arrives 1.5 times shorter.
pub const fn scene_drag_scale() -> f64 {
	if cfg!(feature = "android") {
		ANDROID_SCENE_SCALE
	} else {
		1.0
	}
}
