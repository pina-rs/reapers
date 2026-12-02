//! The platform's view of the world, through `leptoskit_xr`: where the phone
//! points, the touches on its screen, the floor it stands over, and, while
//! a sigil is traced, the room's depth.
//!
//! - **Phones with AR** (`ARKit`, `ARCore`): `PhoneAr`, with planes and, where
//!   the phone measures it, depth. The camera's picture and the depth stay
//!   on the host; the game reads the room by casting rays against the depth
//!   ([`reapers_world::RayGrid`]) and takes the floor from the planes.
//! - **Phones without** (the Seeker has no `ARCore`) and the browser:
//!   `Orientation`, the rotation sensor, so the view turns as the phone
//!   does. The browser's `immersive-ar` would take the page away from the
//!   game's own canvas, so it is not asked for.
//! - **After an explicit camera opt-out**: `Orientation` with only the
//!   rotation sensor, then drag if rotation tracking is unavailable.
//! - **Anything else**: nothing, and [`super::pose::LivePose`] follows a
//!   finger. The hunt is told when there is no platform at all, or when a
//!   frame's pose cannot be trusted, so it never assumes a source it does
//!   not have.
//!
//! It all runs on one task per hunt, which stops when the hunt lets go.
//! Off the screen it asks the host to open no camera: a session starts, and
//! takes the camera a late grant brings, only once the game is back in
//! front. Leaving the hunt ends the task whether or not it is.

use std::cell::Cell;
use std::cell::RefCell;
use std::rc::Rc;

use reapers_world::RoomGridBuilder;
use reapers_world::RoomSurvey;

use super::pose::LivePose;

/// The supported XR sessions to try, in order, before falling back to drag.
/// Native headsets have priority over phone AR. The web only uses rotation.
#[cfg(any(
	test,
	all(target_arch = "wasm32", any(feature = "web", feature = "native"))
))]
fn session_configs(
	native: bool,
	camera_declined: bool,
	capabilities: leptoskit_xr::Capabilities,
) -> impl Iterator<Item = leptoskit_xr::SessionConfig> {
	use leptoskit_xr::Features;
	use leptoskit_xr::Mode;
	use leptoskit_xr::SessionConfig;

	// ARKit and ARCore use the camera for PhoneAr itself. Even Orientation
	// can open Camera2 when the host turns on the camera to estimate DEPTH.
	let modes: &[Mode] = if native && !camera_declined {
		&[Mode::ImmersiveAr, Mode::PhoneAr, Mode::Orientation]
	} else {
		&[Mode::Orientation]
	};
	let features = if camera_declined {
		Features::NONE
	} else {
		Features::PLANES | Features::DEPTH | Features::HIT_TEST | Features::CAMERA_IMAGE
	};

	modes
		.iter()
		.copied()
		.filter(move |mode| capabilities.supports(*mode))
		.map(move |mode| SessionConfig::new(mode).prefer(features).frame_rate(30))
}

/// Whether a platform frame can safely supply a camera and room picture.
#[cfg(any(
	test,
	all(target_arch = "wasm32", any(feature = "web", feature = "native"))
))]
fn usable_frame(normal: bool, rotation: [f64; 4], position: [f64; 3], time: f64) -> bool {
	normal
		&& time.is_finite()
		&& position.iter().all(|value| value.is_finite())
		&& super::pose::pose_of(rotation).is_some()
}

/// One look at the room through the platform's depth: the grid's distances
/// along each ray, row by row from the top, and how long it took.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Look {
	pub columns: usize,
	pub rows: usize,
	pub distances: Vec<Option<f64>>,
	pub millis: i64,
}

