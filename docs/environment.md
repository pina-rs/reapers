# Reading the environment

The aim: a husk should live in the room you are standing in. One that walks should run across your floor and round your furniture, one that flies should stay in your air, and it should only show itself once the phone has worked out where it can go.

This page says how the game does that, where the depth comes from, what was learned doing it from the camera alone, what it still cannot do, and what would come next.

## In the leptoskit game

The Rust game (`crates/reapers_app`) reads the room differently from the Flutter one, though it keeps every number of the map itself. Depth comes through `leptoskit_xr`: from the phone's own AR where it measures depth, and from the Flutter game's depth model, run by the `xr` plugin on the camera's picture, where it does not:

1. **Following the phone or headset.** A solo native hunt prefers `ImmersiveAr` (passthrough over the panel) where the headset offers it, then `ImmersiveVr` with controller tracking when it cannot pass through or the player declines the camera, then `PhoneAr` (ARKit, ARCore) with planes, depth and the camera's picture, and finally `Orientation` (the rotation sensor, with the camera's picture where the phone has one) or a dragged finger (`hunt/pose.rs`, `hunt/xr.rs`). A declined camera asks for neither camera nor passthrough. The current Quest offers no platform depth, planes or hit tests; a future able passthrough may take `DEPTH`, `PLANES` and `HIT_TEST`. In an immersive session the head aims, the trigger fires once per press and the squeeze holds ORB; scene-space sigil, aim and capture cues stand in for the panel HUD, and virtual furniture is drawn only in `ImmersiveVr`, never over passthrough. Rifts keep their existing session order, and the browser asks only for `Orientation`: its `immersive-ar` would take the page away from the game's own canvas.
2. **The camera's picture behind the hunt.** Both phone runners enable XR's `scene3d` feature: registering only its tracking plugin does not connect the camera feed to GPU views. In the native apps the hunt's and the rift's `Scene3d` ask for the camera backdrop. While a session gives the picture, the host draws the scene over it from the platform's own view of the room, and the game drops its drawn room and its ground so the room itself shows through. The rules place a husk around a player at the origin; the platform draws from where the phone really is, so the husk is placed around the phone's tracked position (`Arena::anchor`).

   The permission that picture needs is settled before a session starts, never inside one (`hunt/camera.rs`). The blade's press is the intent: it looks at the OS's own state first, so a camera the player already granted opens without a second question, and only a permission that is not already granted is put to the OS. The look is its own panel, not the prompt's: the player is told the phone is being checked, never asked to allow a prompt that is not on screen. Its answer decides what the player sees next — the hunt, a refusal that can be asked again, a refusal the OS will not repeat (with **Open Settings**, which only that button opens), a device that forbids it, or a host with no permission to ask (a browser, a headset, a desktop). A look the platform does not answer within five seconds, or a prompt left standing for forty, is abandoned. A failed foreground check or prompt shows **Camera status unavailable**, and **Check again** reads permission without prompting. A late answer to the abandoned question has no effect. The gate also checks without prompting once a second while the player is in Settings and every four seconds for a minute when a running session has no picture, because a session that opened without the camera stays that way: the grant is handed to the running session as `Session::configure`, not assumed to fix itself. None of those looks is made while the game is off the screen, and a grant is acted on only while it is on it: a player who allows the camera in Settings comes back to a game that reads the grant at once and only then starts the session or reconfigures the running one, so the camera never opens behind Settings. A refusal is never repeated on its own, and **Continue without the camera** starts the hunt on the rotation sensor and a finger instead, which no session then asks for the picture behind. The hunt's and the rift's redraw fingerprint includes the picture and the question, so a grant at rest changes the screen without waiting for the phone to move.
