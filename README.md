# Roadbound Ultra for Mac

Open **Roadbound Ultra.app**. Your first drive starts by the lake on Azure Pass, a 5.23 km loop with side roads. This is an original Rust driving game for Apple silicon. The older Roadbound.app is a separate 2D prototype.

## Drive with the G29

1. Connect the wheel and its pedals. Wait for the wheel to finish its own startup, then release the pedals. Look for **G29 / USB** in the upper left.
2. Hold the wheel straight and press **Z** to center it for this drive. When the reported steering angle starts far from the default midpoint, the game takes an initial center reading on connection.
3. Try the accelerator and brake separately. The lower-right bars show what the car receives. **C** switches between chase, cockpit, hood, and rear-quarter cameras.
4. Open the unified settings with **G**, then select its **WHEEL** section (or press **J**). For custom calibration, press **C** there. Press **Return** once in each position requested on screen. Center the wheel and release every pedal, then hold a right turn, gas only, brake only, and finally clutch only. Release each control before the next. Press **S** at the clutch step to keep the default clutch range. Backspace on this screen restores defaults.
5. **Esc** pauses or resumes. Release the gas when resuming. If you leave the road, **R** resets to the nearest street.

The game reads the native Logitech G29 USB joystick interface (046d:c24f) in shared mode. The screen shows KEYBOARD while waiting for it. Wheel input reconnects automatically.

### Manual shifting

Open **G → Shifter**, choose a transmission and select **Save & drive**.

- **Paddles:** Right paddle shifts up; left paddle shifts down. At a stop, tap the left paddle to step from **1 → N → R**. Tap the right paddle to go back **R → N → 1**. Pull both for neutral. **B** (or the configured Drive / reverse wheel button) still switches between reverse and first at a stop.
- **H-pattern:** Plug the lever into the G29 wheel base and move it through its gates to check the live readout. The HUD shows the engaged gear. With **5-speed** selected, the sixth lever position is **reverse**. A dedicated reverse position also works. In **6-speed**, the lever's sixth position remains a forward gear.
- **5-speed / 6-speed:** Sets the number of forward gears in either manual mode.

Press the clutch to disengage drive, then ease off through the bite point as you add throttle. In manual mode, select a gear with the lever or paddles while the clutch is down. The pedal also disconnects drive in **Automatic**, which handles gear selection for you. The driving HUD shows clutch travel alongside gas and brake. If the meter doesn't reach 100% or reacts at the wrong point, open **G → Clutch setup** to recalibrate just that pedal. Neutral lets the car coast. Stop before changing direction.

In either manual mode, shifting into gear while moving without using the clutch briefly brakes the car. A shift into a gear with a bigger RPM mismatch causes a stronger jolt.

## Wheel settings

Press **G** for the unified settings menu (performance, vehicle, engine, graphics, weather, traffic and driving feature controls). Its logarithmic **Top speed** slider ranges from **60 to 1,000 km/h**; the selected speed is divided evenly across the available gears. Speed saves with grip/body/paint in `garage.json`. Select the **WHEEL** section or press **J** to access G29 setup in the same menu. Click the tabs, drag sliders or use Tab and the arrow keys. **Save & drive** and **Esc** save tuning, button assignments and transmission mode to `~/Library/Application Support/Roadbound Ultra/controls.json`. Quest VR is started/stopped with the clickable bridge row in the main settings section.

- **Steering & pedals** adjusts the input range from 180 to 900 degrees, steering curve, center and pedal dead zones, brake sensitivity and steering inversion. The range is a software mapping. It does not move the physical stops. The animated wheel shows calibrated travel assuming 900 degrees. The percentage shows the resulting steering command.
- **Force feedback** offers a speed-sensitive centering spring using the G29's native IOKit force-feedback interface. SDL 3.4's HIDAPI Logitech driver takes the wheel off that path but cannot play haptic effects, so Roadbound disables it before SDL starts. Center the G29, release the accelerator, select **Steering spring**, then **Save & drive**. The switch and strength are saved across launches. **FFB ACTIVE** on the HUD means the driver accepted the effect. The spring starts at about 3 km/h, eases when the car slides, and stops when you pause or switch apps. Press **I** to toggle it and save that choice. If the connection drops, center the wheel and lift off the accelerator to reconnect. If another app has the motor, close it so Roadbound can retry.
- **Buttons** lets you click an action and press the desired button on the G29. Reusing an assigned button swaps the two assignments. Esc cancels a pending assignment.
- **Calibrate** guides you through steering and all three pedals. **Set center** stores the current position as straight ahead. **Reset tuning** restores the sliders and button assignments while preserving calibration. Backspace during calibration restores the original USB mapping.

