# Simulation

**[Open the 3D editor in your browser](https://alexbartov.github.io/Simulation/)** · Press **Play** to drop two balls from 10 m. For the neural network, choose **Examples → ML comparison**.

[![Build and test](https://github.com/AlexBartov/Simulation/actions/workflows/editor.yml/badge.svg?branch=master)](https://github.com/AlexBartov/Simulation/actions/workflows/editor.yml)

Build a 3D scene, bind its objects to columns of a CSV recording and play it back. The desktop and WebAssembly versions share a [Rust editor](editor/src/), an egui interface and a wgpu renderer. The original [Qt and OpenGL project](legacy/) is preserved in full.

![Simulation showing the reference and predicted heights at 2.5 seconds, a 3D scene, object inspector and timeline](demo/editor.png)

[Watch the editor in motion](#editor-in-motion) · [Shaders](#rendering-and-shaders) · [ML guide in Russian](ml/README.md)

## Run the editor

Run this from the repository root with a current stable Rust toolchain.

```sh
cargo run --locked --manifest-path editor/Cargo.toml
```

Press **Play** or **Space**. Both balls fall under gravity (9.81 m/s²) and hit the floor together. The blue ball retains 60% of its vertical speed after impact, the orange one 75%. Their first rebounds reach 3.60 m and 5.625 m. The recording includes exact contact times. Bounces smaller than 1 cm settle at the floor. **Trails** shows the last 0.16 s of motion, and **Replay** starts a finished run again.

**Examples → ML comparison** plays the original reference in blue and the network prediction in orange. At **3.46 s** the prediction turns around above the floor, near the largest error in this recording. The editor displays both columns as recorded. **Examples** also contains the original bouncing ball and two spring-linked spheres with a generated oscillation.

```sh
cargo run --locked --manifest-path editor/Cargo.toml -- --springs
cargo run --locked --manifest-path editor/Cargo.toml -- --ball
cargo run --locked --manifest-path editor/Cargo.toml -- --ml
cargo run --locked --manifest-path editor/Cargo.toml -- legacy/examples/models/BouncingBall.model
```

For prebuilt macOS ARM64, Linux x86-64 and static web builds, open a successful [Editor workflow run](https://github.com/AlexBartov/Simulation/actions/workflows/editor.yml) and look under **Artifacts**. Extract the desktop archive and run `chmod +x simulation-editor` before launching it. The macOS executable is a development build without Apple notarization. On Ubuntu with X11, install `libxkbcommon-x11-0` and a Vulkan driver.

## Edit a recording

1. Open a `.model` or `.sim` file, or start with **File → New scene**. Use **+ Add** to create a sphere, cube, plane, bracket, line or spring. Choose a sphere as a line or spring endpoint to follow it during playback.
2. Click **Import CSV** and choose a file with unique column names and numeric rows. The editor prefers `TIME` or `t` as the clock. Select another nondecreasing column in **Recording** if needed.
3. Pick an object and bind any of X, Y and Z in **Inspector**. Manual coordinates stay editable. To animate the [original ball](legacy/examples/models/BouncingBall.model), import [this recording](legacy/examples/CSVs/result_ball_k=0.7.csv) and set the sphere's Y channel to `y`.
4. Save a portable **.sim** project to keep geometry, visibility, camera, playback settings, CSV data and bindings together. **Export geometry** writes a legacy **.model** with the base coordinates. Keep the .sim file for animated scenes.

| Control | Action |
| --- | --- |
| Click a mesh or scene row | Select an object |
| Drag / right drag / scroll | Orbit / pan / zoom |
| Shift + drag or Move | Translate an object along its unbound coordinates |
| F | Fit the scene |
| Space / Left / Right | Play or pause / previous sample / next sample |
| Home / End | Jump to the start or end |
| Cmd or Ctrl + Z / Shift + Z | Undo / redo |
| Cmd or Ctrl + D / Delete | Duplicate / delete |
| F1 / F2 / F3 / F4 on desktop | ML comparison / original ball / springs / two bouncing balls |

Turn on **Hold** to keep a sample until the next timestamp. With Hold off, motion is linearly interpolated. **Reverse**, **Loop** and the speed multiplier work in both directions. The graph shows up to three bound channels, prioritizing the selection.

## WebAssembly

The browser opens local files and saves downloads. Imported data stays in the tab. Download a .sim before closing it. The browser uses the WebGL 2 backend of wgpu with the same meshes and WGSL sources as the desktop app. Drag to orbit and pinch to zoom on touchscreens. If WebGL 2 is unavailable, the page offers a recorded demo and a link to the desktop editor.

```sh
rustup target add wasm32-unknown-unknown
version=$(awk '/^name = "wasm-bindgen"$/{getline; print $3}' editor/Cargo.lock | tr -d '"')
cargo install --locked wasm-bindgen-cli --version "=$version" --bin wasm-bindgen
bash editor/build-web.sh
python3 -m http.server 8000 --bind 127.0.0.1 --directory editor/dist
```

Open [localhost:8000](http://localhost:8000/). The `Simulation-web` artifact contains the same static files. Serve its extracted directory over HTTP or HTTPS. All asset paths are relative, including when hosted below `/Simulation/`.

### GitHub Pages

After the desktop and browser checks pass on `master`, the [Editor workflow](https://github.com/AlexBartov/Simulation/actions/workflows/editor.yml) publishes the tested static files to the root of `gh-pages`. The [live revision](https://alexbartov.github.io/Simulation/revision.txt) identifies the source commit. Pull requests only build and test.

For a fork, you can also select **Settings → Pages → GitHub Actions** and run the workflow on `master` to deploy directly from the build artifact.

## Rendering and shaders

The renderer draws instanced meshes with depth testing and 4× MSAA. The first 16 visible spheres cast soft shadows that sharpen as each sphere approaches the floor. In the browser the 3D target uses up to 1.5 pixels per UI point to limit GPU load on high-density screens. Text and controls stay at native resolution. Toggle **Classic Phong** in the Inspector to use camera lighting and the original Phong coefficients on solid objects.

| Stage | Rust editor | Original OpenGL |
| --- | --- | --- |
| Vertex transformation and normals | [vertex.wgsl](editor/shaders/vertex.wgsl) | [cubeVertex.glsl](legacy/src/shaders/cubeVertex.glsl) |
| Surface color and lighting | [fragment.wgsl](editor/shaders/fragment.wgsl) | [cubeFragment.glsl](legacy/src/shaders/cubeFragment.glsl) |

[scene.wgsl](editor/shaders/scene.wgsl) defines the shared GPU data layout. [render.rs](editor/src/render.rs) embeds all three WGSL files at compile time. Rebuild after editing them.

## Test

```sh
cargo test --locked
cargo test --locked --manifest-path editor/Cargo.toml
```

Tests cover sampling, scene round trips, CSV replacement, linked objects, drag behavior, undo, picking, mesh generation and WGSL validation. CI launches the desktop application on Linux and exercises the browser build under the same URL prefix as the GitHub project site.

## Try the Rust CLI

With Rust and Cargo installed, run these commands from the repository root. The [sample data](ml/output/motion.csv) is included.

```sh
cargo run --quiet -- ml/output/motion.csv 3.46 y_true y_pred abs_error
```

```text
y_true = -0.040927400
y_pred = 0.953431455
abs_error = 0.994358855
```

![Reference and predicted height over time](demo/trajectory.svg)

At the second bounce the model puts the ball almost a metre above the reference. The reference briefly dips below zero because the original solver advances in 10 ms steps and reverses the velocity after crossing the ground.

To inspect the original recording directly, pass its filename, a time in seconds and one or more column names.

```sh
cargo run --quiet -- 'legacy/examples/CSVs/result_ball_k=0.7.csv' 1.4 y v
cargo test
```

The CLI reads a plain CSV header, a `TIME` column and unquoted numeric values. It samples each requested column independently with linear interpolation. At times between recorded rows, compute the absolute difference from the two sampled heights if you need their pointwise error.

## Use the library

```rust
use simulation::{Mode, Track};

let csv = "TIME,y\n0,10\n1,6\n3,2";
let height = Track::from_csv(csv, "TIME", "y").unwrap();
assert_eq!(height.sample(2.0, Mode::Linear), Some(4.0));
assert_eq!(height.sample(2.0, Mode::Hold), Some(6.0));
```

[`Track`](src/lib.rs) finds the surrounding samples by binary search. Seeking backwards and replaying at different frame rates give the same result at a given timestamp. Times must be nondecreasing. At repeated timestamps the last value wins. Outside the recording, the nearest endpoint is held.

## Reproduce the ML comparison

The example uses a multilayer perceptron to predict height from elapsed time and the coefficient of restitution. It trains on 35 simulated trajectories and holds out the entire run at **k = 0.70**. The included weights give a mean absolute error of **0.1864 m** over 851 samples from that run.

Inference and tests require Python and NumPy. Training also requires scikit-learn.

```sh
python3 -m venv .venv
. .venv/bin/activate
python3 -m pip install numpy
python3 ml/predict.py --k 0.70 --reference 'legacy/examples/CSVs/result_ball_k=0.7.csv'
python3 -m unittest discover -s ml -v
```

This writes a scene and a CSV to `ml/prediction/`. To retrain and replace the bundled example in `ml/output/`, install `ml/requirements.txt` and run `python3 ml/demo.py`.

Open **Examples → ML comparison** and import the generated motion.csv to replace the bundled data. Matching bindings are retained. The network runs in Python before playback. The Rust editor and browser both read the predicted values directly from the recording.

[PyTorch example and training details (Русский)](ml/README.md) · [Original 2016 project](legacy/) · [Original animation](demo/Animation_bouncing_ball.gif)

## Editor in motion

Recorded from the running Rust editor on Linux. First the two trajectories play side by side, then the scene switches to linked springs.

![Reference and prediction bouncing, then two spheres moving with their springs as the playhead advances](demo/editor.gif)