3. **Depth without the picture.** The game's Wasm never sees the platform's depth picture; it can only cast a ray and be told how far along it the depth was. So, about once a second while the sigil is traced and the phone is steady, it casts `RayGrid::sparse`'s 12 by 28 rays through the view against the platform's depth. Each platform answer also carries the surface normal at the hit, and `reapers_world::DepthFrame::from_ray_hits` turns the distances and normals into a depth picture: a 2 by 2 cell is filled only where its four normals agree and its points are coplanar, and a single row of up-facing hits rebuilds a level top such as a counter's or a desk's. A rebuilt top reaches no more than 6 cm past the rays that saw it, less than one cell of the 10 cm room grid, so a ray grazing a table's far edge cannot invent a table stretching toward the horizon. Each ray is still a question the host answers, so the grid is coarse; 28 rows is the vertical budget that matters. A 0.75 m desk 2.5 to 3.1 m away covers only about three degrees of the view from a standing eye: 28 rows put one within 2.6°, while 16 rows put one 4.5° apart and can step over the top entirely. A look is therefore 336 hit tests, yielding to the event loop every 24. In the drawn kitchen this finds the floor to a millimetre, the counter's front and height to a few centimetres, and now its top as a ledge a husk can leap onto; a phone-resolution survey of the drawn desk comes out at 75 cm, and an ape can reach it from the floor and leap back down.

   A cold-start depth bench on the Seeker on 2026-12-12 (`CARGO_PROFILE_LEPTOSKIT_SMALLEST_DEBUG_ASSERTIONS=true REAPERS_DEPTH_PROBE=true leptoskit build --platform android`) spent its first four seconds with no depth at all, then answered 336/336 rays from estimated depth about five seconds after Start, at 200 to 312 ms a sweep. The phone pointed 86 degrees down, so neither the floor nor the table route was verified. A walker practice waits up to seven seconds for a charted room when the phone supports active depth, and can be skipped immediately. For hunts, build with `REAPERS_ROOM_OVERLAY=true` rather than `REAPERS_DEPTH_PROBE=true`.
4. **The floor is measured, not found.** The platform's planes give the floor: the lowest plane facing up, or one it calls the floor. Its height under the phone goes to `RoomMap::measure_floor`, and every picture is then scaled to it. The platform's metres are real; the model's are not, and where it reads the depth, scaling to the measured floor is what divides its error out, as it did in the Flutter game. On the Seeker, which finds no planes, the floor is the mean of the floors the pictures found, taken back to where the hunt began. The plan and the room's grid both use that one estimate, so the grid a husk walks is always one the plan agrees with.
5. **The rest is unchanged.** `RoomMap`, `OcclusionMap`, the cover, the ledges and `sigil_plan` are the Flutter arithmetic, ported to `crates/reapers_world` with no camera, sensor or clock in it, and tested there against the same rooms drawn by hand.
6. **Hiding the husk.** The Flutter game cut the husk away pixel by pixel with a shader. `leptoskit_3d` draws only its own materials, so the game fades the whole husk when the occlusion map says its middle is behind something. Where the host composites the scene over the camera with depth (`leptoskit_xr::host::scene3d::draw`), that depth hides it exactly.
7. **Depth where the phone measures none.** The Seeker, ARCore phones without the Depth API and iPhones without LiDAR get depth from Depth Anything V2 Small, the model the Flutter game shipped (see below), which the `xr` plugin runs on the camera's picture about once a second, off the thread that draws (`leptoskit_depth`). `leptoskit.toml` names it (`[native.plugin-options.xr] depth-model`); it is 27 MB and not committed, so `cargo xtask fetch-depth-model` fetches it, with its Apache-2.0 licence, from the repository's `depth-model-v1` release into `assets/depth`, and `build.rs` bundles it. A build without it runs, and those phones read no room. Rays cast against an estimate meet it from where the phone was when the picture was taken. The frame identifies measured and estimated depth (`DepthSource`), and each ray hit identifies the source it actually used. On a phone that finds planes but measures no depth (an ARCore phone without the Depth API, an iPhone without LiDAR), `RoomSurvey::add_estimated` finds each picture's own floor and charts its lengths in multiples of that floor. The measured AR floor supplies the final metre scale, so a model that reads a whole picture long or short does not move the floor or furniture. An estimated picture without a usable floor cannot borrow the measured floor as its scale. A scan whose ray hits change source is discarded and retried. The Seeker, which finds no planes, still reads each picture against its own floor, as the Flutter game did.