/// What the hunt shares with the task that follows the platform.
#[derive(Clone, Default)]
pub struct Shared {
	pub environment: Rc<RefCell<super::environment::Environment>>,
	/// The last look at the room, for the depth bench.
	pub last_look: Rc<RefCell<Option<Look>>>,
	/// Whether the room is looked at whether or not a survey wants it: the
	/// depth bench.
	pub probing: Rc<Cell<bool>>,
	pub live: Rc<RefCell<LivePose>>,
	/// The room being read, while a sigil is traced.
	pub survey: Rc<RefCell<Option<RoomSurvey>>>,
	/// The same room read cell by cell, for a husk that walks it: every
	/// picture the survey takes goes into it too.
	pub grid: Rc<RefCell<Option<RoomGridBuilder>>>,
	/// Where the phone's eye was when the first picture the survey accepted
	/// was taken, in the platform's own space. Every later picture is
	/// charted relative to it, and the fight is drawn in the same frame.
	pub room_frame: Rc<Cell<Option<[f64; 3]>>>,
	/// Set when the hunt is over and the platform can be let go.
	pub done: Rc<Cell<bool>>,
	/// The player chose to hunt without the camera. This limits tracking to
	/// rotation or drag for the whole hunt, even if permission arrives later.
	pub camera_declined: Rc<Cell<bool>>,
	/// Set when the camera's permission arrives after a session opened
	/// without its picture: the task asks the running session for it again.
	pub reopen_camera: Rc<Cell<bool>>,
	/// Whether a session is running: the view watches one that opened
	/// without the picture.
	pub active: Rc<Cell<bool>>,
	/// The scene a headset draws into its own frames: the hunt's `Scene3d`.
	pub scene: Option<u32>,
}

/// Why the frame wait ended without a frame.
#[cfg(any(
	test,
	all(target_arch = "wasm32", any(feature = "web", feature = "native"))
))]
#[derive(Debug, PartialEq, Eq)]
enum FrameWait {
	ReopenCamera,
	Ended,
}

/// Keeps one request pending across ordinary ticks. Returning for a camera grant
/// drops the native bridge call before the session can be reconfigured, which
/// happens only while the game is on screen.
#[cfg(any(
	test,
	all(target_arch = "wasm32", any(feature = "web", feature = "native"))
))]
async fn frame_or_wait<T: Future<Output = bool>>(
	next: impl Future<Output = Result<leptoskit_xr::Frame, leptoskit_xr::Error>>,
	timer: Option<impl Fn() -> T>,
	shared: &Shared,
	can_reopen_camera: bool,
) -> Result<leptoskit_xr::Frame, FrameWait> {
	use futures::future::Either;
	use futures::future::select;

	let Some(timer) = timer else {
		return next.await.map_err(|_| FrameWait::Ended);
	};
	let mut next = std::pin::pin!(next);

	loop {
		let wait = std::pin::pin!(timer());

		match select(next.as_mut(), wait).await {
			Either::Left((frame, _)) => return frame.map_err(|_| FrameWait::Ended),
			Either::Right((true, _)) if !shared.done.get() => {
				if can_reopen_camera
					&& shared.reopen_camera.get()
					&& !shared.camera_declined.get()
					&& crate::platform::visible()
				{
					return Err(FrameWait::ReopenCamera);
				}
			}
			Either::Right(_) => return Err(FrameWait::Ended),
		}
	}
}

/// Waits, a tick of `timer` at a time, until the game is on screen. Answers
/// `false` when the hunt is left first. A host without a working timer
/// cannot wait, and goes on: its session then waits in the host instead.
#[cfg(any(
	test,
	all(target_arch = "wasm32", any(feature = "web", feature = "native"))
))]
async fn until_visible<T: Future<Output = bool>>(
	timer: Option<impl Fn() -> T>,
	shared: &Shared,
) -> bool {
	while !shared.done.get() && !crate::platform::visible() {
		let Some(timer) = &timer else {
			break;
		};
		if !timer().await {
			break;
		}
	}
	!shared.done.get()
}

/// Starts following the platform for `shared`, from a press: browsers only
/// start motion and AR from a gesture.
pub fn follow(shared: &Shared) {
	#[cfg(all(target_arch = "wasm32", any(feature = "web", feature = "native")))]
	{
		shared.live.borrow_mut().expect_platform();
		crate::platform::spawn(platform::run(shared.clone()));
	}
	#[cfg(not(all(target_arch = "wasm32", any(feature = "web", feature = "native"))))]
	shared.live.borrow_mut().no_sensor();
}

#[cfg(all(target_arch = "wasm32", any(feature = "web", feature = "native")))]
mod platform {
	use std::rc::Rc;
	use std::time::Duration;

