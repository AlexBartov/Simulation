"""Run stored weights with NumPy. The optional CSV supplies evaluation targets only."""
from argparse import ArgumentParser
from pathlib import Path
import numpy as np

from demo import simulate, features
from simulation_bridge import export_comparison


HERE = Path(__file__).resolve().parent


def predict(x, weights=HERE / "output" / "weights.npz"):
    """x has shape [T, 2] with time in seconds and restitution coefficient k."""
    x = np.asarray(x, dtype=np.float64)
    if x.ndim != 2 or x.shape[1] != 2 or not np.isfinite(x).all():
        raise ValueError("expected finite input with shape [T, 2]")
    with np.load(weights, allow_pickle=False) as p:
        a = (x - p["mean"]) / p["std"]
        for i in range(3):
            a = np.maximum(0, a @ p[f"w{i}"] + p[f"b{i}"])
        return (a @ p["w3"] + p["b3"])[:, 0]


def reference_csv(path):
    data = np.genfromtxt(path, delimiter=",", names=True, autostrip=True, ndmin=1,
                         encoding="utf-8-sig")
    t, y = data["TIME"], data["y"]
    if len(t) >= 2 and np.float32(t[-1]) == np.float32(t[-2]) and np.isclose(y[-1], y[-2]):
        t, y = t[:-1], y[:-1]
    return t, y


def main():
    parser = ArgumentParser(description=__doc__)
    parser.add_argument("--k", type=float, default=0.70)
    parser.add_argument("--reference", type=Path, help="numeric CSV with TIME and y")
    parser.add_argument("--out", type=Path, default=HERE / "prediction")
    args = parser.parse_args()
    if not 0.3 <= args.k <= 1:
        parser.error("k must be in [0.3, 1.0]")
    if args.reference:
        t, y = reference_csv(args.reference)
        if np.any(t < 0) or np.any(t > 8.5):
            parser.error("The example network covers 0 to 8.5 s.")
    else:
        t, y, _ = simulate(args.k)[:-1].T
    predicted = predict(features(t, args.k))
    export_comparison(t, y, predicted, args.out)
    print(f"MAE = {np.abs(y - predicted).mean():.4f} m over {len(t)} samples")
    print(args.out)


if __name__ == "__main__":
    main()
