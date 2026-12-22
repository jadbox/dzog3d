#!/usr/bin/env python3
"""Fast unit test for observed-pose pair binding in the coherence gate."""
import sys
import tempfile
import unittest
from pathlib import Path

import numpy as np
from PIL import Image

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT / "scripts"))
import coherence_gate as cg


class CoherencePairsTest(unittest.TestCase):
    def test_pairs_can_name_exact_source_view_and_mask(self):
        with tempfile.TemporaryDirectory(prefix="coherence_pairs_") as td:
            root = Path(td)
            src = np.zeros((360, 640, 3), dtype=np.uint8)
            src[:, :320] = [200, 30, 30]
            src[:, 320:] = [30, 200, 30]
            src_path = root / "0001.jpg"
            Image.fromarray(src).save(src_path)
            mask = np.zeros((360, 640), dtype=np.uint8)
            mask[:, :320] = 255
            mask_path = root / "0001_mask.png"
            Image.fromarray(mask, mode="L").save(mask_path)
            render = np.zeros((180, 320, 3), dtype=np.uint8)
            render[:, :] = [90, 90, 90]
            pairs = cg.make_pairs(
                [np.zeros((180, 320, 3), dtype=np.uint8)],
                [render],
                {
                    "schema": cg.SCHEMA_POSE_MAP,
                    "pairs": [
                        {
                            "source_path": str(src_path),
                            "mask_path": str(mask_path),
                            "render_frame": 0,
                            "region": 7,
                            "heldout": True,
                        }
                    ],
                },
            )
            self.assertEqual(len(pairs), 1)
            self.assertTrue(pairs[0]["heldout"])
            self.assertEqual(pairs[0]["region"], 7)
            self.assertGreater(int(pairs[0]["src"][..., 0].mean()), 80)  # exact source view, not the zero manifest pool
            self.assertIsNotNone(pairs[0]["mask"])
            self.assertGreater(float(pairs[0]["mask"].mean()), 0.05)


if __name__ == "__main__":
    unittest.main()
