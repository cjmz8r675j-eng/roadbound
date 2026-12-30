# Roadbound Ultra for Mac

Open **Roadbound Ultra.app**. Your first drive starts by the lake on Azure Pass, a 5.23 km loop with side roads. This is an original Rust driving game for Apple silicon. The older Roadbound.app is a separate 2D prototype.

## Drive with the G29

1. Connect the wheel and its pedals. Wait for the wheel to finish its own startup, then release the pedals. Look for **G29 / USB** in the upper left.
2. Hold the wheel straight and press **Z** to center it for this drive. When the reported steering angle starts far from the default midpoint, the game takes an initial center reading on connection.
3. Try the accelerator and brake separately. The lower-right bars show what the car receives. **C** switches between chase, cockpit, hood, and rear-quarter cameras.
4. For custom calibration, press **G** then **C**. Press **Return** once in each position requested on screen. Center the wheel and release every pedal, then hold a right turn, gas only, brake only, and finally clutch only. Release each control before the next. Press **S** at the clutch step to keep the default clutch range. Backspace on this screen restores defaults.
5. **Esc** pauses or resumes. Release the gas when resuming. If you leave the road, **R** resets to the nearest street.

The game reads the native Logitech G29 USB joystick interface (046d:c24f) in shared mode. The screen shows KEYBOARD while waiting for it. Wheel input reconnects automatically.

### Manual shifting

Open **G → Shifter**, choose a transmission and select **Save & drive**.

- **Paddles:** Right paddle shifts up; left paddle shifts down. At a stop, tap the left paddle to step from **1 → N → R**. Tap the right paddle to go back **R → N → 1**. Pull both for neutral. **B** (or the configured Drive / reverse wheel button) still switches between reverse and first at a stop.
- **H-pattern:** Plug the lever into the G29 wheel base and move it through its gates to check the live readout. The HUD shows the engaged gear. With **5-speed** selected, the sixth lever position is **reverse**. A dedicated reverse position also works. In **6-speed**, the lever's sixth position remains a forward gear.
- **5-speed / 6-speed:** Sets the number of forward gears in either manual mode.

Press the clutch to disengage drive, then ease off through the bite point as you add throttle. In manual mode, select a gear with the lever or paddles while the clutch is down. The pedal also disconnects drive in **Automatic**, which handles gear selection for you. The driving HUD shows clutch travel alongside gas and brake. If the meter doesn't reach 100% or reacts at the wrong point, open **G → Clutch setup** to recalibrate just that pedal. Neutral lets the car coast. Stop before changing direction.

## Wheel settings

Press **G** or **F2** to pause and open the wheel panel. Click the tabs, drag the sliders or use Tab and the arrow keys. **Save & drive** and **Esc** save tuning, button assignments and transmission mode to `~/Library/Application Support/Roadbound Ultra/controls.json`. To open this panel from Terminal, run `open "dist/Roadbound Ultra.app" --args --wheel`.

- **Steering & pedals** adjusts the input range from 180 to 900 degrees, steering curve, center and pedal dead zones, brake sensitivity and steering inversion. The range is a software mapping. It does not move the physical stops. The animated wheel shows calibrated travel assuming 900 degrees. The percentage shows the resulting steering command.
- **Force feedback** offers a speed-sensitive centering spring using SDL's Logitech driver. Center the G29, release the accelerator, select **Steering spring**, then **Save & drive**. The switch and strength are saved across launches. **FFB ACTIVE** on the HUD means the driver accepted the effect. The spring starts at about 3 km/h, eases when the car slides, and stops when you pause or switch apps. Press **I** to switch it off and save that choice. If the connection drops, center the wheel and lift off the accelerator to reconnect. If another app has the motor, close it so Roadbound can retry.
- **Buttons** lets you click an action and press the desired button on the G29. Reusing an assigned button swaps the two assignments. Esc cancels a pending assignment.
- **Calibrate** guides you through steering and all three pedals. **Set center** stores the current position as straight ahead. **Reset tuning** restores the sliders and button assignments while preserving calibration. Backspace during calibration restores the original USB mapping.

## Controls

| Key | Action |
| --- | --- |
| W / S / A / D or arrows | Accelerate, brake, steer left and right |
| Space | Handbrake |
| B | Toggle drive and reverse when stopped in Automatic or Paddles mode |
| C / V | Cycle cameras or paint color |
| Z / G | Center wheel or open wheel settings |
| I | Switch off motor feedback |
| M | Travel to a real-world location |
| T | Start or restart the 12-gate time trial on Azure Pass |
| Y | Toggle NPC traffic (Azure Pass and cities) |
| W + S (or both pedals) | Burnout while slow: spin the rear tires, smoke and rubber, creep forward |
| N / K | Switch day and night or mute engine sound |
| E | Cycle engine sounds |
| F | Toggle full screen |
| L / P | Toggle ray-traced reflections / wet pavement |
| Esc / Q | Pause or resume / quit from the driving or pause screen |

## Driving, speed and burnouts

The pause menu has five engine sounds: **Inline-4**, **Flat-6**, **V8**, **V10**, and **V12**. Choose one to hear a short rev preview. The selected sound is saved; it doesn't change the car's performance. The live sound follows RPM and load and is muffled in the cockpit.