	use leptoskit_xr::Availability;
	use leptoskit_xr::DepthSource;
	use leptoskit_xr::Features;
	use leptoskit_xr::Frame;
	use leptoskit_xr::HitKind;
	use leptoskit_xr::HitTargets;
	use leptoskit_xr::HitTestRequest;
	use leptoskit_xr::InputKind;
	use leptoskit_xr::Mode;
	use leptoskit_xr::PlaneLabel;
	use leptoskit_xr::PlaneOrientation;
	use leptoskit_xr::Projection;
	use leptoskit_xr::Ray;
	use leptoskit_xr::SessionConfig;
	use leptoskit_xr::TrackingState;
	use leptoskit_xr::Xr;
	use reapers_rules::Vec3;
	use reapers_world::DepthFrame;
	use reapers_world::RayGrid;
	use reapers_world::RayHit;
	use reapers_world::from_platform;
	use reapers_world::to_platform;

	use super::Shared;
	use crate::hunt::pose::Tracking;

	thread_local! {
		/// Serializes XR camera sessions across hunts and rifts so the next
		/// session never starts before the previous session finishes `stop()`
		/// (preventing GPU/camera resource conflicts on fragile Android devices
		/// such as the Seeker).
		static SESSION_LOCK: Rc<futures::lock::Mutex<()>> =
			Rc::new(futures::lock::Mutex::new(()));
	}

	/// How long a finger rests on the screen before it is holding the art
	/// ready rather than striking, in seconds.
	const HOLD_SECONDS: f64 = 0.35;

	/// How often to check for retreat or a camera grant while frames are stalled.
	const FRAME_WAIT: Duration = Duration::from_millis(500);

	/// How far apart, in seconds, the room is looked at while it is read.
	const LOOK_EVERY: f64 = 0.8;

	/// The rays a look at the room casts: fewer than a picture's pixels,
	/// because each is a question the host answers. See
	/// [`RayGrid::COLUMNS`] for what this many can and cannot see.
	const LOOK_COLUMNS: usize = 12;
	const LOOK_ROWS: usize = 16;
	/// Yield to the event loop every this many rays so frame tracking and
	/// input stay responsive while scanning depth.
	const LOOK_YIELD_EVERY: usize = 24;

	fn quaternion(frame: &Frame) -> [f64; 4] {
		let rotation = frame.viewer.orientation;
		[
			f64::from(rotation.x),
			f64::from(rotation.y),
			f64::from(rotation.z),
			f64::from(rotation.w),
		]
	}

	/// The vertical field of view of the frame's first view, in radians.
	fn fov(frame: &Frame) -> Option<f64> {
		let view = frame.views.first()?;
		match view.projection {
			Projection::Fov(fov) => Some(f64::from(fov.up - fov.down)),
			Projection::Matrix(matrix) => {
				let focal = f64::from(matrix[5]);
				(focal > 0.0).then(|| 2.0 * (1.0 / focal).atan())
			}
		}
	}

	/// How far above the floor the viewer is: the lowest plane facing up,
	/// or one the platform calls the floor.
	fn eye_height(frame: &Frame, planes: &[leptoskit_xr::Plane]) -> Option<f64> {
		let eye = f64::from(frame.viewer.position.y);
		let floor = planes
			.iter()
			.filter(|plane| plane.orientation == PlaneOrientation::HorizontalUp)
			.filter(|plane| plane.label == PlaneLabel::Floor || plane.label == PlaneLabel::Unknown)
			.map(|plane| f64::from(plane.pose.position.y))
			.filter(|floor| floor.is_finite())
			.filter(|floor| eye - floor > 0.3)
			.fold(None, |lowest: Option<f64>, floor| {
				Some(lowest.map_or(floor, |lowest| lowest.min(floor)))
			})?;
		Some(eye - floor)
	}

