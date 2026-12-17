#!/usr/bin/env python3
"""Automatic source-region vs closed-chamber contact sheets.

Inputs are the structured `world report` JSON (observed-world chronology +
regions) and the `--unfold-scene --diagnostics` JSON (closure chambers/route).
Outputs two deterministic PNG sheets:
  * `source_regions.png` — source frames grouped by observed region, with
    region weight/form/confidence/light labels;
  * `closed_chambers.png` — top-down closure chamber plan with per-chamber
    region/style/variant/extents/portal/annex/features/luminaire labels.

No log parsing; all data comes from the structured reports.
"""
from __future__ import annotations

import argparse
import json
import math
import os
import sys
from pathlib import Path

try:
    from PIL import Image, ImageDraw, ImageFont
except Exception as error:  # pragma: no cover
    print(f"world_contact_sheets: PIL required: {error}", file=sys.stderr)
    raise SystemExit(2)

THUMB_W, THUMB_H = 192, 108
ROW_LABEL_W = 300
PAD = 8


def font(size: int = 12):
    try:
        return ImageFont.truetype("/usr/share/fonts/TTF/DejaVuSans.ttf", size)
    except Exception:
        try:
            return ImageFont.load_default()
        except Exception:
            return None


def load_frames(frames_dir: Path) -> list[Path]:
    if not frames_dir.exists():
        return []
    paths = sorted(
        p
        for p in frames_dir.iterdir()
        if p.suffix.lower() in (".png", ".jpg", ".jpeg")
    )
    return paths


