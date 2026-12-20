#!/usr/bin/env python3
"""Run the multi-level coherence gate self-test as a suite test."""
import json
import subprocess
import sys
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
SCRIPT = ROOT / "scripts" / "coherence_levels_gate.py"


class CoherenceLevelsGateTest(unittest.TestCase):
    def test_selftest_passes(self):
        proc = subprocess.run(
            [sys.executable, str(SCRIPT), "--world", "smb3_90", "--selftest"],
            cwd=ROOT,
            capture_output=True,
            text=True,
            timeout=180,
        )
        self.assertEqual(proc.returncode, 0, proc.stderr or proc.stdout)
        payload = json.loads(proc.stdout)
        self.assertEqual(payload["selftest"], "pass")
        self.assertTrue(all(check["ok"] for check in payload["checks"]))
        labels = {check["label"] for check in payload["checks"]}
        for required in (
            "exact source start passes L0",
            "exact source continuation passes L2/L3",
            "generic closure fails continuation identity",
            "generic closure fails continuation structure",
            "missing observed-span ledger stays pending and blocks pass",
            "observed-page replay fails novel continuation",
            "missing observed-share manifest blocks free-roam pass",
        ):
            self.assertIn(required, labels)


if __name__ == "__main__":
    unittest.main()