	async fn start(
		xr: Xr,
		shared: &Shared,
	) -> Option<(leptoskit_xr::Session, Tracking, SessionConfig)> {
		if shared.done.get() {
			return None;
		}
		let capabilities = xr.capabilities().await.ok()?;
		let configs = super::session_configs(
			cfg!(feature = "native"),
			shared.camera_declined.get(),
			capabilities,
		);
		for config in configs {
			if shared.done.get() {
				return None;
			}
			let mode = config.mode;
			// The camera's permission was settled before this task began (it
			// is the gate's job, and its prompt belongs to the player's
			// press). Asking here again is what used to keep a denied phone
			// in a pictureless session: a `NeedsPermission` now only means
			// this mode cannot start.
			let Ok(ready) = xr.prepare(mode, false).await else {
				continue;
			};
			if shared.done.get() {
				return None;
			}
			if ready != Availability::Ready {
				continue;
			}
			if let Ok(session) = xr.start(config).await {
				if shared.done.get() {
					let _ = session.stop().await;
					return None;
				}
				let tracking = if mode == Mode::Orientation {
					Tracking::Turning
				} else {
					Tracking::World
				};
				return Some((session, tracking, config));
			}
		}
		None
	}

	/// Asks a running session for the camera's picture again, after the
	/// permission it opened without arrived: a grant made in the phone's
	/// settings must not need a relaunch. Only a native session can be
	/// reconfigured at this revision; the browser's has no `configure`.
	#[cfg(feature = "native")]
	async fn reopen(session: &mut leptoskit_xr::Session, config: SessionConfig, shared: &Shared) {
		// Out of sight the grant is kept for when the game is back.
		if !crate::platform::visible() {
			return;
		}
		if !shared.reopen_camera.replace(false) || shared.camera_declined.get() {
			return;
		}
		if session.info().features.contains(Features::CAMERA_IMAGE) {
			return;
		}
		if let Ok(info) = session.configure(config).await {
			shared.live.borrow_mut().camera = info.features.contains(Features::CAMERA_IMAGE);
		}
	}

	pub async fn run(shared: Shared) {
		let lock = SESSION_LOCK.with(Rc::clone);
		let _session_guard = lock.lock().await;
		let timer = crate::platform::has_timer().then_some(|| crate::platform::sleep(FRAME_WAIT));
		// A session started out of sight would wait in the host for the game
		// to come back; waiting here instead lets a hunt left meanwhile go
		// without ever asking for the camera.
		if !super::until_visible(timer, &shared).await {
			return;
		}
		let Ok(xr) = Xr::new() else {
			shared.live.borrow_mut().no_sensor();
			return;
		};
		// The browser's session has no `configure` to take the config again.
		#[cfg_attr(not(feature = "native"), allow(unused_variables))]
		let Some((mut session, tracking, config)) = start(xr, &shared).await else {
			shared.live.borrow_mut().no_sensor();
			return;
		};
		if tracking == Tracking::World {
			shared.live.borrow_mut().world_source();
		}
		// A headset draws the hunt's scene itself; a phone's session shows
		// it in the hunt's own view and ignores this.
		let _ = session.present(shared.scene).await;
		shared.live.borrow_mut().camera = session.info().features.contains(Features::CAMERA_IMAGE);
		shared.active.set(true);
		let mut planes = Vec::new();
		let mut planes_revision = u64::MAX;
		let mut touches: Vec<(u32, f64, bool)> = Vec::new();
		let mut last_look = f64::NEG_INFINITY;

		while !shared.done.get() {
			#[cfg(feature = "native")]
			{
				reopen(&mut session, config, &shared).await;

				if shared.done.get() {
					break;
				}
			}

			let can_reopen_camera = cfg!(feature = "native")
				&& !session.info().features.contains(Features::CAMERA_IMAGE);
			let frame =
				match super::frame_or_wait(session.next_frame(), timer, &shared, can_reopen_camera)
					.await
				{
					Ok(frame) => frame,
					Err(super::FrameWait::ReopenCamera) => continue,
					Err(super::FrameWait::Ended) => break,
				};
			if shared.done.get() {
				break;
			}
			let at = frame.viewer.position;
			let position = [f64::from(at.x), f64::from(at.y), f64::from(at.z)];
			let normal = super::usable_frame(
				frame.tracking == TrackingState::Normal,
				quaternion(&frame),
				position,
				frame.time,
			);
			let reliable = {
				let mut live = shared.live.borrow_mut();
				let reliable = if tracking == Tracking::World {
					live.world_frame(quaternion(&frame), position, frame.time, normal)
				} else if !normal {
					// The platform says this pose is stale or absent: hold the
					// view where it was rather than follow a pose it cannot
					// vouch for.
					live.untracked();
					false
				} else {
					live.track(quaternion(&frame), frame.time, tracking);
					true
				};
				if reliable {
					if frame.planes_revision != planes_revision {
						planes_revision = frame.planes_revision;
						planes.clone_from(&frame.planes);
					}
					live.fov = fov(&frame);
				}
				live.depth = frame.depth.is_some();
				if reliable && let Some(height) = eye_height(&frame, &planes) {
					live.eye_height = Some(height);
				}
				// A touch that lifts before it is held is a strike along its
				// ray; one that stays is the art held ready.
				for input in frame
					.inputs
					.iter()
					.filter(|input| input.kind == InputKind::Screen)
				{
					if !touches.iter().any(|(id, ..)| *id == input.id) {
						touches.push((input.id, frame.time, false));
					}
				}
				touches.retain(|(id, ..)| {
					frame
						.inputs
						.iter()
						.any(|input| input.kind == InputKind::Screen && input.id == *id)
				});
				live.holding = touches
					.iter()
					.any(|(_, since, _)| frame.time - since > HOLD_SECONDS);
				reliable
			};
			if reliable && frame.depth.is_some() && frame.time - last_look > LOOK_EVERY {
				impacts(&shared, &session).await;
				last_look = frame.time;
				look(&shared, &session, &frame).await;
			} else if reliable {
				impacts(&shared, &session).await;
			}
		}
		shared.active.set(false);
		shared.live.borrow_mut().lose_device();
		let _ = session.stop().await;
	}