The coupe tops out at **400 km/h**. Open the pause menu (**Esc**) to set the **0-100 km/h** launch time anywhere from **0.1 s to 100 s**: click or drag the slider, or nudge it with **Left / Right** (the scale is logarithmic, so quick launches and slow ones are both easy to reach). Above 100 km/h the car blends onto a fixed drive curve that still overcomes drag at the 400 km/h limiter.

Hold the accelerator and brake together while the car is slow (under about 50 km/h) and it does a **burnout**: the rear tires break traction against the brakes, the engine flares in first gear, the car creeps forward and fishtails slightly, thick tire smoke pours from the rear wheels and black rubber marks stay on the road. Releasing either pedal ends it. At higher speed the same two pedals just brake normally. Handbrake slides at speed also leave rubber marks.

## Rendering (Ultra RT)

With ray tracing on (the default, toggle with **L**), specular rays are traced through a triangle BVH stored in a texture (`src/rays.rs`, `src/trace.glsl`): the player's car paint/glass/chrome, building glass, the wet road and the lake reflect real scene geometry (trees, buildings, traffic, the player car in wet asphalt), plus one extra bounce off glossy hits. The cars also cast a soft ray-traced sun shadow (two jittered sun-disc samples against the car BVH, multiplied over the shadow-map shadows from the world). Output is ACES-tonemapped with a slight saturation lift, vignette and film grain. macOS OpenGL 4.1 has no hardware ray-tracing API, so this is software ray tracing in the fragment shader; a per-pixel diffuse GI ray was measured and removed because miss rays against the 240k-triangle world BVH cost ~100 fps at 2560×1600.

## Travel

Press **M**, type a place such as San Francisco or Monaco, and hit **Return**. You can also enter decimal coordinates as latitude, longitude. **M** then **Tab** returns to the offline route. New areas load on a worker thread. City mode builds the real street layout from OpenStreetMap vector tiles: building footprints with their mapped heights and facade colours, land-use polygons (residential, parks, forest, beaches and so on), water at sea/lake level, and real terrain elevation from AWS terrarium tiles — roads, buildings and trees are draped over the hills and the elevation grid near roads is benched to the road surface, so Nob Hill and Monaco's hillside streets actually climb.

Buildings are more than extruded boxes. Each block gets a facade class suited to its height: brick/stone **masonry** with floor-aligned sash windows, frames, sills, band courses, rain streaks and some balconies; **glazed curtain-wall** towers with mullions, interiors, blinds, curtains, warm night lighting, the odd TV flicker and real ray-traced reflections; or **concrete ribbon-window** offices with spandrel bands. Every building has a stone plinth, shopfronts or glazed lobbies at street level with painted sign bands, striped fabric awnings, a projecting cornice and roof parapet, a membrane/gravel roof and rooftop equipment (HVAC units, stair bulkheads, skylights, water tanks and masts on taller towers).

Pedestrians walk the sidewalks — a crowd near where you start plus people spread across the city streets, and villagers in Azure Pass — as animated low-poly figures with swinging arms and legs, varied outfits, backpacks, long hair and shadows. NPC traffic drives real OSM road lanes in cities (several cars on your starting street plus cars across nearby and outlying roads) and loops along Azure Pass; the ray-traced reflections and shadows see up to 8 moving cars. Some locations still have missing features, overlapping intersections or incomplete collision boundaries. The time trial is on Azure Pass.

The cockpit (camera **C**) has a textured leather dashboard with stitching, a centre touchscreen with a live speed-bar readout, a rear-view mirror that ray-traces the scene behind you, climate controls, gear lever, pedals and door cards.

Place names are sent to [OpenStreetMap Nominatim](https://nominatim.openstreetmap.org/) when submitted. A coordinate pair skips the name lookup. The game retrieves surrounding tiles from [OpenFreeMap](https://openfreemap.org/) and elevation tiles from [AWS Terrain Tiles](https://registry.opendata.aws/terrain-tiles/) as you drive. Data © [OpenStreetMap contributors](https://www.openstreetmap.org/copyright) under the ODbL. Tiles © [OpenMapTiles](https://openmaptiles.org/). Azure Pass works without a connection. Online mode needs internet for new areas and relies on service availability; without elevation data a city loads flat instead.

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
```

The smoke test uses scripted vehicle inputs and logs the separate USB state. On Azure Pass it scripts a burnout between frames 50 and 88 (gas and brake together) and saves extra quarter and chase camera frames showing the tire smoke and rubber marks. The live example prints input ranges for 100 seconds using the game's wheel module. The automated lap test simulates the vehicle on the offline loop with traffic disabled.

## Rendering and assets

Roadbound combines rasterized primary visibility with single-bounce GPU ray tracing in OpenGL shaders. The renderer traces nearby reflections against triangle hierarchies for the environment and the coupe. Traffic uses simplified intersections. The reflected player model shares the car pose with the rendered car and uses a fixed wheel pose. Distance and traversal limits, the panorama fallback and simplified geometry can cause missing details or visible transitions. The shadows use a filtered depth map. Press **L** to toggle tracing, **P** to switch between wet and dry pavement, and **H** to hide the instruments.

The panorama and road and terrain textures come from [Lago Disola](https://polyhaven.com/a/lago_disola), [Asphalt 02](https://polyhaven.com/a/asphalt_02) and [Aerial Grass Rock](https://polyhaven.com/a/aerial_grass_rock) under the [Poly Haven CC0 license](https://polyhaven.com/license). The original foliage atlas can be regenerated with `cargo run --release --example forest`. The app bundles its materials for offline driving.
