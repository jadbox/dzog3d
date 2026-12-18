from pathlib import Path
import tempfile

import numpy as np
from PIL import Image

import rheo_measure as M


def test_structure_score_resamples_field_of_view():
    yy, xx = np.mgrid[0:720, 0:1280]
    pattern = 0.2 + 0.6 * (((xx // 16 + yy // 16) % 2).astype(float))
    pattern[360:, 640:] = 0.9
    src = Image.fromarray(np.uint8(np.clip(pattern, 0, 1) * 255))
    small = src.resize((640, 360), Image.BILINEAR)
    with tempfile.TemporaryDirectory() as tmp:
        src_path = Path(tmp) / "source.png"
        render_path = Path(tmp) / "render.png"
        src.save(src_path)
        small.save(render_path)
        score = M.structure_score(src_path, render_path)
        assert score > 0.9, f"structure_score must resample, got {score:.3f}"