	async fn impacts(shared: &Shared, session: &leptoskit_xr::Session) {
		let requests = shared.environment.borrow_mut().take_requests();
		for request in requests {
			if shared.done.get() {
				break;
			}
			let point = |v: reapers_rules::Vec3| {
				let [x, y, z] = reapers_world::to_platform(v).map(|v| v as f32);
				leptoskit_xr::Vec3::new(x, y, z)
			};
			let ray = Ray {
				origin: point(request.origin),
				direction: point(request.direction),
			};
			let Ok(hits) = session.hit_test(HitTestRequest::ray(ray)).await else {
				continue;
			};
			if let Some(hit) = hits.first() {
				let at = hit.pose.position;
				let normal = hit.pose.orientation.rotate(leptoskit_xr::Vec3::Y);
				shared.environment.borrow_mut().land(
					request,
					super::super::environment::Surface {
						at: reapers_world::from_platform([at.x, at.y, at.z].map(f64::from)),
						normal: reapers_world::from_platform(
							[normal.x, normal.y, normal.z].map(f64::from),
						),
						distance: f64::from(hit.distance),
					},
				);
			}
		}
	}

	/// Reads the room once, where it is wanted: a grid of rays cast against
	/// the platform's depth, taken as a depth picture.
	async fn look(shared: &Shared, session: &leptoskit_xr::Session, frame: &Frame) {
		let Some(source) = frame.depth else {
			return;
		};
		let (pose, fov, eye_height) = {
			let live = shared.live.borrow();
			(live.pose(), live.fov, live.eye_height)
		};
		let wanted = shared.probing.get()
			|| shared
				.survey
				.borrow()
				.as_ref()
				.is_some_and(|survey| survey.wants(&pose));
		let Some(fov) = fov.filter(|_| wanted) else {
			return;
		};
		let (width, height) = crate::platform::viewport();
		let tan_half_height = (fov / 2.0).tan();
		let grid = RayGrid {
			pose,
			tan_half_width: tan_half_height * width / height,
			tan_half_height,
			columns: LOOK_COLUMNS,
			rows: LOOK_ROWS,
		};
		let eye = frame.viewer.position;
		let anchor = shared.room_frame.get();
		// Where this picture's eye is in the frame the hunt is charted and
		// drawn in: the first picture's eye, or this one when it is first.
		let origin = anchor.map_or(Vec3::ZERO, |anchor| {
			from_platform([
				f64::from(eye.x) - anchor[0],
				f64::from(eye.y) - anchor[1],
				f64::from(eye.z) - anchor[2],
			])
		});
		let started = crate::platform::now();
		let total = LOOK_COLUMNS * LOOK_ROWS;
		let mut distances = Vec::with_capacity(total);
		let mut ray_hits = Vec::with_capacity(total);
		for (index, direction) in grid.rays().enumerate() {
			if shared.done.get() || !shared.live.borrow().follows_device() {
				return;
			}
			let [x, y, z] = to_platform(direction);
			let ray = Ray::new(eye, leptoskit_xr::Vec3::new(x as f32, y as f32, z as f32));
			let hit = match ray {
				Some(ray) => {
					session
						.hit_test(
							HitTestRequest::ray(ray)
								.targets(HitTargets::DEPTH)
								.max_results(1),
						)
						.await
						.ok()
						.and_then(|hits| hits.first().copied())
				}
				None => None,
			};
			if let Some(hit) = hit {
				let expected = match source {
					DepthSource::Measured => HitKind::Depth,
					DepthSource::Estimated => HitKind::EstimatedDepth,
				};
				// Each request reads the latest host frame. If the source
				// changes during the grid, try again on the next look.
				if hit.kind != expected {
					return;
				}
			}
			distances.push(hit.map(|hit| f64::from(hit.distance)));
			ray_hits.push(hit.map(|hit| {
				let up = hit.pose.orientation.rotate(leptoskit_xr::Vec3::Y);
				let world_normal = from_platform([up.x, up.y, up.z].map(f64::from));
				let normal = (world_normal.x.is_finite()
					&& world_normal.y.is_finite()
					&& world_normal.z.is_finite()
					&& world_normal.length() > 0.5)
					.then(|| world_normal.normalized());
				RayHit {
					distance: f64::from(hit.distance),
					normal,
				}
			}));
			if index % LOOK_YIELD_EVERY == LOOK_YIELD_EVERY - 1 {
				let _ = crate::platform::sleep(Duration::ZERO).await;
			}
		}
		// Ray casts can outlive the frame they came from. Never chart one
		// after that source has gone silent or the hunt has ended.
		if shared.done.get() || !shared.live.borrow().follows_device() {
			return;
		}
		*shared.last_look.borrow_mut() = Some(super::Look {
			columns: LOOK_COLUMNS,
			rows: LOOK_ROWS,
			distances,
			millis: crate::platform::now().millis() - started.millis(),
		});
		let picture = DepthFrame::from_ray_hits_at(&grid, &ray_hits, origin);
		chart(shared, eye, source, eye_height, &picture);
	}

