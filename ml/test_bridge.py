import tempfile
import unittest
from pathlib import Path
import numpy as np

from demo import simulate, features
from simulation_bridge import export_comparison
from predict import HERE, predict, reference_csv


class BridgeTests(unittest.TestCase):
    def test_reference(self):
        rows = simulate(.7)
        self.assertEqual(len(rows), 852)
        np.testing.assert_allclose(rows[[0, 144, 346, -1], 1],
                                   [10, -.100376, -.0409274, .005366031115041019], atol=1e-10)

    def test_original_csv(self):
        csv_path = HERE.parent / "legacy" / "examples" / "CSVs" / "result_ball_k=0.7.csv"
        t, y = reference_csv(csv_path)
        rows = simulate(0.7)[:-1]
        np.testing.assert_allclose(t, rows[:, 0], rtol=0, atol=1e-12)
        np.testing.assert_allclose(y, rows[:, 1], rtol=0, atol=1e-12)

    def test_saved_weights(self):
        a = np.loadtxt(HERE / "output" / "motion.csv", delimiter=",", skiprows=1)
        self.assertEqual(a.shape, (851, 4))
        np.testing.assert_allclose(a[:, :2], simulate(.70)[:-1, :2], atol=1e-12)
        np.testing.assert_allclose(a[:, 2], predict(features(a[:, 0], .7)), atol=1e-12)
        np.testing.assert_allclose(a[:, 3], np.abs(a[:, 1] - a[:, 2]), atol=1e-12)
        self.assertTrue(np.all(np.diff(a[:, 0].astype(np.float32)) > 0))

    def test_legacy_scene(self):
        with tempfile.TemporaryDirectory() as d:
            export_comparison([0, 1], [1, 0], [[.9], [.1]], d)
            path = Path(d)
            lines = (path / "comparison.model").read_text().splitlines()
            fields = [line.split("|") for line in lines]
            self.assertEqual([len(x) for x in fields], [12, 10, 10, 14])
            self.assertEqual([x[1] for x in fields], ["AXES", "SPHERE", "SPHERE", "PLANE"])
            self.assertEqual(len(set(x[2] for x in fields)), 4)
            self.assertEqual([x[0] for x in fields[1:3]], ["Reference", "Prediction"])
            self.assertEqual((path / "motion.csv").read_text().splitlines()[0],
                             "TIME,y_true,y_pred,abs_error")

    def test_reference_csv(self):
        with tempfile.TemporaryDirectory() as d:
            p = Path(d) / "sample.csv"
            p.write_text("x, v, y, TIME, f0, f1, f2\n0,0,10,0,0,0,1\n1,0,4,0.999999999999,0,0,1\n1,0,4,1,0,0,1\n")
            t, y = reference_csv(p)
            np.testing.assert_array_equal(y, [10, 4])
            self.assertEqual(len(t), 2)

    def test_reject_bad_inputs(self):
        with tempfile.TemporaryDirectory() as d:
            for t, y, p in [([1,0],[1,1],[1,1]), ([0,1],[1,1],[1,np.nan]),
                            ([0,1],[0,1],[0,1,2]), ([.9999999999,1],[1,1],[1,1]),
                            ([0,1],[0,1],[[1,2],[3,4]])]:
                with self.assertRaises(ValueError):
                    export_comparison(t, y, p, d)


if __name__ == "__main__":
    unittest.main()