## Controls

| Key | Action |
| --- | --- |
| W / S / A / D or arrows | Drive forward, brake/hold to reverse, steer |
| Space | Handbrake |
| B | Toggle drive and reverse when stopped in Automatic or Paddles mode |
| C / V | Cycle eight driving cameras or paint color |
| X | Cycle player car body (coupe, sedan, hatchback, wagon, SUV, minivan, pickup, roadster) |
| Z / J | Center wheel or open the wheel section in settings |
| G | Open / close the unified settings menu |
| I | Toggle motor feedback |
| M | Travel to a real-world location |
| O | Toggle autopilot: drive the active navigation route to its destination, or keep to the lane when no route is set |
| U | Open GPS routing on a real-world map |
| R | Recover to the nearest road and repair the car |
| T | Start or restart the 12-gate time trial on Azure Pass |
| Y | Toggle NPC traffic (Azure Pass and cities) |
| W + S (or both pedals) | Burnout while slow: spin the rear tires, smoke and rubber, creep forward |
| N / K | Cycle daylight → golden hour → night, or mute engine sound |
| E | Cycle engine sounds |
| F | Toggle full screen |
| L / P | Toggle ray-traced reflections / wet pavement |
| Esc / Q | Pause or resume / quit from the driving or pause screen |

## Driving, speed and burnouts

The pause menu has five engine sounds: **Inline-4**, **Flat-6**, **V8**, **V10**, and **V12**. Choose one to hear a short rev preview. The selected sound is saved; it doesn't change the car's performance. The live sound follows RPM and load and is muffled in the cockpit.

The maximum speed is **1,000 km/h**. Open the pause menu (**Esc**) to set the **0-100 km/h** launch time anywhere from **0.1 s to 100 s**: click or drag the slider, or nudge it with **Left / Right** (the scale is logarithmic). Above 100 km/h the drive curve continues to overcome drag up to the limiter. These are deliberately game-tuned performance limits, not realistic vehicle specifications.

**Reverse:** hold **S / Down** to brake, then keep holding at a standstill for
0.35 seconds to reverse. **W / Up** brakes backward motion before returning to
forward drive. **B** still toggles direction when stopped; G29 pedals and manual
or paddle gear selection retain their existing operation.

Brakes have stronger, progressive pedal response and extra authority at high
grip settings. At 1× grip, the flat-road test stops from 28 m/s in approximately
**16.6 m wet / 13.5 m dry**, without changing the saved wheel calibration.

Hold the accelerator and brake together while the car is slow (under about 50 km/h) and it does a **burnout**: the rear tires break traction against the brakes, the engine flares in first gear, the car creeps forward and fishtails slightly, thick tire smoke pours from the rear wheels and black rubber marks stay on the road. Releasing either pedal ends it. At higher speed the same two pedals just brake normally. Handbrake slides at speed also leave rubber marks.

Pavement gives the car more cornering grip and less sideways drift. Dry roads grip better than wet roads; the handbrake can still break traction. The pause menu's **Tire grip** slider runs from **0×** (no steering, acceleration or tire braking) through **1×** (original handling) to **10,000×**. The first half is linear up to 1×; the second half is logarithmic. Choose one of eight **Body** styles with the arrows or press **X** while driving. Body style, paint and grip save separately in `~/Library/Application Support/Roadbound Ultra/garage.json`, leaving G29 settings untouched.

The bodies share the coupe's sculpted surfacing, full-width light bars, lamp housings, diffuser, exhausts, plate and mirrors, but each has its own silhouette and glazing. The sedan is a notchback, the wagon and SUV have long roofs with rails, the minivan is a one-box van, the pickup has a crew cab and open bed, and the roadster is an open speedster with headrest fairings. Steering responses differ. Impacts crumple the local structure and can break lights, produce smoke and reduce power. The damage meter is above the speedometer. Press **R** to recover and repair.

