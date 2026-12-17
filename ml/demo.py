"""Generate a comparison for the legacy desktop Simulation player.

Fit on simulated trajectories from other restitution coefficients. The neural net
only sees time and the coefficient at inference. The test trajectory is never
supplied to the model. All SI units, fixed initial height 10 m, released at rest.
"""
from pathlib import Path
import numpy as np

from simulation_bridge import export_comparison


def simulate(k):
    """Match the discrete reference data, including its little step past contact."""
    t, y, v = 0.0, 10.0, 0.0
    samples = [(t, y, v)]
    while t < 8.5:
        dt = min(0.01, 8.5 - t)
        previous = y
        y += dt * v
        v -= dt * 9.81
        if previous >= 0.0 and y < 0.0:
            v *= -k
        t += dt
        samples.append((t, y, v))
    return np.array(samples)


def features(t, k):
    return np.column_stack((t, np.full_like(t, k)))


def train():
    from sklearn.neural_network import MLPRegressor
    from sklearn.pipeline import make_pipeline
    from sklearn.preprocessing import StandardScaler

    xs, ys = [], []
    for integer_k in range(30, 101, 2):
        if integer_k == 70:
            continue
        k = integer_k / 100
        t, y, _ = simulate(k)[:-1].T
        xs.append(features(t, k))
        ys.append(y)

    model = make_pipeline(
        StandardScaler(),
        MLPRegressor(
            hidden_layer_sizes=(48, 48, 32),
            activation="relu",
            batch_size=256,
            learning_rate_init=0.0015,
            max_iter=450,
            early_stopping=True,
            n_iter_no_change=26,
            tol=1e-4,
            random_state=17,
        ),
    )
    return model.fit(np.vstack(xs), np.concatenate(ys))


def main():
    from threadpoolctl import threadpool_limits

    with threadpool_limits(limits=1):
        model = train()
        # The last two timestamps round to the same float32 in the Qt viewer.
        test = simulate(0.70)[:-1]
        t, reference = test[:, 0], test[:, 1]
        predicted = model.predict(features(t, 0.70))
    output = Path(__file__).resolve().parent / "output"
    export_comparison(t, reference, predicted, output)
    scale, net = model.steps[0][1], model.steps[1][1]
    params = {"mean": scale.mean_, "std": scale.scale_}
    for i, (w, b) in enumerate(zip(net.coefs_, net.intercepts_)):
        params[f"w{i}"], params[f"b{i}"] = w, b
    np.savez_compressed(output / "weights.npz", **params)
    print(f"Epochs: {net.n_iter_}")
    print(f"MAE = {np.abs(reference - predicted).mean():.4f} m over {len(t)} samples")
    print(output)


if __name__ == "__main__":
    main()
