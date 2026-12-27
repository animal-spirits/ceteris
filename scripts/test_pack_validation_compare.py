"""Tests of pack_validation_compare.py on the flagship fixture logs (#1456).

    python3 -m unittest scripts/test_pack_validation_compare.py
"""

import importlib.util
import os
import shutil
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
SCRIPT = ROOT / "scripts/pack_validation_compare.py"
FIXTURE = ROOT / "crates/ceteris-calibrate/tests/data/flagship-pass"
BANDS = ROOT / "crates/ceteris-calibrate/bands.toml"


def load():
    spec = importlib.util.spec_from_file_location("pack_validation_compare", SCRIPT)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


class Compare(unittest.TestCase):
    def setUp(self):
        self.tmp = Path(tempfile.mkdtemp())
        self.out = self.tmp / "out"
        module = load()
        # small runs read GBR hard Brexit 1 point lower than full ones, in every setting
        for kind in ("full", "small"):
            for s in module.SETTINGS:
                d = self.out / f"{kind}-{s}"
                shutil.copytree(FIXTURE, d)
                if kind == "small":
                    log = d / "benchmark.log"
                    log.write_text(log.read_text().replace("hard Brexit: GBR -2.5e-2", "hard Brexit: GBR -3.5e-2"))

    def tearDown(self):
        shutil.rmtree(self.tmp)

    def run_script(self, bands: Path | None = None) -> str:
        env = dict(os.environ)
        env.pop("CETERIS_BANDS", None)
        if bands:
            env["CETERIS_BANDS"] = str(bands)
        return subprocess.run(
            [sys.executable, str(SCRIPT), str(self.out)], env=env, capture_output=True, text=True, check=True
        ).stdout

    def test_reads_every_moment_of_the_fixture(self):
        moments, void = load().read(FIXTURE)
        self.assertEqual(void, set())
        self.assertEqual(moments["F1 hard Brexit, GBR"], -0.025)
        self.assertEqual(moments["G1 H2 distance"], -0.85)
        self.assertEqual(moments["G3 ACR median"], 1.02)
        self.assertEqual(moments["G2 openness class group 2"], 0.9)
        self.assertEqual(moments["x10 ticks"], 1500)
        self.assertEqual(moments["x10 index"], 1.03)
        self.assertEqual(moments["x10 welfare / ACR"], 0.95)

    def test_bands_come_from_the_bands_file(self):
        module = load()
        self.assertEqual(module.X10_HORIZON, 1500)
        self.assertTrue(module.BANDS["F1 hard Brexit, GBR"](-0.04))
        self.assertFalse(module.BANDS["F1 hard Brexit, GBR"](-0.041))
        self.assertFalse(module.BANDS["F3 JPN"](0.0))
        self.assertTrue(module.openness_band(1 / 1.5))
        self.assertFalse(module.BANDS["x10 index"](float("nan")))

    def test_every_moment_validates_on_agreeing_runs(self):
        out = self.run_script()
        self.assertIn("| F1 hard Brexit, GBR | yes |", out)
        self.assertIn("Validated: 13 of 13 moments.", out)

    def test_a_band_change_reaches_the_verdicts(self):
        # F1 from -3%: the full runs pass, the small runs miss
        bands = self.tmp / "bands.toml"
        bands.write_text(BANDS.read_text().replace("max = -0.0133", "max = -0.0133\nmin = -0.03", 1).replace("min = -0.04\n", "", 1))
        out = self.run_script(bands)
        self.assertIn("| F1 hard Brexit, GBR | no: off, e1, e3, nu, st, eps0 |", out)
        self.assertIn("Validated: 12 of 13 moments.", out)

    def set_g1(self, kind: str, setting: str, value: str):
        log = self.out / f"{kind}-{setting}" / "h2.log"
        log.write_text(log.read_text().replace("H2 distance (diagnostic, ADR 0264): -0.8500", f"H2 distance (diagnostic, ADR 0264): {value}"))

    def test_settings_within_the_tolerance_rank_as_tied(self):
        # ADR 0837: the small pack's st 1.2e-4 below the others ranks with them
        self.set_g1("small", "st", "-0.8501")
        out = self.run_script()
        self.assertIn("| G1 H2 distance | yes | equal (1.000) |", out)
        self.assertIn("Validated: 13 of 13 moments.", out)

    def test_a_setting_beyond_the_tolerance_is_ranked(self):
        self.set_g1("small", "st", "-0.8600")
        out = self.run_script()
        self.assertIn("| G1 H2 distance | yes | differs (nan) |", out)
        self.assertIn("Validated: 12 of 13 moments.", out)

    def test_a_tie_group_starts_at_its_smallest_value(self):
        ranks = load().ranks
        # 1.0016 is within 1e-3 of 1.0008 but not of 1.0, so the chain does not merge
        self.assertEqual(ranks([1.0016, 1.0, 1.0008]), [2.0, 0.5, 0.5])
        self.assertEqual(ranks([-0.7274, -0.7274, -0.7274, -0.4425, -0.7273, -0.4704]), [1.5, 1.5, 1.5, 5.0, 1.5, 4.0])
        self.assertEqual(ranks([1.0, 1.0008], rtol=0.0), [0.0, 1.0])

    def test_a_malformed_band_is_refused(self):
        load_bands = load().load_bands
        bands = self.tmp / "bands.toml"
        for text in ('[a]\nname = "a"\n', "[a]\nmin = 1\n", "[a]\nmin = inf\n", "[a]\nmin = 1.0\nmax_ = 2.0\n"):
            bands.write_text(text)
            with self.assertRaises(ValueError, msg=text):
                load_bands(bands)
        bands.write_text("[a]\nmin=2_000.0\n")
        self.assertEqual(load_bands(bands)["a"]["min"], 2000.0)


if __name__ == "__main__":
    unittest.main()