	/// Calibrates a picture into the survey and the walking grid in one shared pass.
	fn chart(
		shared: &Shared,
		eye: leptoskit_xr::Vec3,
		source: DepthSource,
		eye_height: Option<f64>,
		picture: &DepthFrame,
	) {
		let origin = picture.origin;
		let surveyed = {
			let mut survey = shared.survey.borrow_mut();
			let Some(survey) = survey.as_mut() else {
				return;
			};
			let mut grid = shared.grid.borrow_mut();
			if let Some(height) = eye_height {
				// The platform measures the floor below the eye that is
				// looking, which is not where the hunt's frame begins when
				// the player has moved.
				let floor = height - origin.y;
				survey.measure_floor(floor);
				if let Some(cells) = grid.as_mut() {
					cells.measure_floor(floor);
				}
			}
			match source {
				DepthSource::Measured => survey.add_with_grid(picture, grid.as_mut()),
				DepthSource::Estimated => survey.add_estimated_with_grid(picture, grid.as_mut()),
			}
		};
		if surveyed && shared.room_frame.get().is_none() {
			// The first picture that teaches anything fixes the frame. What
			// the survey and the grid learn from it, and from every picture
			// after, is charted relative to it.
			shared
				.room_frame
				.set(Some([f64::from(eye.x), f64::from(eye.y), f64::from(eye.z)]));
		}
	}
}

#[cfg(test)]
mod tests {
	use std::cell::Cell;
	use std::future::poll_fn;
	use std::pin::pin;
	use std::task::Context;
	use std::task::Poll;
	use std::task::Waker;

	use futures::channel::oneshot;
	use leptoskit_xr::Capabilities;
	use leptoskit_xr::Features;
	use leptoskit_xr::Mode;
	use leptoskit_xr::SessionConfig;

	use super::FrameWait;
	use super::Shared;
	use super::frame_or_wait;
	use super::session_configs;
	use super::until_visible;
	use super::usable_frame;