### Custom cars

To add your own exterior, create a folder such as `~/Library/Application Support/Roadbound Ultra/Cars/my-car/` with **both** `car.json` and `model.obj`:

```json
{"name":"My Car","base":"Sedan","scale":1.0,"eye_height":1.32}
```

Export `model.obj` from your 3D editor as an OBJ mesh with the wheels and body included. **Metres, Y up, -Z forward, ground at Y=0, car centered at X=0.** Set `scale` for an editor that exports in another unit. Supported OBJ records are `v`, `vn`, `f`, and `usemtl`; triangle and polygon faces are triangulated, and optional OBJ normals are used. Use material names `paint`/`body` (changeable in-game paint), `glass`, `metal`, `tire`/`rubber`/`dark`, or `light` to pick the matching game material. MTL files, textures, animations, and scripts are not imported. Keep models below **4 MB / 12,000 triangles**, inside **±3.5 m wide, ±5.5 m long, −0.5–4 m high**. The folder name is a stable ID and may contain only letters, digits, `-`, and `_`. Up to 16 cars load when the game starts; restart after adding or editing one. Select it with **X** or the pause-menu **Body** arrows. The built-in bodies are separate station-built silhouettes (sedan, hatchback, wagon, SUV, minivan, pickup truck, roadster) drawn with the coupe's design language: the same smooth spline surfacing, full-width LED front and rear signatures, lamp housings, plate, exhausts, mirrors and wheels, plus class-specific roof lines, glazing, roof rails, sill cladding, pickup bed or roadster deck. `base` may be Coupe, Sedan, Hatchback, Wagon, SUV, Minivan, Pickup truck, or Roadster; it supplies steering, approximate collision, and the shared cockpit/hood view. A custom car does **not** get its own suspension, collision hull, interior, or working wheel animation; include its wheels in the OBJ mesh. Imports stay local; the game does not download models or execute code from a car folder.

## Quest 2 VR over USB (experimental)

Quest Link's PC VR runtime is Windows-only. Roadbound instead sends a stereoscopic cockpit through a local USB tunnel to **Meta Quest Browser**. Head position and rotation control the cockpit view. Your Mac still runs the game and receives the G29 or keyboard controls; audio plays through the Mac.