A missed weapon use also casts its original ray against the platform's planes and depth. The nearest valid surface, within the weapon's reach, gets a mark aligned with its normal. Bullet tracers stop at that surface; blades leave cuts, pointed weapons punctures, blunt weapons cracks, Cinder a scorch and Rime frost. Gale and the bell leave brief pressure and dust rings. These are projected world-space decals and sparks, not a destructible mesh or a material classifier. At most 64 marks are kept for 45 seconds in the current hunt. No hit creates no mark. An orientation-only phone keeps rotational alignment but cannot keep a mark fixed as the player walks; estimated depth also carries the model's scale error.

What runs where:

| Where | Pose | Room read | Behind the husk |
| --- | --- | --- | --- |
| iPhone with LiDAR (ARKit) | 6DoF, platform | yes: depth rays and planes | the camera's picture |
| iPhone without LiDAR, Android with ARCore but no Depth API | 6DoF, platform | yes: rays against the model's depth, and planes | the camera's picture |
| Android with ARCore and its Depth API | 6DoF, platform | yes | the camera's picture |
| Android without ARCore (the Seeker) | rotation sensor | yes: rays against the model's depth | the camera's picture, through Camera2 |
| Meta Quest | 6DoF, headset | no platform depth; the drawn graveyard for a ground hunt | passthrough over the panel, or a virtual room after an opt-out |
| Browser on a phone | `deviceorientation` | no | the drawn room (`hunt/room.rs`) |
| Desktop browser, simulator | a dragged finger | no, or the drawn room | the drawn room (`hunt/room.rs`) |

**Hardware verification.** Native models, cold launch and reopening the guest in the same Android process have been checked on the USB-connected Saga (Adreno 730), using `leptoskit device`. The native host must install its asset reader before the guest queues the first model; waiting until the first scene view exists leaves that first scene showing its fallback outline. The app also keeps the GPU view mounted when its loading placeholder disappears, and replaces a previous guest's scene slot before loading into the same ID. Scene batches wait for reset and prior-batch acknowledgements, and asset and pointer listeners wait for that setup; otherwise an early poll can mistake a not-yet-created scene for a closed one and retain its outline forever. Forgetting a scene closes it even while an old view still holds a reference. Portrait Camera2 composition, estimated floor depth, the reaper following a rightward drag, and an off-target shot changing ammunition from six to five with a surface chip and sparks were observed on the phone. A Solarian enemy also rendered in the camera view. No GPU reset appeared in the captured app log across those hunts and reopenings. Both phone packages build; iOS and the other weapon effects still need their own hardware runs. The rules, room mapping and surface impacts have automated coverage. These live checks remain:

- **Phone orientation and camera views:** verify upright portrait at launch and while turning the handset. Check camera composition on other phone models and that the husk stands where a surveyed room places it. The practice's wide-viewport acquisition test in `hunt/view.rs` still covers the measured 2280×1080 viewport, both hand rolls, a 32° camera lens, and the same five wall-clock seconds as portrait.
- **The sigil's first breath:** that the screen says it is finding its bearing until the first pose arrives, then hangs the first light where the phone points, starting on the light nearest the height the phone is held at, and that a gap in tracking frames freezes the light instead of swinging it. A practice hangs one light on its stray's own first place instead, and follows a corrected first heading until it can see that place. The player-facing wording for turning, holding still and dragging is in `hunt/view.rs` and `locales/en.arb`.
- **The Seeker:** Camera2's picture and its orientation, and how long the model takes a picture there. The Flutter game took half a second on two cores through ONNX Runtime; `leptoskit_depth` runs it through `tract`, which was within 1.35× of ONNX Runtime on a Mac. Watch that the game still draws smoothly while it runs.
- **Meta Quest:** the switch from the panel into passthrough and back, and the virtual-room fallback after an opt-out. Check that the 3D sigil, aim and capture cues stand in for the panel HUD, that head aim, trigger fire and squeeze hold agree, and that the virtual stone sits on the grid at the fixed tracked origin. The current Quest has no platform depth, so the stone comes from the drawn graveyard rather than a scanned room. A real Quest headset still needs validation.

`REAPERS_DRAWN_ROOM=true` (debug builds) plays every hunt in the drawn kitchen, read as if the platform had seen it, with its edges drawn where the camera's picture would be. `REAPERS_DEPTH_PROBE=true` opens the depth bench: what the platform reports, and the last grid of rays as a picture, nearest brightest, with how long the look took.

## Reading a room into a `RoomGrid`

