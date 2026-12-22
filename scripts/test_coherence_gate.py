#!/usr/bin/env python3
"""Run the coherence instrument panel self-test as a suite test."""
import json
import subprocess
import sys
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
SCRIPT = ROOT / "scripts" / "coherence_gate.py"


class CoherenceGateTest(unittest.TestCase):
    def test_selftest_passes(self):
        proc = subprocess.run(
            [sys.executable, str(SCRIPT), "selftest"],
            cwd=ROOT,
            capture_output=True,
            text=True,
            timeout=180,
        )
        self.assertEqual(proc.returncode, 0, proc.stderr or proc.stdout)
        payload = json.loads(proc.stdout)
        self.assertEqual(payload["selftest"], "pass")
        self.assertTrue(all(c["ok"] for c in payload["checks"]))
        labels = {c["label"] for c in payload["checks"]}
        for required in (
            "true candidate passes full panel",
            "I1 matched beats all adversarial controls",
            "adversarial transforms never beat matched I1 score",
            "shuffled render does not pass I1/I2",
            "ledger deterministic digest",
        ):
            self.assertIn(required, labels)


if __name__ == "__main__":
    unittest.main()