def source_sheet(world: dict, frames_dir: Path, out_path: Path) -> dict:
    observed = world.get("observed_world") or {}
    regions = observed.get("regions") or []
    chronology = observed.get("chronology") or []
    frames = load_frames(frames_dir)
    fnt = font(12)
    fnt_title = font(16)
    rows = len(regions)
    width = ROW_LABEL_W + 4 * (THUMB_W + PAD) + PAD
    height = 34 + max(rows, 1) * (THUMB_H + PAD + 14)
    sheet = Image.new("RGB", (width, height), (18, 20, 24))
    draw = ImageDraw.Draw(sheet)
    draw.text(
        (PAD, 8),
        f"Source regions — {world.get('source') or 'world'} "
        f"({observed.get('valid_frames', 0)} valid / {observed.get('frame_count', 0)} frames, "
        f"unknown {observed.get('unknown_fraction', 0):.2f})",
        fill=(230, 232, 236),
        font=fnt_title,
    )
    sampled = 0
    if frames and chronology:
        stride = max(1, len(frames) // len(chronology))
        indices_by_region: dict[int, list[int]] = {r["id"]: [] for r in regions}
        for slot, region_id in enumerate(chronology):
            if region_id == 0xFFFF:
                continue
            frame_index = slot * stride
            if frame_index >= len(frames):
                continue
            if region_id in indices_by_region:
                indices_by_region[region_id].append(frame_index)
        for row_index, region in enumerate(regions):
            rid = region["id"]
            y = 34 + row_index * (THUMB_H + PAD + 14)
            label = (
                f"r{rid} f={region.get('form')} w={region.get('weight', 0):.2f} "
                f"n={region.get('support_count', 0)} c={region.get('confidence', 0):.2f} "
                f"l={region.get('light', [0, 0])[0]:.2f} "
                f"o={region.get('openness', 0):.2f} p={region.get('portal_width', 0):.2f}"
            )
            draw.text((PAD, y), label, fill=(205, 215, 225), font=fnt)
            hits = indices_by_region.get(rid, [])
            chosen: list[int] = []
            if hits:
                slots = min(4, len(hits))
                chosen = [hits[(i * (len(hits) - 1)) // max(slots - 1, 1)] for i in range(slots)]
            for col in range(4):
                x = ROW_LABEL_W + col * (THUMB_W + PAD)
                if col < len(chosen):
                    path = frames[chosen[col]]
                    try:
                        image = Image.open(path).convert("RGB")
                        image.thumbnail((THUMB_W, THUMB_H))
                        tile = Image.new("RGB", (THUMB_W, THUMB_H), (0, 0, 0))
                        tile.paste(image, ((THUMB_W - image.width) // 2, (THUMB_H - image.height) // 2))
                        sheet.paste(tile, (x, y + 14))
                        draw.text(
                            (x + 4, y + 14 + THUMB_H - 14),
                            f"frame {chosen[col] + 1}",
                            fill=(240, 240, 240),
                            font=fnt,
                        )
                        sampled += 1
                    except Exception:
                        draw.rectangle(
                            [x, y + 14, x + THUMB_W, y + 14 + THUMB_H],
                            outline=(90, 90, 90),
                            fill=(28, 30, 34),
                        )
                else:
                    draw.rectangle(
                        [x, y + 14, x + THUMB_W, y + 14 + THUMB_H],
                        outline=(55, 58, 64),
                        fill=(24, 26, 30),
                    )
    else:
        draw.text((PAD, 48), "no source frames available for this world", fill=(170, 170, 170), font=fnt)
    out_path.parent.mkdir(parents=True, exist_ok=True)
    sheet.save(out_path)
    return {"path": str(out_path), "regions": rows, "frames_sampled": sampled, "source_frames": len(frames)}


def closed_sheet(diagnostics: dict, out_path: Path) -> dict:
    closure = (diagnostics.get("projection") or {}).get("closure") or {}
    chambers = closure.get("chambers") or []
    route = diagnostics.get("route") or {}
    fnt = font(11)
    fnt_title = font(16)
    if not chambers:
        sheet = Image.new("RGB", (720, 120), (18, 20, 24))
        ImageDraw.Draw(sheet).text((12, 12), "closure report has no chambers", fill=(230, 230, 230), font=fnt_title)
        out_path.parent.mkdir(parents=True, exist_ok=True)
        sheet.save(out_path)
        return {"path": str(out_path), "chambers": 0}
    # Uniform draw scale for width/length, centered corridor plan stacked by v.
    max_len = max(float(c.get("length", 1.0)) for c in chambers)
    max_w = max(float(c.get("width", 1.0)) for c in chambers)
    scale = min(46.0 / max(max_w, 1.0), 70.0 / max(max_len, 1.0))
    cell_h = max(120, int(max_len * scale) + 28)
    cell_w = max(360, int(max_w * scale) + 200)
    width = cell_w + 80
    height = 76 + len(chambers) * cell_h + 40
    sheet = Image.new("RGB", (width, height), (18, 20, 24))
    draw = ImageDraw.Draw(sheet)
    draw.text(
        (12, 8),
        f"Closed chambers — {len(chambers)} chambers, {closure.get('distinct_signatures', 0)} distinct, "
        f"repeat {closure.get('repeated_ratio', 0):.2f}, styles {closure.get('style_counts')}, "
        f"variants {closure.get('variant_counts')}",
        fill=(232, 234, 238),
        font=fnt_title,
    )
    draw.text(
        (12, 32),
        f"route stops {len(route.get('stops') or [])} across {route.get('distinct_regions', '?')}/"
        f"{route.get('biome_regions', '?')} biome regions, portals {route.get('portal_count', '?')}, "
        f"lights {route.get('observed_luminaires', '?')}, features {route.get('feature_count', '?')}, "
        f"speed {route.get('walk_speed_mps', 0):.2f} m/s",
        fill=(175, 195, 210),
        font=fnt,
    )
    center_x = 40 + int(max_w * scale) / 2 + 40
    prev_bottom: tuple[int, int] | None = None
    for index, chamber in enumerate(chambers):
        top = 76 + index * cell_h
        w = max(24, int(float(chamber.get("width", 1.0)) * scale))
        l = max(24, int(float(chamber.get("length", 1.0)) * scale))
        x0 = center_x - w // 2
        x1 = center_x + w // 2
        y0 = top + (cell_h - 20 - l) // 2
        y1 = y0 + l
        style = str(chamber.get("style", "stone"))
        fill = (44, 72, 98) if style == "panel" else (92, 76, 56)
        outline = (150, 205, 255) if style == "panel" else (230, 198, 140)
        draw.rectangle([x0, y0, x1, y1], fill=fill, outline=outline, width=2)
        if prev_bottom is not None:
            px0, py0 = prev_bottom
            draw.line([center_x, py0, center_x, y0], fill=(250, 220, 120), width=4)
        # Portal marker on entry edge.
        if chamber.get("portal_kind") not in (None, 0):
            draw.rectangle(
                [center_x - max(6, int(chamber.get("door_half", 0.5) * scale)),
                 y0 - 3,
                 center_x + max(6, int(chamber.get("door_half", 0.5) * scale)),
                 y0 + 3],
                fill=(250, 220, 120),
            )
        # Feature markers by support: floor, wall, ceiling.
        supports = chamber.get("features_by_support") or [0, 0, 0]
        feature_text = "/".join(str(int(v)) for v in supports)
        for k in range(min(3, len(supports))):
            count = int(supports[k])
            for j in range(min(count, 4)):
                fx = x0 + 10 + (k * 18 + j * 5) % max(12, w - 20)
                fy = y0 + 16 + j * 12
                color = [(240, 190, 80), (120, 220, 160), (200, 150, 240)][k]
                draw.ellipse([fx - 3, fy - 3, fx + 3, fy + 3], fill=color)
        light = chamber.get("light") or [0.0, 0.0]
        label_lines = [
            f"#{index} k={chamber.get('k')} r{chamber.get('region')} pred={chamber.get('predecessor')}",
            f"{style} v{chamber.get('variant')} f{chamber.get('form')} sig={(chamber.get('signature') or '')[:10]}",
            f"{float(chamber.get('width', 0)):.1f} x {float(chamber.get('length', 0)):.1f} x {float(chamber.get('height', 0)):.1f} m",
            f"open {float(chamber.get('openness', 0)):.2f} light {float(light[0]):.2f}/{float(light[1]):.2f}",
            f"portal p{chamber.get('portal_kind')} top {float(chamber.get('door_top', 0)):.1f} annex {int(bool(chamber.get('annex')))}",
            f"features {feature_text} lum {'obs' if chamber.get('observed_luminaire') else 'inf'}",
        ]
        tx = x1 + 12
        for line_index, line in enumerate(label_lines):
            draw.text((tx, y0 + line_index * 15), line, fill=(225, 228, 235), font=fnt)
        prev_bottom = (center_x, y1)
    draw.text(
        (12, height - 24),
        f"closure digest {(closure.get('digest') or '')[:16]}  route digest {(route.get('digest') or '')[:16]}",
        fill=(150, 160, 172),
        font=fnt,
    )
    out_path.parent.mkdir(parents=True, exist_ok=True)
    sheet.save(out_path)
    return {"path": str(out_path), "chambers": len(chambers)}


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--name", default="world")
    parser.add_argument("--report", required=True, help="world report JSON path")
    parser.add_argument("--diagnostics", required=True, help="unfold diagnostics JSON path")
    parser.add_argument("--frames-dir", default="", help="source level_frames directory")
    parser.add_argument(
        "--out-dir",
        default=os.environ.get("WORLD_CONTACT_DIR", "/mnt/storage/opencode/world_contact_sheets"),
    )
    args = parser.parse_args()
    report = json.loads(Path(args.report).read_text())
    diagnostics = json.loads(Path(args.diagnostics).read_text())
    out_dir = Path(args.out_dir) / args.name
    out_dir.mkdir(parents=True, exist_ok=True)
    frames_dir = Path(args.frames_dir) if args.frames_dir else out_dir / "missing_frames"
    source = source_sheet(report, frames_dir, out_dir / "source_regions.png")
    closed = closed_sheet(diagnostics, out_dir / "closed_chambers.png")
    summary = {
        "schema": "rheo-world-contact-sheets/1",
        "name": args.name,
        "source": source,
        "closed": closed,
    }
    (out_dir / "summary.json").write_text(json.dumps(summary, indent=2) + "\n")
    print(json.dumps(summary))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