	fn manual_timer(tick: &Cell<bool>) -> impl Future<Output = bool> + '_ {
		poll_fn(|_| {
			if tick.replace(false) {
				Poll::Ready(true)
			} else {
				Poll::Pending
			}
		})
	}

	#[test]
	fn late_camera_grant_interrupts_a_pending_frame() {
		let shared = Shared::default();
		let tick = Cell::new(false);
		let timer = || manual_timer(&tick);
		let (host, reply) = oneshot::channel();
		let next = async { reply.await.expect("host still owns the reply") };
		let mut frame = pin!(frame_or_wait(next, Some(timer), &shared, true));
		let mut context = Context::from_waker(Waker::noop());

		assert!(frame.as_mut().poll(&mut context).is_pending());
		tick.set(true);
		assert!(frame.as_mut().poll(&mut context).is_pending());
		assert!(!host.is_canceled());

		shared.reopen_camera.set(true);
		tick.set(true);
		assert_eq!(
			frame.as_mut().poll(&mut context),
			Poll::Ready(Err(FrameWait::ReopenCamera))
		);
		assert!(host.is_canceled());
		assert!(shared.reopen_camera.get());
	}

	#[test]
	fn pending_frame_keeps_camera_opt_out_and_retreat() {
		for (can_reopen_camera, declined) in [(true, true), (false, false)] {
			let shared = Shared::default();
			shared.camera_declined.set(declined);
			let tick = Cell::new(false);
			let timer = || manual_timer(&tick);
			let (host, reply) = oneshot::channel();
			let next = async { reply.await.expect("host still owns the reply") };
			let mut frame = pin!(frame_or_wait(next, Some(timer), &shared, can_reopen_camera));
			let mut context = Context::from_waker(Waker::noop());

			assert!(frame.as_mut().poll(&mut context).is_pending());
			shared.reopen_camera.set(true);
			tick.set(true);
			assert!(frame.as_mut().poll(&mut context).is_pending());
			assert!(!host.is_canceled());

			shared.done.set(true);
			tick.set(true);
			assert_eq!(
				frame.as_mut().poll(&mut context),
				Poll::Ready(Err(FrameWait::Ended))
			);
			assert!(host.is_canceled());
		}
	}

	#[test]
	fn a_grant_off_the_screen_waits_for_the_game_to_come_back_before_reopening() {
		let shared = Shared::default();
		let tick = Cell::new(false);
		let timer = || manual_timer(&tick);
		let (host, reply) = oneshot::channel();
		let next = async { reply.await.expect("host still owns the reply") };
		let mut frame = pin!(frame_or_wait(next, Some(timer), &shared, true));
		let mut context = Context::from_waker(Waker::noop());

		assert!(frame.as_mut().poll(&mut context).is_pending());
		crate::platform::set_visible(false);
		shared.reopen_camera.set(true);
		for _ in 0..3 {
			tick.set(true);
			assert!(
				frame.as_mut().poll(&mut context).is_pending(),
				"no reopen is asked of the host out of sight"
			);
		}
		assert!(!host.is_canceled());
		assert!(shared.reopen_camera.get(), "the grant is kept");

		crate::platform::set_visible(true);
		tick.set(true);
		assert_eq!(
			frame.as_mut().poll(&mut context),
			Poll::Ready(Err(FrameWait::ReopenCamera))
		);
	}

	#[test]
	fn retreat_off_the_screen_ends_the_frame_wait() {
		let shared = Shared::default();
		let tick = Cell::new(false);
		let timer = || manual_timer(&tick);
		let (host, reply) = oneshot::channel();
		let next = async { reply.await.expect("host still owns the reply") };
		let mut frame = pin!(frame_or_wait(next, Some(timer), &shared, true));
		let mut context = Context::from_waker(Waker::noop());

		assert!(frame.as_mut().poll(&mut context).is_pending());
		crate::platform::set_visible(false);
		shared.reopen_camera.set(true);
		shared.done.set(true);
		tick.set(true);
		assert_eq!(
			frame.as_mut().poll(&mut context),
			Poll::Ready(Err(FrameWait::Ended))
		);
		assert!(host.is_canceled());
		crate::platform::set_visible(true);
	}

	#[test]
	fn a_session_waits_for_the_screen_and_a_hunt_left_meanwhile_never_starts_one() {
		// Back on screen: the session starts.
		let shared = Shared::default();
		let tick = Cell::new(false);
		let timer = || manual_timer(&tick);
		crate::platform::set_visible(false);
		let mut wait = pin!(until_visible(Some(timer), &shared));
		let mut context = Context::from_waker(Waker::noop());
		for _ in 0..3 {
			tick.set(true);
			assert!(wait.as_mut().poll(&mut context).is_pending());
		}
		crate::platform::set_visible(true);
		tick.set(true);
		assert_eq!(wait.as_mut().poll(&mut context), Poll::Ready(true));

		// Left out of sight: the task ends without asking for a session.
		let shared = Shared::default();
		let tick = Cell::new(false);
		let timer = || manual_timer(&tick);
		crate::platform::set_visible(false);
		let mut wait = pin!(until_visible(Some(timer), &shared));
		assert!(wait.as_mut().poll(&mut context).is_pending());
		shared.done.set(true);
		tick.set(true);
		assert_eq!(wait.as_mut().poll(&mut context), Poll::Ready(false));
		crate::platform::set_visible(true);

		// On screen, nothing waits, and a host without a timer goes on.
		let shared = Shared::default();
		let no_timer: Option<fn() -> std::future::Ready<bool>> = None;
		assert!(futures::executor::block_on(until_visible(
			no_timer, &shared
		)));
	}

	#[test]
	fn camera_enabled_tries_headset_then_phone_then_rotation_with_room_features() {
		let modes = [Mode::ImmersiveAr, Mode::PhoneAr, Mode::Orientation];
		let offered = modes.iter().fold(Capabilities::NONE, |offered, &mode| {
			offered.with(mode, Features::ALL)
		});
		let features =
			Features::PLANES | Features::DEPTH | Features::HIT_TEST | Features::CAMERA_IMAGE;

		assert_eq!(
			session_configs(true, false, offered).collect::<Vec<_>>(),
			modes.map(|mode| SessionConfig::new(mode).prefer(features))
		);
		assert_eq!(
			session_configs(false, false, offered).collect::<Vec<_>>(),
			[SessionConfig::new(Mode::Orientation).prefer(features)]
		);
	}

	#[test]
	fn camera_opt_out_skips_native_ar_even_if_it_is_available() {
		let offered = Capabilities::NONE
			.with(Mode::ImmersiveAr, Features::ALL)
			.with(Mode::PhoneAr, Features::ALL)
			.with(Mode::Orientation, Features::ALL);
		let modes = session_configs(true, true, offered)
			.map(|config| config.mode)
			.collect::<Vec<_>>();

		assert_eq!(modes, [Mode::Orientation]);
	}

	#[test]
	fn camera_opt_out_requests_rotation_without_depth_or_other_features() {
		// Android can advertise estimated depth when it has a camera.
		let offered = Capabilities::NONE.with(
			Mode::Orientation,
			Features::CAMERA_IMAGE | Features::DEPTH | Features::HIT_TEST,
		);
		let mut configs = session_configs(true, true, offered);
		let config = configs.next().expect("rotation is supported");

		assert_eq!(config.required, Features::NONE);
		assert_eq!(config.optional, Features::NONE);
		assert_eq!(configs.next(), None);
	}

	#[test]
	fn camera_opt_out_leaves_only_drag_when_rotation_is_unavailable() {
		let offered = Capabilities::NONE
			.with(Mode::ImmersiveAr, Features::ALL)
			.with(Mode::PhoneAr, Features::ALL);

		assert_eq!(session_configs(true, true, offered).next(), None);
	}

	#[test]
	fn room_capture_requires_a_normal_finite_frame() {
		let rotation = [0.0, 0.0, 0.0, 1.0];
		let position = [1.0, 1.5, 2.0];
		assert!(usable_frame(true, rotation, position, 1.0));
		assert!(!usable_frame(false, rotation, position, 1.0));
		assert!(!usable_frame(true, [0.0; 4], position, 1.0));
		assert!(!usable_frame(true, rotation, [f64::NAN, 0.0, 0.0], 1.0));
		assert!(!usable_frame(true, rotation, position, f64::NAN));
	}
}
