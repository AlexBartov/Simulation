# Simulation

Sample a trajectory at any timestamp with Rust and compare it with a neural network's prediction. The Rust library and CLI use only the standard library. The [original Qt/OpenGL editor](legacy/) is available for 3D playback.

![Reference and predicted heights for a bouncing ball. The largest error occurs at the second bounce, 3.46 seconds after release.](demo/trajectory.svg)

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

## View both trajectories in 3D

1. Open [comparison.model](ml/output/comparison.model) in the [Qt editor](legacy/src/Thesis.pro).
2. In **Preferences → Scene Settings → Objects Settings**, load [motion.csv](ml/output/motion.csv) and set **Time Values** to `TIME`.
3. Set **Y values** to `y_true` for **Reference** and `y_pred` for **Prediction**. Leave X and Z unbound. Click **Start Scene**.

[ML guide and PyTorch example (Русский)](ml/README.md) · [Original 2016 project](legacy/) · [Original animation](demo/Animation_bouncing_ball.gif)