`crates/reapers_world` also turns the same depth pictures into the game's `RoomGrid`: the 10 cm, gravity-aligned grid of floor, levels, obstacles, walls and hidden floor that `reapers_rules::room` moves a husk through. `RoomGridBuilder` is the phone's side of it. It is arithmetic only, like `RoomMap`, and `crates/reapers_world/tests/room_grid.rs` holds it to rooms drawn by hand: a desk, a desk and chair, a sofa and a counter.

1. **Flying pixels.** A pixel whose depth differs from a 4-neighbour by more than 5% is the model blurring across a silhouette, so it is dropped. One pixel of smear is enough to grow a ramp past a desk's edge; the 4-neighbour test only sees a band that wide.
2. **Unproject and scale.** Points are unprojected through the picture's pose exactly as `RoomMap` does. Each picture's lengths are divided by its own floor and taken back to the room's metres, so a picture that reads the whole room long or short leaves no trace in the furniture's heights.
3. **A 5 cm grid, with carving.** Points go into 5 cm cells, each holding a histogram of heights in 4 cm bins. A stride-4 set of rays records the lowest height at which it crossed each cell before hitting something; a point well above that stands in free space the ray saw through, and is dropped.
4. **Tops, levels and obstacles.** The highest bin with two points is a cell's top. A 3 by 3 plane fit, level within 3 cm and 10°, marks the tops that are level. Those are histogrammed in 1 cm bins, smoothed over 2 cm, and peaks covering at least 0.08 m² become the room's levels. Every top within 6 cm plus 1 cm for every metre away snaps to a level; the rest become obstacles at their own height.
5. **Room axes.** The horizontal directions of vertical structure are folded to one quarter turn, and the grid is turned to their peak, so a desk's edge is a run of cells rather than a staircase.
6. **Downsample.** A majority vote of the 5 cm cells into the game's 10 cm grid.
7. **Hidden floor.** Floor no picture saw, directly behind something standing up from the player's eye, is marked hidden rather than unknown, so a husk may stand there to hide.

The grid is 10 m square, centred on the hunt's origin, so a drawn room's walls come inside it with a margin. A hunt whose husk walks charts every picture the survey takes while the sigil is traced, a frame after the survey's own (`hunt/xr.rs`), and the finished grid goes into the hunt's plan when the fight begins; the drawn kitchen is read from ten pictures round the arc ahead. Each picture carries where the phone's eye was when it was taken — across the floor and up and down — and is charted there in the frame of the first picture the survey accepted: a player who shifts, rises or stoops while tracing still reads one room, and the fight is drawn in that same frame. The plan and the grid take the same floor. A cell is a wall only where a picture read a top up to the eye, so a counter's top is furniture to stand on and the room's own walls are surfaces a husk can plant a foot on and push off: `REAPERS_ROOM_OVERLAY=true` draws the grid over the fight as the husk reads it. The constants and their reasons are in `crates/reapers_world/src/room_grid.rs`, and the pipeline is section 3.2 of [the research](research/husks-in-the-room.md#32-recommended-extraction-pipeline-phone-side-not-deterministic-need-not-be). On this Mac, in release, a 252 by 448 picture takes 5 to 8 ms to chart and a finished grid about 2.6 ms.

