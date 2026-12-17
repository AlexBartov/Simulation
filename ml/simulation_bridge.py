"""Write a pair of height traces as an AlexBartov/Simulation scene and CSV."""
import csv
from pathlib import Path
import numpy as np


def _vector(data, name):
    v = np.asarray(data, dtype=np.float64)
    if v.ndim == 2 and v.shape[1] == 1:
        v = v[:, 0]
    if v.ndim != 1 or len(v) < 2:
        raise ValueError(f"{name} must be [T] or [T, 1] with T >= 2")
    if not np.isfinite(v).all() or np.max(np.abs(v)) > np.finfo(np.float32).max:
        raise ValueError(f"{name} contains a nonfinite or out-of-range value")
    return v


def export_comparison(time, reference, prediction, folder="output"):
    """Export paired trajectories sampled at the same times. X and Z stay fixed.

    Both files in the chosen folder are replaced on each run. The old player
    requires a separate binding action for TIME and each object's Y column.
    """
    t = _vector(time, "time")
    y = _vector(reference, "reference")
    p = _vector(prediction, "prediction")
    if len(t) != len(y) or len(t) != len(p):
        raise ValueError("time, reference and prediction must have the same T")
    qt_time = t.astype(np.float32)
    if t[0] < 0 or np.any(qt_time[1:] <= qt_time[:-1]):
        raise ValueError("time must increase strictly in float32 and start at or after 0")
    dst = Path(folder)
    dst.mkdir(parents=True, exist_ok=True)
    with (dst / "motion.csv").open("w", newline="", encoding="utf-8") as file:
        writer = csv.writer(file, lineterminator="\n")
        writer.writerow(["TIME", "y_true", "y_pred", "abs_error"])
        for ti, yi, pi in zip(t, y, p):
            writer.writerow([format(value, ".17g") for value in (ti, yi, pi, abs(yi-pi))])
    scene = [
        "Axes|AXES|0|0.28|0.36|0.44|-6|6|-1|11|-4|4",
        f"Reference|SPHERE|1|0.12|0.78|1|-1.6|{y[0]:.9g}|0|0.45",
        f"Prediction|SPHERE|2|1|0.48|0.11|1.6|{p[0]:.9g}|0|0.45",
        "Ground|PLANE|3|0.43|0.48|0.53|0|-0.45|0|13|7|0|0|0",
    ]
    (dst / "comparison.model").write_text("\n".join(scene) + "\n", encoding="utf-8")
