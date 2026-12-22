#!/usr/bin/env python3
"""Automatic source-region vs closed-plan contact sheets.

Inputs are the structured `world report` JSON (observed-world chronology +
regions) and the `--unfold-scene --diagnostics` JSON (closure chambers/route
and, when present, the RegionComplexPlan). Outputs two deterministic PNG sheets:
  * `source_regions.png` — source frames grouped by observed region, with
    region weight/form/confidence/light/extent/openness/portal/contact labels;
  * `closed_chambers.png` — top-down RegionComplexPlan layout (nodes from
    u0/u1/v0/v1/floor_y/ceil_y/openness/sky/material form/region, edges with
    tree/portal/level relations) when `diagnostics.projection.plan` is present,
    else the legacy stacked closure-chamber list.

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


def finite(value, default: float = 0.0) -> float:
    try:
        x = float(value)
    except (TypeError, ValueError):
        return default
    return x if math.isfinite(x) else default


def fmt_vec(value, digits: int = 2, limit: int = 3) -> str:
    if not isinstance(value, (list, tuple)):
        return "-"
    vals = [finite(v) for v in value[:limit]]
    if not vals:
        return "-"
    return "x".join(f"{v:.{digits}f}" for v in vals)


def load_frames(frames_dir: Path) -> list[Path]:
    if not frames_dir.exists():
        return []
    paths = sorted(
        p
        for p in frames_dir.iterdir()
        if p.suffix.lower() in (".png", ".jpg", ".jpeg")
    )
    return paths


def region_measured_values(observed: dict) -> dict:
    regions = observed.get("regions") or []
    raw_contacts = observed.get("contacts")
    contact_rows = raw_contacts if isinstance(raw_contacts, list) else []
    graph = observed.get("graph") if isinstance(observed.get("graph"), dict) else {}
    region_rows = []
    for region in regions:
        support = region.get("support") if isinstance(region.get("support"), dict) else {}
        contact_ids = region.get("contact")
        if contact_ids is None:
            contact_ids = region.get("contacts")
        portal = support.get("portal") if isinstance(support.get("portal"), dict) else None
        sky_open = support.get("sky_openness", region.get("ceiling_openness", 0.0))
        region_rows.append(
            {
                "id": int(region.get("id", -1)),
                "form": region.get("form"),
                "form_label": region.get("form_label"),
                "weight": finite(region.get("weight")),
                "support_count": int(region.get("support_count", 0) or 0),
                "confidence": finite(region.get("confidence")),
                "extent": [finite(v) for v in (region.get("extent") or [])][:3],
                "aspect": finite(region.get("aspect")),
                "openness": finite(region.get("openness")),
                "ceiling_openness": finite(region.get("ceiling_openness")),
                "sky": finite(region.get("ceiling_openness")) >= 0.5,
                "aperture": finite(region.get("aperture")),
                "portal_width": finite(region.get("portal_width")),
                "portal": portal,
                "contact_count": len(contact_ids or []),
                "floor_level": support.get("floor_level"),
                "ceiling_level": support.get("ceiling_level"),
                "sky_openness": sky_open if isinstance(sky_open, (int, float)) else None,
                "support_space": support.get("support_space"),
                "light": [finite(v) for v in (region.get("light") or [])][:2],
            }
        )
    edge_pairs = set()
    for region in region_rows:
        rid = region["id"]
        raw_region = next(
            (r for r in regions if int(r.get("id", -1)) == rid), {}
        )
        ids = raw_region.get("contact")
        if ids is None:
            ids = raw_region.get("contacts")
        for other in ids or []:
            nid = int(other)
            if nid != rid:
                edge_pairs.add((min(rid, nid), max(rid, nid)))
    portal_relations = 0
    level_relations = 0
    dihedral_relations = 0
    motor_relations = 0
    transitions = 0
    for contact in contact_rows:
        a = int(contact.get("a", -1))
        b = int(contact.get("b", -1))
        if a != b:
            edge_pairs.add((min(a, b), max(a, b)))
        transitions += int(contact.get("transitions", 0) or 0)
        relation = contact.get("relation") if isinstance(contact.get("relation"), dict) else {}
        if isinstance(relation.get("portal"), dict):
            portal_relations += 1
        if relation.get("level_delta") is not None:
            level_relations += 1
        if relation.get("dihedral") is not None:
            dihedral_relations += 1
        if relation.get("motor") is not None:
            motor_relations += 1
    has_contact_rows = isinstance(raw_contacts, list)
    if isinstance(raw_contacts, int):
        contact_count = raw_contacts
    elif has_contact_rows:
        contact_count = len(contact_rows)
    else:
        contact_count = int(observed.get("contacts") or len(edge_pairs))
    edge_count = int(graph.get("edges", len(edge_pairs) or 0))
    sky_regions = [r for r in region_rows if r["sky"]]
    portal_regions = [
        r
        for r in region_rows
        if r["portal_width"] > 0.0 or isinstance(r.get("portal"), dict)
    ]
    extents = [v for r in region_rows for v in r["extent"]]
    return {
        "region_count": len(region_rows),
        "contact_count": contact_count,
        "contact_edge_count": edge_count,
        "contact_list_available": has_contact_rows,
        "contact_transitions": transitions if has_contact_rows else None,
        "contact_portal_relations": portal_relations if has_contact_rows else None,
        "contact_level_relations": level_relations if has_contact_rows else None,
        "contact_dihedral_relations": dihedral_relations if has_contact_rows else None,
        "contact_motor_relations": motor_relations if has_contact_rows else None,
        "portal_region_count": len(portal_regions),
        "sky_region_count": len(sky_regions),
        "mean_openness": float(
            sum(r["openness"] for r in region_rows) / max(len(region_rows), 1)
        ),
        "mean_ceiling_openness": float(
            sum(r["ceiling_openness"] for r in region_rows) / max(len(region_rows), 1)
        ),
        "mean_aperture": float(
            sum(r["aperture"] for r in region_rows) / max(len(region_rows), 1)
        ),
        "mean_portal_width": float(
            sum(r["portal_width"] for r in region_rows) / max(len(region_rows), 1)
        ),
        "extent_min": min(extents) if extents else None,
        "extent_max": max(extents) if extents else None,
        "graph": graph,
        "regions": region_rows,
    }


def source_sheet(world: dict, frames_dir: Path, out_path: Path) -> dict:
    observed = world.get("observed_world") or {}
    regions = observed.get("regions") or []
    chronology = observed.get("chronology") or []
    measured = region_measured_values(observed)
    region_measured = {row["id"]: row for row in measured["regions"]}
    frames = load_frames(frames_dir)
    fnt = font(11)
    fnt_title = font(16)
    row_h = THUMB_H + PAD + 28
    rows = len(regions)
    width = ROW_LABEL_W + 4 * (THUMB_W + PAD) + PAD
    height = 34 + max(rows, 1) * row_h + 24
    sheet = Image.new("RGB", (width, height), (18, 20, 24))
    draw = ImageDraw.Draw(sheet)
    draw.text(
        (PAD, 8),
        f"Source regions — {world.get('source') or 'world'} "
        f"({observed.get('valid_frames', 0)} valid / {observed.get('frame_count', 0)} frames, "
        f"unknown {observed.get('unknown_fraction', 0):.2f}) | "
        f"regions {measured['region_count']} contacts {measured['contact_count']} "
        f"sky {measured['sky_region_count']} portals {measured['portal_region_count']}",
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
            rid = int(region["id"])
            details = region_measured.get(rid, {})
            y = 34 + row_index * row_h
            extent_text = fmt_vec(details.get("extent"), 2, 3)
            label = (
                f"r{rid} f={region.get('form')} w={region.get('weight', 0):.2f} "
                f"n={region.get('support_count', 0)} c={region.get('confidence', 0):.2f} "
                f"l={region.get('light', [0, 0])[0]:.2f} "
                f"o={region.get('openness', 0):.2f} p={region.get('portal_width', 0):.2f}"
            )
            measured_label = (
                f"  extent {extent_text} a={details.get('aperture', 0):.2f} "
                f"sky={details.get('ceiling_openness', 0):.2f} "
                f"contacts={details.get('contact_count', 0)} "
                f"{'SKY' if details.get('sky') else 'ceil'}"
            )
            draw.text((PAD, y), label, fill=(205, 215, 225), font=fnt)
            draw.text((PAD, y + 14), measured_label, fill=(150, 205, 225), font=fnt)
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
                        sheet.paste(tile, (x, y + 28))
                        draw.text(
                            (x + 4, y + 28 + THUMB_H - 14),
                            f"frame {chosen[col] + 1}",
                            fill=(240, 240, 240),
                            font=fnt,
                        )
                        sampled += 1
                    except Exception:
                        draw.rectangle(
                            [x, y + 28, x + THUMB_W, y + 28 + THUMB_H],
                            outline=(90, 90, 90),
                            fill=(28, 30, 34),
                        )
                else:
                    draw.rectangle(
                        [x, y + 28, x + THUMB_W, y + 28 + THUMB_H],
                        outline=(55, 58, 64),
                        fill=(24, 26, 30),
                    )
    else:
        draw.text((PAD, 48), "no source frames available for this world", fill=(170, 170, 170), font=fnt)
    contact_rel = (
        f"{measured['contact_portal_relations']}/{measured['contact_level_relations']}"
        if measured["contact_list_available"]
        else "n/a(report)"
    )
    draw.text(
        (PAD, height - 20),
        f"measured: openness {measured['mean_openness']:.2f} ceiling {measured['mean_ceiling_openness']:.2f} "
        f"aperture {measured['mean_aperture']:.2f} portal_w {measured['mean_portal_width']:.2f} "
        f"extent {measured['extent_min']}..{measured['extent_max']} "
        f"portal regions {measured['portal_region_count']} contact portal/level {contact_rel}",
        fill=(140, 155, 168),
        font=fnt,
    )
    out_path.parent.mkdir(parents=True, exist_ok=True)
    sheet.save(out_path)
    return {
        "path": str(out_path),
        "regions": rows,
        "frames_sampled": sampled,
        "source_frames": len(frames),
        "measured": measured,
    }


def _plan_node_color(material_form) -> tuple[int, int, int]:
    form = int(material_form) if isinstance(material_form, (int, float)) else 0
    if form == 9:
        return (44, 72, 98)
    if form == 1:
        return (56, 88, 60)
    return (92, 76, 56)


def _plan_sheet(diagnostics: dict, plan: dict, out_path: Path) -> dict:
    nodes = [n for n in (plan.get("nodes") or []) if isinstance(n, dict)]
    edges = [e for e in (plan.get("edges") or []) if isinstance(e, dict)]
    closure = (diagnostics.get("projection") or {}).get("closure") or {}
    chambers = closure.get("chambers") or []
    route = diagnostics.get("route") or {}
    chambers_by_region = {
        int(c.get("region", -1)): c for c in chambers if isinstance(c, dict)
    }
    node_by_id = {}
    for index, node in enumerate(nodes):
        node_by_id[int(node.get("id", index))] = node

    us = [finite(node.get("u0")) for node in nodes] + [finite(node.get("u1")) for node in nodes]
    vs = [finite(node.get("v0")) for node in nodes] + [finite(node.get("v1")) for node in nodes]
    min_u, max_u, min_v, max_v = min(us), max(us), min(vs), max(vs)
    span_u = max(max_u - min_u, 1e-3)
    span_v = max(max_v - min_v, 1e-3)
    plot_w, plot_h = 760, 690
    margin = 28
    scale = min((plot_w - 2 * margin) / span_u, (plot_h - 2 * margin) / span_v)
    plot_x0 = 32 + ((plot_w - 2 * margin) - span_u * scale) / 2.0
    plot_y0 = 78 + ((plot_h - 2 * margin) - span_v * scale) / 2.0
    width = 1420
    height = 980
    sheet = Image.new("RGB", (width, height), (18, 20, 24))
    draw = ImageDraw.Draw(sheet)
    fnt_title = font(16)
    fnt = font(11)
    fnt_small = font(9)

    def map_xy(u: float, v: float) -> tuple[float, float]:
        return (
            plot_x0 + (u - min_u) * scale,
            plot_y0 + (v - min_v) * scale,
        )

    node_rects: dict[int, tuple[float, float, float, float]] = {}
    for index, node in enumerate(nodes):
        nid = int(node.get("id", index))
        u0, u1 = finite(node.get("u0")), finite(node.get("u1"))
        v0, v1 = finite(node.get("v0")), finite(node.get("v1"))
        x0, y0 = map_xy(min(u0, u1), min(v0, v1))
        x1, y1 = map_xy(max(u0, u1), max(v0, v1))
        if x1 - x0 < 6:
            x1 = x0 + 6
        if y1 - y0 < 6:
            y1 = y0 + 6
        node_rects[nid] = (x0, y0, x1, y1)

    # Edges behind nodes. Gold solid = tree, violet thin = loop; portal marker
    # carries portal_kind; level relation marker when level_delta/floor_y differ.
    tree_edges = 0
    loop_edges = 0
    level_relations = 0
    portal_markers = 0
    portal_kinds = set()
    for edge in sorted(edges, key=lambda e: (int(e.get("id", 0)), int(e.get("a", 0)), int(e.get("b", 0)))):
        a_id, b_id = int(edge.get("a", -1)), int(edge.get("b", -1))
        if a_id not in node_rects or b_id not in node_rects:
            continue
        ax0, ay0, ax1, ay1 = node_rects[a_id]
        bx0, by0, bx1, by1 = node_rects[b_id]
        ax, ay = (ax0 + ax1) / 2.0, (ay0 + ay1) / 2.0
        bx, by = (bx0 + bx1) / 2.0, (by0 + by1) / 2.0
        is_tree = bool(edge.get("tree"))
        if is_tree:
            tree_edges += 1
            color, line_w = (245, 205, 110), 2
        else:
            loop_edges += 1
            color, line_w = (145, 120, 190), 1
        draw.line([ax, ay, bx, by], fill=color, width=line_w)
        mx, my = (ax + bx) / 2.0, (ay + by) / 2.0
        portal_kind = edge.get("portal_kind")
        portal = edge.get("portal") if isinstance(edge.get("portal"), dict) else {}
        kind = int(portal_kind) if isinstance(portal_kind, (int, float)) else -1
        portal_kinds.add(kind)
        portal_colors = {0: (250, 220, 120), 1: (120, 220, 240), 2: (240, 145, 120), 3: (180, 240, 140)}
        pcol = portal_colors.get(kind, (210, 210, 210))
        radius = 3 + int(min(5.0, max(0.0, finite(edge.get("aperture")) * 24.0)))
        draw.ellipse([mx - radius, my - radius, mx + radius, my + radius], fill=pcol, outline=(20, 20, 24))
        portal_markers += 1
        floor_delta = None
        a_node, b_node = node_by_id.get(a_id), node_by_id.get(b_id)
        if a_node is not None and b_node is not None:
            floor_delta = finite(b_node.get("floor_y")) - finite(a_node.get("floor_y"))
        level_delta = edge.get("level_delta")
        has_level = (
            isinstance(level_delta, (int, float)) and abs(float(level_delta)) > 1e-4
        ) or (floor_delta is not None and abs(floor_delta) > 0.05)
        if has_level:
            level_relations += 1
            delta = float(level_delta) if isinstance(level_delta, (int, float)) else floor_delta
            draw.rectangle([mx - 11, my - 7, mx + 11, my + 7], outline=(255, 150, 90), fill=(36, 28, 22))
            draw.text((mx - 9, my - 6), f"L{delta:+.1f}", fill=(255, 175, 120), font=fnt_small)
        if is_tree:
            tag = f"p{kind} a{finite(edge.get('aperture')):.2f}"
            if level_delta is not None and abs(finite(level_delta)) > 1e-4:
                tag += f" L{finite(level_delta):+.1f}"
            draw.text((mx + 4, my + 3), tag, fill=(200, 200, 208), font=fnt_small)

    sky_nodes = 0
    measured_nodes = 0
    for index, node in enumerate(nodes):
        nid = int(node.get("id", index))
        x0, y0, x1, y1 = node_rects[nid]
        form = node.get("material_form")
        is_sky = bool(node.get("sky"))
        sky_nodes += 1 if is_sky else 0
        measured_nodes += 1 if node.get("measured") else 0
        fill = _plan_node_color(form)
        outline = (140, 220, 255) if is_sky else (220, 190, 140)
        draw.rectangle([x0, y0, x1, y1], fill=fill, outline=outline, width=2)
        if is_sky:
            draw.line([x0, y0, x1, y0 + 8], fill=(110, 180, 220), width=1)
        region = node.get("region")
        label1 = f"n{nid} r{region} f{form} {'SKY' if is_sky else ''}".strip()
        label2 = f"o{finite(node.get('openness')):.2f} y{finite(node.get('floor_y')):.1f}..{finite(node.get('ceil_y')):.1f}"
        draw.text((x0 + 3, y0 + 2), label1, fill=(235, 238, 242), font=fnt_small)
        if y1 - y0 > 22:
            draw.text((x0 + 3, y0 + 13), label2, fill=(215, 225, 235), font=fnt_small)

    # Header + legend.
    draw.text(
        (12, 8),
        f"RegionComplexPlan — {len(nodes)} nodes, {len(edges)} edges "
        f"(tree {tree_edges}, loops {loop_edges}), branches {plan.get('branches')}, "
        f"loops {plan.get('loops')}, levels {plan.get('levels')}, "
        f"components {plan.get('components')}, sky {sky_nodes}, measured {measured_nodes}",
        fill=(232, 234, 238),
        font=fnt_title,
    )
    draw.text(
        (12, 32),
        f"closure {len(chambers)} chambers, {len(closure.get('edges') or [])} edges | "
        f"route stops {len(route.get('stops') or [])} across {route.get('distinct_regions', '?')}/"
        f"{route.get('biome_regions', '?')} biome regions, portals {route.get('portal_count', '?')}, "
        f"lights {route.get('observed_luminaires', '?')}, features {route.get('feature_count', '?')}, "
        f"speed {finite(route.get('walk_speed_mps')):.2f} m/s",
        fill=(175, 195, 210),
        font=fnt,
    )
    draw.text(
        (12, 52),
        f"layout u[{min_u:.2f},{max_u:.2f}] v[{min_v:.2f},{max_v:.2f}] scale {scale:.2f} px/m | "
        "edges: solid gold=tree, thin violet=loop, dot=portal kind, box=L level relation",
        fill=(155, 168, 182),
        font=fnt,
    )

    # Right panel: full node/source-region alignment labels.
    panel_x = 806
    panel_y = 78
    draw.rectangle([panel_x - 8, panel_y - 8, width - 12, height - 42], outline=(48, 54, 62))
    draw.text(
        (panel_x, panel_y - 4),
        "plan nodes ↔ observed source regions (chamber projection)",
        fill=(225, 230, 235),
        font=fnt,
    )
    line_y = panel_y + 18
    for index, node in enumerate(nodes):
        nid = int(node.get("id", index))
        region = int(node.get("region", -1))
        chamber = chambers_by_region.get(region, {})
        prov = node.get("provenance") if isinstance(node.get("provenance"), dict) else {}
        extent = fmt_vec(chamber.get("extent", node.get("extent")), 2, 3)
        line1 = (
            f"n{nid} r{region} u[{finite(node.get('u0')):.1f},{finite(node.get('u1')):.1f}] "
            f"v[{finite(node.get('v0')):.1f},{finite(node.get('v1')):.1f}] "
            f"f{node.get('material_form')} sky={int(bool(node.get('sky')))} "
            f"open={finite(node.get('openness')):.2f} "
            f"floor_y={finite(node.get('floor_y')):.2f} ceil_y={finite(node.get('ceil_y')):.2f}"
        )
        line2 = (
            f"   measured={bool(node.get('measured'))} prov={prov.get('origin', '?')}/"
            f"{prov.get('producer', '?')} | src r{region} form={chamber.get('form')} "
            f"extent={extent} sky_open={finite(chamber.get('sky_openness', chamber.get('ceiling_openness'))):.2f} "
            f"meas_open={finite(chamber.get('measured_openness', chamber.get('openness'))):.2f} "
            f"pred={chamber.get('predecessor')} lum={'obs' if chamber.get('observed_luminaire') else 'inf'}"
        )
        draw.text((panel_x, line_y), line1, fill=(205, 225, 240), font=fnt_small)
        line_y += 11
        draw.text((panel_x, line_y), line2, fill=(165, 180, 192), font=fnt_small)
        line_y += 15
        if line_y > height - 100:
            break
    line_y = max(line_y + 4, height - 92)
    draw.text(
        (panel_x, line_y),
        f"edge relations: {len(edges)} total | tree {tree_edges} loop {loop_edges} | "
        f"portal markers {portal_markers} kinds {sorted(portal_kinds)} | "
        f"level relations {level_relations}",
        fill=(190, 200, 212),
        font=fnt_small,
    )
    drawn_edges = sum(1 for e in edges if int(e.get("a", -1)) in node_rects and int(e.get("b", -1)) in node_rects)
    draw.text(
        (12, height - 24),
        f"closure digest {(closure.get('digest') or '')[:16]}  route digest {(route.get('digest') or '')[:16]}  "
        f"plan schema {plan.get('schema', '?')}",
        fill=(150, 160, 172),
        font=fnt,
    )
    out_path.parent.mkdir(parents=True, exist_ok=True)
    sheet.save(out_path)
    layout = {
        "mode": "region_complex_plan",
        "width": width,
        "height": height,
        "scale_px_per_m": scale,
        "u_range": [min_u, max_u],
        "v_range": [min_v, max_v],
        "nodes": len(nodes),
        "edges": len(edges),
        "drawn_edges": drawn_edges,
        "tree_edges": tree_edges,
        "loop_edges": loop_edges,
        "branches": plan.get("branches"),
        "loops": plan.get("loops"),
        "levels": plan.get("levels"),
        "components": plan.get("components"),
        "sky_nodes": sky_nodes,
        "measured_nodes": measured_nodes,
        "portal_markers": portal_markers,
        "portal_kinds": sorted(portal_kinds),
        "level_relations": level_relations,
        "node_labels": len(nodes),
        "edge_labels": tree_edges,
    }
    return {
        "path": str(out_path),
        "chambers": len(chambers),
        "plan_nodes": len(nodes),
        "plan_edges": len(edges),
        "plan_tree_edges": tree_edges,
        "plan_loop_edges": loop_edges,
        "plan_layout": layout,
    }


def closed_sheet(diagnostics: dict, out_path: Path) -> dict:
    closure = (diagnostics.get("projection") or {}).get("closure") or {}
    chambers = closure.get("chambers") or []
    route = diagnostics.get("route") or {}
    plan = (diagnostics.get("projection") or {}).get("plan")
    if not isinstance(plan, dict):
        plan = diagnostics.get("plan")
    if isinstance(plan, dict) and isinstance(plan.get("nodes"), list) and plan["nodes"]:
        return _plan_sheet(diagnostics, plan, out_path)
    fnt = font(11)
    fnt_title = font(16)
    if not chambers:
        sheet = Image.new("RGB", (720, 120), (18, 20, 24))
        ImageDraw.Draw(sheet).text((12, 12), "closure report has no chambers", fill=(230, 230, 230), font=fnt_title)
        out_path.parent.mkdir(parents=True, exist_ok=True)
        sheet.save(out_path)
        return {"path": str(out_path), "chambers": 0}
    # Legacy fallback: uniform draw scale for width/length, centered corridor
    # plan stacked by v.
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