Once the fight begins, everything the game shows is drawn from where the phone actually is: the platform composites the 3D scene over its camera picture from its own view of the room, and the flat marks over it (the ring under the husk, its seals, the orb's ring, where to look when it is out of view, the debug grid) and the husk's fading behind cover are all placed from the eye the camera draws with, brought back into the chart's frame. A player who has moved since the room was charted still sees every mark sitting on what it names.

The sections below describe the Flutter game, which read the room from the camera's picture with a depth model. Its measurements are kept because they are what the map's numbers were tuned on.

## What is built (Flutter)

On a phone with a camera and motion sensors, the Flutter hunt saw the room:

1. A hunt opens with "Something is nearby", and the husk's sigil hangs in the air around you: a few lights to rest the ring on, one after another.
2. The lights are where the camera needs to look: over the floor for a husk that walks, at head height for one that flies, spread across the arc the husk will keep to. Holding still on each one gives the phone a steady look there.
3. From what it sees, the phone finds the floor, measures how far below the phone it is, and maps how far the floor is clear in each direction.
4. When the last light catches, the husk gathers into view inside the sigil's arc. No room is too small: where the floor is tight the husk stands closer, down to 0.8 m.
5. A walker stands on the measured floor and runs round whatever is in the way. A flier keeps clear of walls and cupboards.
6. A husk uses the furniture: it leaps onto a counter or a table, and ducks behind one where there is room beyond it. Whatever stands in front of it hides it on screen.

Nothing leaves the phone but the plan. What the hunt keeps of your room is a few hundred bytes: the height of your eye, one distance for each of 72 directions, and for each, the height of what stands there, where to hide behind it, and whether its top is a ledge.

Three things were decided on 2 October 2026 and shape all of this:

- **A depth model is bundled with the game.**
- **The Seeker comes first.** It has no ARCore, so the camera picture is all there is to go on.
- **The floor is measured, not assumed.** The game no longer takes you to be standing.

## How it works (Flutter)

### The model

- **What:** Depth Anything V2, the small model, in the version its authors fine-tuned on indoor scenes to answer in metres. It looks at one ordinary picture and says how far away each part of it is.
- **Where from:** the authors' own repository, `depth-anything/Depth-Anything-V2-Metric-Indoor-Small-hf`, at a pinned revision.
- **Licence:** Apache-2.0. The small model is the only size released under it; the larger ones are non-commercial. The licence text ships with the model in `reapers_flutter/assets/depth/`.
- **Size:** 27 MB in the build, after its weights are stored as 8-bit numbers. At full precision it is 99 MB.
- **Speed on the Seeker:** about half a second a picture on two cores, leaving the rest to draw the game. The full-precision model took 0.87 s.
- **How it is built:** `dart tool/build_depth_model.dart`. The conversion script is Python, because the model's tooling is. The result is committed, so nobody needs to run it to build the game.

It runs through ONNX Runtime (the `flutter_onnxruntime` plugin), off the thread the game draws on.

### The lens

The phone is asked for its camera's focal length and sensor size. The Seeker answers 5.24 mm on a 7.68 × 5.76 mm sensor, which is a view 72.5° tall when held upright. The game had been drawing husks through an assumed 62° lens, so they slid against the room as the phone turned. They are now drawn through the camera's own.

Only Android answers so far. On anything else the 62° guess stands.

### The floor

Each picture becomes a cloud of points around you, and gravity says which way is down. The floor is the lowest level surface that is a fair share of the level surface in the picture: lower than the table tops, and bigger than the stray points a depth model always leaves below it.

Every other length in that picture is then measured in multiples of its own floor depth. Only the floor depth, taken across all the pictures, is trusted in metres. That matters for two reasons:

- A depth model reads a whole picture long or short together. Measuring against each picture's own floor keeps one picture's furniture in step with the next one's.
- It puts a husk's feet on the floor the camera shows even when the model's metres are wrong. If everything reads 20% long, the floor is 20% lower and the sofa 20% farther, and a husk standing in front of that sofa covers exactly the same patch of the picture. Only its size is out, by the same 20%.

Once three pictures agree where the floor is, a picture that puts it more than a quarter away from them is set aside. That is what a picture of a table top with no floor in it looks like.

### What stands in the way

Around you is a map of 72 slices by 90 rings. A point on the floor marks its cell clear. A point higher than the floor and lower than the husk's head marks it taken. A slice is clear out to its first taken ring, or to the end of the floor that was seen.

A husk keeps half its own width back from that, and the room it has opens out gradually to either side of an obstacle, so that it curves round the front of a sofa instead of swerving at its corner.

For a husk that flies, what matters is whatever stands up into its band of air. Floors and ceilings are left out of that: they are not walls.

### What it is, and what is behind it

Every view that has a floor in it is also charted for furniture: in each cell of the same map, how many points stand above the floor (no higher than the eye: anything taller is a wall), how high they are, in bins of 4% of the floor depth, and which of them lie on a level surface. For each slice the map then finds:

- **Its front**, where the way stops.
- **How far back it runs**, for as long as there is something there, over a gap of one ring at most.
- **Its top**: the highest bin with three points in it. That is the cover.
- **Whether the top is a ledge**: at least 12 level points around the top, and at least 35% of the points there.
- **Room behind it**: the next thing standing beyond it, or floor seen beyond it. A husk hides there only where the gap is wider than the husk. Where nothing was seen behind (a cupboard taller than the eye), nothing hides there.

For a husk that flies, only a ledge matters, and its reach is brought in to the ledge's front, so that it can come down on it.

The plan carries all of this as three more numbers a slice: the cover's height in centimetres, where to hide behind it in decimetres, and one bit for a ledge. It is 225 bytes, up from 72. `HuntPlan` encodes it and `tests/room_cover.rs` in `reapers_rules` checks how husks use it.

### Hiding the husk

The first game hid a husk behind the room with an occlusion map: for every quarter-degree of direction all the way round, from 72° below the horizon to 48° above, how far away the nearest thing standing in the room was, with the floor left out so it never hid a husk standing on it. A fragment shader found where each pixel's ray entered the husk's body (taken as an ellipsoid), and cut the husk away where the room's nearest thing along that ray was nearer, fading over 12 cm either side. The camera's own picture of the counter showed through.

Platform depth gives this for free and better: ARCore and ARKit both hand over a depth image per frame, aligned with the camera, which `leptoskit_3d` can test each pixel of the husk against as it is drawn. It follows the phone as it moves, where the map was taken once from where the player stood.

## What reading rooms from the camera alone taught

From 1 October to 7 November 2026 the game read rooms with no AR framework at all, because the phone it was built for, the Seeker, has none. A depth model looked at single camera pictures and said how far away each part was; the room was put together from those. These are its findings.

### The lens

The phone was asked for its camera's focal length and sensor size. The Seeker answers 5.24 mm on a 7.68 × 5.76 mm sensor, which is a view 72.5° tall when held upright. The game had been drawing husks through an assumed 62° lens, so they slid against the room as the phone turned. They were then drawn through the camera's own. Whatever draws the camera hunt must take the field of view from the camera, never assume one; ARCore and ARKit both report it.

### The floor

Each picture became a cloud of points around the player, and gravity said which way was down. The floor was the lowest level surface that was a fair share of the level surface in the picture: lower than the table tops, and bigger than the stray points a depth model always leaves below it.

Every other length in that picture was then measured in multiples of its own floor depth. Only the floor depth, taken across all the pictures, was trusted in metres. That mattered for two reasons:

- A depth model reads a whole picture long or short together. Measuring against each picture's own floor kept one picture's furniture in step with the next one's.
- It put a husk's feet on the floor the camera showed even when the model's metres were wrong. If everything reads 20% long, the floor is 20% lower and the sofa 20% farther, and a husk standing in front of that sofa covers exactly the same patch of the picture. Only its size is out, by the same 20%.

Once three pictures agreed where the floor was, a picture that put it more than a quarter away from them was set aside. That is what a picture of a table top with no floor in it looks like.

### How far to trust a depth model

**Against rooms of known depth** (nine pictures from the NYU Depth v2 validation set, which come with depth measured by a sensor), Depth Anything V2 small, metric indoor:

| Picture shown to the model | It reads distances | Shape still wrong after correcting for that |
| --- | --- | --- |
| 518 pixels on the short side (what it was trained at) | 3% long | 9% |
| 392 | 18% long | 9% |
| 308 | 33% long | 9% |
| 252 (what the game used) | 45% long | 10% |
| 196 | 56% long | 12% |

- The smaller the picture, the longer it reads, but steadily: from one room to the next the factor varies by about 7% at every size. So it was divided out, by a curve fitted to this table and the camera's focal length. On the Seeker that is a factor of 1.39.
- Storing the weights as 8-bit numbers changed the answers by 1 to 2% and the accuracy not at all. That took the model from 99 MB to 27 MB.
- With that correction, on nine upright crops of those pictures, the model read between 13% short and 14% long.
- On the Seeker it took about half a second a picture on two cores, leaving the rest to draw the game. The full-precision model took 0.87 s.

**The floor-finder on real pictures.** Run on the same nine pictures, which are cluttered dining and sitting rooms, the map found the floor within 17% of where the measured depth put it in eight. In the ninth, a table fills the view with no floor showing, and the table was taken for the floor; that is the case the "set aside" rule above is for. Where the floor was clear in the measured depth it was clear in the model's, and the chairs and tables were in the same places.

**Against rooms drawn by hand**, where the right answer is known exactly, 17 tests covered standing and sitting, a table that is not the floor, a sofa that blocks, a sofa with room in front, depth that is noisy, depth that is wrong by a fifth, and pictures that disagree with each other about scale.

Put together: the floor was found within 10 to 15% of its real depth, and a husk's feet sat on the floor in the picture regardless. It was fooled sometimes.

### What the first real run showed

On 2 October 2026 the game was scanned in a real room for the first time, on the Seeker, and its log was read as it ran.

- **The floor was found**, 1.40 m below the phone in the first pictures, which is a plausible standing height. Nobody measured it.
- **The scan never finished.** After thirty pictures it had read 80° and found none of it to have room for the husk. The rule then was that a husk needed 1.2 m of clear floor plus half its own width, all along an arc of 115°, or it would not appear. A furnished room does not have that. The rule is gone: a slice is read once it has been seen, and a husk in a tight place stands closer.
- **The floor moved**, from 1.40 m to 0.55 m, over the run. Either the phone was lowered or it was shown a table or a bed: the floor is the lowest level surface in view, so a husk will stand on a table if that is all it is shown. Pictures that disagree with the rest by more than a quarter are set aside, which slowed the scan while the two disagreed.

What the log could not say is whether the map matched the room: whether the directions it called tight had furniture in them. That needed someone looking at the room.

On 3 October 2026 the scan was reported to work, with a request for something clearer to do than sweeping: a pattern to trace, harder for harder husks. The scan became the husk's sigil ([gameplay.md](gameplay.md#drawing-it-out)). Its lights are placed so that tracing it does what the sweep was for: the phone looks over the floor across the whole arc, and holds still at each light long enough for a sharp look.

## What it cannot do

- **Read the room in the browser.** It turns, but has neither depth nor the camera's picture.
- **Validate positional aim on a phone yet.** A positional hunt records the phone's eye relative to the chart and judges shots, reach, orbs and visibility from that eye. The fight pauses when tracking is unreliable or the eye leaves the provisional one-metre stance. The Seeker reports rotation only and plays from the origin. Positional alignment still needs ARKit or ARCore hardware validation.
- **Trust Studio after resuming on the Seeker yet.** A black Studio view after resume and the GPU's recovery still need a fresh device check; this change has not verified either.
- **See a fresh room during the fight.** Visibility follows the current eye through the charted grid or the plan's thin walls, but the chart is still the one read before the fight. A heightfield cannot describe what lies under an overhang.
- **Notice a change.** The plan is made once, before the hunt. Move a chair and the husk walks through it.
- **Know the ceiling.** A flier's air is capped by its own rules, not by the room.
- **Tell a sofa from a counter.** It knows how tall something is and whether its top is level, not what it is.
- **See in the dark, or through glass and mirrors.** Neither depth sensors nor depth models do.

## What would come next

In the order I would do them:

1. **Try it in real rooms and tune it.** Cover and ledges have only been tried in rooms drawn by hand: whether real counters read as ledges, and whether the cut lines up with the real edge, needs a phone in a kitchen.
2. **Read the room again during the fight**, so a chair that moves stops hiding the husk. Platform depth arrives every frame, so this is a matter of rebuilding the plan, not of taking more pictures.
3. **Measure the model on the Seeker** and tune how often it looks, against how smoothly the game draws.
4. **Naming things, on the server.** It has been said that frames may be sent if it makes things better, and asked that descriptions be sent in place of pictures. The plan is already that description, and already travels with every hunt. What a server could add is meaning: which obstacle is a sofa to hide behind, which is a table to stand on. That needs a few small pictures, a vision model, and a key for it. Nothing here sends a picture anywhere, and I would want a consent screen and a rule about not keeping them before anything did.

## The Seeker's GPU

`leptoskit_3d` makes the same choice for the Rust game: on Android it draws with OpenGL ES unless the manifest asks for Vulkan, for this reason. The environment map it lights with is baked once per device and shared by every scene.

On 3 October 2026, driving the game on the Seeker against a running server, the text started drawing with letters missing and NFT pictures came out as noise, and stayed that way until the game was restarted. The phone's log said why: Impeller's Vulkan backend had waited too long on the GPU, and MediaTek's driver had declared the GPU lost and reset it. Anything uploaded before the reset (the atlas the letters are drawn from, the pictures) was broken after it, and the driver went on timing out every ten seconds for as long as the game ran, taking the phone's own status bar with it.

Three things set it off, found one at a time by opening and leaving hunts while reading the log:

- **Baking the sky's lighting.** The same night-sky environment map was baked afresh for every scene: about 0.4 s of GPU work each time a hunt or the sanctum opened. It was then baked once, at a quarter of the default size, and shared.
- **Drawing at the screen's full density.** The Seeker's screen is three physical pixels to the point, and its GPU (a two-core Mali-G615) drew the lit, bloomed sanctum at about 30 frames a second. The 3D was then drawn at no more than two pixels to the point, which is as sharp at arm's length; the sanctum ran at about 45.
- **Closing the camera.** Even with both of those fixed, the reset came a tenth of a second after the camera hardware closed, every few hunts. That was between the camera plugin, the engine and the driver, not the game.

So the Flutter game's Android build drew through Impeller's OpenGL ES backend instead (`io.flutter.embedding.android.ImpellerBackend` in the manifest). There, the same moments are at worst a slow frame: eight hunts opened and closed and a minute idle gave no resets, no timeouts and no stalls at all. iPhones draw through Metal and are untouched.

For the leptoskit app, the same three rules hold for whatever draws the 3D and the camera on Android: bake an environment map once and share it, never per scene; cap the 3D at two pixels to the point; and before trusting a backend, open and close hunts on the Seeker while reading its log. If Vulkan resets again, OpenGL ES is what held.

## The Seeker has no ARCore

For the record, since it is why the first game read rooms from the camera picture, and why the Seeker plays in the open now:

- Google Play Services for AR is not installed on the Seeker, and the phone does not report the `android.hardware.camera.ar` feature that certified devices do. Both checked over `adb` on 1 October 2026.
- No Solana Mobile device is on [Google's list of ARCore supported devices](https://developers.google.com/ar/devices).

## Device behaviour the camera hunt must keep

Learned on the Seeker, and kept as requirements for the hunt on `leptoskit_xr`:

- The screen stays on while the game is visible. Movement and stillness do not reset the display's idle timer, so the game holds the screen awake itself; the flag stops applying when the game is backgrounded, and the phone's display-timeout setting is unchanged.
- The camera runs only while the game is on screen. "On screen" is `leptoskit::lifecycle`'s answer, read in one place (`platform::visible`): on Android the activity until it is *stopped*, so the OS's own permission dialog, which only pauses it, keeps the camera; on iOS the scene until it enters the background; in a browser `document.visibilityState`. LeptosKit's host closes a phone session's camera when the app is stopped and reopens it on return (on the Seeker the camera goes within about a second of `HOME`; the host promises at worst Android's stop timeout, about ten seconds), and a session started or reconfigured out of sight waits in the host until the app is back. The game does not lean on that alone: its permission gate asks nothing out of sight, `hunt/xr.rs` starts no session and asks for no camera until the game is back, and leaving a hunt out of sight still ends its task. The music and the effects are held while the game is hidden and carry on when it returns. A host that cannot say (an app shell built before the lifecycle existed answers `Unavailable`) is taken to be on screen, as before.
- Camera handover is serialized across hunts: a new hunt waits until the previous one has finished closing its camera. This also applies when a player leaves while the camera is still opening. The hunt that is letting go must never wait on a frame that will not come: `hunt/xr.rs` races its frame against a half-second wait and looks at its stop flag between frames, so a backgrounded app or a closed scene cannot leave the next hunt behind the camera lock.
- The camera's permission and the session are two separate lifetimes: a refusal, a grant in Settings and the next hunt all have to be able to start the picture, so a session is reconfigured when a grant arrives and a new hunt always starts a new session after the old one has closed.
- A scripted journey that opens two hunts, completes them and an immediate rematch, then returns to the threshold, is how camera reopening was checked on the hardware. It must run in a separate install with a volatile player, never against the player's own install and save. `leptoskit device` and `leptoskit test` are where it goes next.