1. On the Quest, enable Developer Mode, plug it into the Mac with a **USB data cable**, then accept **Allow USB debugging** in the headset. Install [Android Platform-Tools](https://developer.android.com/tools/releases/platform-tools) on the Mac (`brew install --cask android-platform-tools`).
2. In Roadbound, press **G** and click the Quest USB bridge row. It looks for the authorized USB Quest, sets up the tunnel, and tries to open Quest Browser. If the page doesn't open, navigate to `http://127.0.0.1:8765/` in **Meta Quest Browser**. From the project directory, `bash scripts/quest_usb.sh` can also set up the connection; the manual tunnel command is `adb -d reverse tcp:8765 tcp:8765`.
3. Face forward and select **Enter VR** inside the headset. Keep the Roadbound window focused on the Mac. The **A** button on the right Quest controller recenters the view. Change game menus on the Mac. Press the Meta button to leave VR.

The bridge listens only on the Mac's loopback address. Headset frames use two 768 × 768 raster views; the browser reprojects the most recent frame as you turn your head. Scene updates still depend on the Mac's rendering and USB transfer speed, especially in dense cities. This is a streamed cockpit rather than native Quest Link.

## Rendering (Ultra RT)

With ray tracing on (the default, toggle with **L**), specular rays are traced through a triangle BVH stored in a texture (`src/rays.rs`, `src/trace.glsl`): the player's car paint/glass/chrome, building glass, the wet road and the lake reflect real scene geometry (trees, buildings, traffic, the player car in wet asphalt), plus one extra bounce off glossy hits. The cars also cast a soft ray-traced sun shadow (two jittered sun-disc samples against the car BVH, multiplied over the shadow-map shadows from the world). Output is ACES-tonemapped with a slight saturation lift, vignette and film grain. macOS OpenGL 4.1 has no hardware ray-tracing API, so this is software ray tracing in the fragment shader; a per-pixel diffuse GI ray was measured and removed because miss rays against the 240k-triangle world BVH cost ~100 fps at 2560×1600.

## Traffic and world realism

- **Stable NPC models:** traffic uses all eight built-in body classes with their
  own glass, wheels, mirrors and lamps. No distance threshold swaps an NPC into
  the player coupe. City taxis add yellow paint, checker trim and a roof sign.
  Ray-traced traffic proxies retain class-specific roof and cabin proportions.
- **Traffic paths:** city cars continue onto connected roads in the permitted
  one-way direction, keep headway and brake for the player and wrecks. Lane
  changes take roughly three seconds, with indicators and clearance checks, and
  are restricted to roads wide enough for additional lanes. Lane availability is
  inferred from rendered road width, not a complete signal/lane-rule simulation.
  **Freeways and ramps are reserved for the player:** NPCs, pedestrians and
  street-furniture kits are excluded using the map's controlled-access tags.
  Local-street traffic and beach/sidewalk crowds remain enabled.
- **Road cleanup:** duplicated/reversed tile edges, tiny survey spikes and
  zero-length points are filtered. Junction cleanup removes sidewalk sheets
  and markings crossing another road's pavement without deleting asphalt.
  One-way lane dividers use white rather than opposing-traffic yellow.
- **Crowds and beach walks:** walkers maintain spacing and stay out of road
  ribbons. Azure Pass has a shoreline promenade; city beach walks are generated
  inside mapped beach polygons, outside roads, water and building collisions.
  Walkers reverse at path ends rather than teleporting.
- **Kitbashed map detail:** reusable slatted benches, bins, glazed shelters,
  street lamps, neon kiosks and beach shade canopies add streetscape detail.
  These are simulated decorations, not surveyed real-world furniture locations.
- **Paint and weather:** a metallic tinted basecoat sits below neutral
  Fresnel clearcoat with a narrow highlight. Wet asphalt has world-anchored
  puddle masks and rain ripples; traced neon and vehicle reflections appear in
  the pooled patches instead of making every road a uniform mirror.
  Enable ray tracing (**L**) for nearby scene/neon reflections.
- **Golden hour:** **N** cycles daylight, golden hour and night with gradual
  transitions. The sun descends, shadows lengthen and the sky/direct light warm.
- **Suspension and crashes:** damped visual suspension adds body roll, brake
  dive, heave and independent wheel travel. Class-sized oriented collision boxes
  transfer impulses by vehicle mass, preserve motion along glancing contacts,
  and produce spin and localized dents. Hit NPCs remain damaged wrecks rather
  than resetting on the next frame.
- **Soft-body crashes:** player cars and NPCs have a 30-node, 167-beam deformable
  structure, advanced with four substeps per 120 Hz physics tick. Actual contact
  points load nearby nodes; beams stretch/compress, dissipate energy and acquire
  permanent rest lengths beyond their yield threshold. Crumple zones are softer
  than the passenger-cell rails. Bodywork, glass, hood and cabin follow the
  structure, while wheels remain rigid assemblies attached to displaced mounts.
  Collision bounds follow the crushed nodes and player ray reflections refresh
  as the shape changes. Small elastic movement settles; plastic crushing stays.
  **R** repairs/repositions the player, resets its structure and clears wrecks.
  This is a lightweight soft-body chassis coupled to planar driving physics:
  rollover dynamics, beam fracture and detachable body panels are not simulated.
- **Particles:** impacts shed sparks and bouncing metal/glass fragments;
  off-road driving raises dust, and wet tires throw spray. The new particle
  system has a 512-particle cap and automatic expiry, alongside existing smoke.

## Travel

Driving cameras (**C**): Chase, Cockpit, Hood, Quarter, Low chase, High chase,
Front tracking and Side tracking. Built-in cockpits use a centered driver-seat
view aligned with the steering wheel, independent of exterior roof height.
The cabin includes stitched dashboard trim, individual vent louvers, physical
climate switches and rotary controls, temperature readouts, glovebox detailing
and perforated door speakers, with class-specific trim finishes.

Click **ENGAGE AUTOPILOT** in the upper-left driving HUD to start it; the same
button changes to **DISENGAGE AUTOPILOT** while active. **O** is the keyboard
shortcut. The button uses the same route-following/free-driving controller.

Press **M**, type a place such as San Francisco or Monaco (or decimal latitude, longitude), then click **Navigate** or **Drive there**. While the address field is active, printable keys—including **H**—are treated as text and do not trigger driving shortcuts. Typing never triggers the actions, so addresses beginning with digits (for example `1 Main St` or `2 World Trade Center`) or containing `N` type normally. **Return** submits the field and navigates once the destination is complete. **Drive there** loads a drivable area around the destination for free driving. **Navigate** requests a driving route from your **current position on a real-world map**; if you are on the offline Azure Pass, first select Drive there to load a starting location. The HUD shows the next turn, road name, distance along the route, approximate time remaining, and an off-route warning. The cockpit touchscreen shows a local route overlay alongside simulated camera views. Guidance updates as you move and requests a new route if you stray from it. These directions use **OSRM/OpenStreetMap**, not Google Maps; online access is required, and they are not intended for real-world driving. **O** toggles autopilot: with an active route it steers, accelerates and brakes along the route to the destination and stops there; with no route it simply drives, keeping to the right-hand lane along the road it is on and slowing for bends, junctions and dead ends. It feeds the same driver inputs as a person, so traffic, physics, damage and wheel feedback still apply. A badge appears on the HUD while it is engaged, and steering, braking or the handbrake takes over. The GPS screen has a **STOP NAVIGATION** button; **U**, then **Tab**, also clears the route.

Building footprints use mapped building-type tags where the tile provides them:
detached houses receive pitched roofs, entries, framed windows and porches,
while apartment/residential blocks receive repeated floors, balconies and flat
roofs. When the map has no building subtype, footprint size and height provide
a conservative fallback classification. The source data does not describe
every facade, so exact real-world appearance cannot be guaranteed.

City street alignments, available street names and building footprints are from **OpenStreetMap**, delivered by **OpenFreeMap**. The driving HUD shows the current map coordinates and the approximate 1.8 km loaded area; entering coordinates lets you verify an exact spot. This is a **game rendering of OSM data, not a photographic or complete 1:1 recreation**: building appearance, missing building heights, trees, pedestrians and traffic are simulated. Some streets have no name in the source data. Underground tunnels are omitted rather than incorrectly drawn on the ground; tunnel driving and accurate bridges are not yet supported. **Mapzen Terrain Tiles** (AWS-hosted Terrarium) supply the elevation; the terrain grid is benched around roads so they sit on the hillside. **ESA WorldCover 2021** supplies 10 m land-cover classes for terrain color and tree placement. OpenStreetMap land-use details are blended into the terrain grid rather than drawn as separate sheets, so grass, park and farmland tints stay off the asphalt. **Open-Meteo** supplies current weather, conditions and temperature on the HUD, cloud cover, and wet roads and visible rain when applicable. **P** overrides surface wetness for the current map.

Buildings are more than extruded boxes. Each block gets a facade class suited to its height: brick/stone **masonry** with floor-aligned sash windows, frames, sills, band courses, rain streaks and some balconies; **glazed curtain-wall** towers with mullions, interiors, blinds, curtains, warm night lighting, the odd TV flicker and real ray-traced reflections; or **concrete ribbon-window** offices with spandrel bands. Every building has a stone plinth, shopfronts or glazed lobbies at street level with painted sign bands, striped fabric awnings, a projecting cornice and roof parapet, a membrane/gravel roof and rooftop equipment (HVAC units, stair bulkheads, skylights, water tanks and masts on taller towers).

Pedestrians walk local-street sidewalks and beach paths as animated low-poly figures with varied outfits, backpacks and shadows. NPC traffic drives local OSM road lanes, keeps right and obeys one-way directions; **freeways and ramps stay clear of NPCs and pedestrians**. Azure Pass traffic loops along the pass road. Ray-traced reflections and shadows see up to 8 moving cars. Some locations still have missing features, overlapping intersections or incomplete collision boundaries. The time trial is on Azure Pass.

The cockpit (camera **C**) has a soft-touch stitched dashboard, wood trim, ambient lighting, vents and a digital driver display. The **V15-inspired** touchscreen shows simulated exterior camera views on the left when ray tracing is enabled. With ray tracing **off**, it switches to **VEHICLE DATA**: a four-digit speed readout, speed dial, RPM and power/load bars—not nonfunctional panorama camera feeds. The right-hand local map, car marker and route guidance work in both modes. These are game displays, not physical cameras or Tesla firmware. **L** switches rendering modes. VR also renders seats, floor and roof liner.

Place names are sent to [OpenStreetMap Nominatim](https://nominatim.openstreetmap.org/) when submitted. A coordinate pair skips the name lookup. The game retrieves nearby tiles from [OpenFreeMap](https://openfreemap.org/), [Mapzen/AWS Terrain Tiles](https://registry.opendata.aws/terrain-tiles/), and the [ESA WorldCover](https://esa-worldcover.org/) project (2021 v200, CC BY 4.0). Destination requests send start and end coordinates to the [FOSSGIS OSRM server](https://routing.openstreetmap.de/); weather requests send the loaded area's coordinates to [Open-Meteo](https://open-meteo.com/). Data © [OpenStreetMap contributors](https://www.openstreetmap.org/copyright) under the ODbL. Tiles © [OpenMapTiles](https://openmaptiles.org/). Azure Pass works offline. If elevation or WorldCover is unavailable, cities can still load with flat terrain or OpenStreetMap land-use data. Unavailable weather or navigation does not block travel.

The game stores map and search caches under `~/Library/Caches/Roadbound3D` and a saved wheel profile under `~/Library/Application Support/Roadbound 3D`. There is no account or game telemetry.

## Build and test

The app bundle targets this Mac’s Apple silicon and macOS 27. It includes the SDL2 compatibility and SDL3 libraries. The signature is local and ad hoc. For a source build, use an Apple silicon Mac with Rust 2024 edition support, Xcode command-line tools, and Homebrew SDL2 compatibility and SDL3 under /opt/homebrew. The renderer uses a macOS OpenGL 4.1 core context and system fonts.

```sh
cargo test --locked --release
bash scripts/package_macos.sh
open "dist/Roadbound Ultra.app"
```

To render test frames without driving, run these commands in the project directory.

```sh
mkdir -p work
"dist/Roadbound Ultra.app/Contents/MacOS/Roadbound Ultra" --smoke
"dist/Roadbound Ultra.app/Contents/MacOS/Roadbound Ultra" --smoke --place Monaco
"dist/Roadbound Ultra.app/Contents/MacOS/Roadbound Ultra" --smoke --vehicle SUV
"dist/Roadbound Ultra.app/Contents/MacOS/Roadbound Ultra" --smoke --benchmark --no-hud
```

The smoke test uses scripted vehicle inputs and logs the separate USB state. On Azure Pass it scripts a burnout between frames 50 and 88 (gas and brake together) and saves extra quarter and chase camera frames showing the tire smoke and rubber marks. The live example prints input ranges for 100 seconds using the game's wheel module. The automated lap test simulates the vehicle on the offline loop with traffic disabled.

For a repeatable physical barrier impact (no artificial dent values):
`cargo run --release -- --smoke --crash-demo --vehicle SUV --no-hud`.
This drives at approximately 97 km/h into a barrier and saves side-view captures
to `work/crash-*.png`. Add `--no-rt` for the raster-only comparison.

`--benchmark` skips screenshot capture and reports median, p95 and p99 wall-clock frame times after 20 warm-up frames. The reported render-submission time is **not** a GPU timer. The short-run baseline and limitations are in `PERFORMANCE.md`.

## Rendering and assets

Roadbound combines rasterized primary visibility with single-bounce GPU ray tracing in OpenGL shaders. The renderer traces nearby reflections against triangle hierarchies for the environment and the coupe. Traffic uses simplified intersections. The reflected player model shares the car pose with the rendered car and uses a fixed wheel pose. Distance and traversal limits, the panorama fallback and simplified geometry can cause missing details or visible transitions. The shadows use a filtered depth map. Press **L** to toggle tracing, **P** to switch between wet and dry pavement, and **H** to hide the instruments.

The panorama and road and terrain textures come from [Lago Disola](https://polyhaven.com/a/lago_disola), [Asphalt 02](https://polyhaven.com/a/asphalt_02) and [Aerial Grass Rock](https://polyhaven.com/a/aerial_grass_rock) under the [Poly Haven CC0 license](https://polyhaven.com/license). The original foliage atlas can be regenerated with `cargo run --release --example forest`. The app bundles its materials for offline driving.
