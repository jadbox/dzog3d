from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import source_fidelity_gate as S


def test_level_closure_graph_reads_plan_edges():
    world = {
        "regions": [
            {
                "id": i,
                "weight": 1.0,
                "contact": [j for j in range(3) if j != i],
                "extent": [1.0, 1.0, 1.0],
                "aperture": 0.1,
                "openness": 0.2,
                "portal_width": 0.3,
                "support": {"floor_level": 0.0},
                "ceiling_openness": 0.0,
            }
            for i in range(3)
        ],
        "contacts": [
            {"a": 0, "b": 1, "weight": 1.0, "transitions": 1},
            {"a": 1, "b": 2, "weight": 1.0, "transitions": 1},
            {"a": 0, "b": 2, "weight": 1.0, "transitions": 1},
        ],
        "features": [],
    }

    def node(i):
        return {
            "id": i,
            "region": i,
            "measured": True,
            "sky": False,
            "floor_y": 0.0,
            "ceil_y": 1.0,
            "u0": 0.0,
            "u1": 1.0,
            "v0": 0.0,
            "v1": 1.0,
            "openness": 0.2,
            "material_form": 0,
        }

    def edge(i, j):
        return {
            "a": i,
            "b": j,
            "a_region": i,
            "b_region": j,
            "tree": j == i + 1,
            "portal_kind": 0,
            "portal": {},
            "measured": True,
        }

    diag = {
        "projection": {
            "plan": {
                "nodes": [node(i) for i in range(3)],
                "edges": [edge(0, 1), edge(1, 2), edge(0, 2)],
                "components": 1,
                "loops": 1,
                "branches": 0,
                "levels": 1,
                "root": 0,
            },
            "closure": {
                "chambers": [
                    {
                        "k": i,
                        "region": i,
                        "portal_kind": 0,
                        "openness": 0.2,
                        "width": 1.0,
                        "length": 1.0,
                        "height": 1.0,
                        "door_half": 0.1,
                        "style": "stone",
                        "form": 0,
                    }
                    for i in range(3)
                ]
            },
        },
        "route": {
            "stops": [{"region": i, "k": i, "portal_kind": i % 3} for i in range(3)],
            "biome_regions": 3,
            "route_theme_coverage": 0.0,
        },
    }
    trace = [
        {"event": "route_visit", "frame": 0, "region": i, "k": i, "stop": i}
        for i in range(3)
    ]
    metrics = S.level_metrics(world, diag, trace, [0, 1, 2, 1, 2])
    graph = metrics["closure_graph"]
    assert graph["edges"] == 3, graph
    assert graph["true_positive"] == 3, graph
    assert abs(graph["jaccard"] - 1.0) < 1e-12, graph
    assert metrics["plan_topology"]["edges"] == 3


def test_level_aperture_uses_measured_openness_and_portal_width():
    world = {
        "regions": [
            {
                "id": 0,
                "weight": 1.0,
                "contact": [],
                "extent": [1.0, 1.0, 1.0],
                "aperture": 0.9,
                "openness": 0.2,
                "portal_width": 0.3,
                "support": {"floor_level": 0.0},
                "ceiling_openness": 0.0,
            }
        ],
        "contacts": [],
        "features": [],
    }
    diag = {
        "projection": {
            "closure": {
                "chambers": [
                    {
                        "k": 0,
                        "region": 0,
                        "portal_kind": 0,
                        "openness": 0.9,
                        "measured_openness": 0.2,
                        "portal_width": 0.3,
                        "width": 1.0,
                        "length": 1.0,
                        "height": 1.0,
                        "door_half": 0.1,
                        "style": "stone",
                        "form": 0,
                    }
                ]
            }
        },
        "route": {"stops": [{"region": 0, "k": 0, "portal_kind": 0}], "biome_regions": 1},
    }
    trace = [{"event": "route_visit", "frame": 0, "region": 0, "k": 0, "stop": 0}]
    metrics = S.level_metrics(world, diag, trace, [0, 0, 0])
    aperture = metrics["aperture_portal"]
    assert abs(aperture["openness_semantic_sim"] - 1.0) < 1e-9, aperture
    assert abs(aperture["portal_width_sim"] - 1.0) < 1e-9, aperture
    assert aperture["match"] > 0.999, aperture


def test_level_sky_match_compares_same_weighted_semantics():
    world = {
        "regions": [
            {
                "id": 0,
                "weight": 0.2,
                "contact": [],
                "extent": [1.0, 1.0, 1.0],
                "aperture": 0.1,
                "openness": 0.2,
                "portal_width": 0.0,
                "support": {"floor_level": 0.0},
                "ceiling_openness": 0.9,
            },
            {
                "id": 1,
                "weight": 0.8,
                "contact": [],
                "extent": [1.0, 1.0, 1.0],
                "aperture": 0.1,
                "openness": 0.2,
                "portal_width": 0.0,
                "support": {"floor_level": 0.0},
                "ceiling_openness": 0.1,
            },
        ],
        "contacts": [],
        "features": [],
    }
    diag = {
        "projection": {
            "closure": {
                "chambers": [
                    {
                        "k": 0,
                        "region": 0,
                        "portal_kind": 0,
                        "openness": 0.1,
                        "measured_openness": 0.2,
                        "portal_width": 0.0,
                        "width": 1.0,
                        "length": 1.0,
                        "height": 1.0,
                        "door_half": 0.0,
                        "ceiling_openness": 0.8,
                        "style": "stone",
                        "form": 0,
                    },
                    {
                        "k": 1,
                        "region": 1,
                        "portal_kind": 0,
                        "openness": 0.1,
                        "measured_openness": 0.2,
                        "portal_width": 0.0,
                        "width": 1.0,
                        "length": 1.0,
                        "height": 1.0,
                        "door_half": 0.0,
                        "ceiling_openness": 0.05,
                        "style": "stone",
                        "form": 0,
                    },
                ]
            }
        },
        "route": {"stops": [{"region": 0}, {"region": 1}], "biome_regions": 2},
    }
    trace = [{"event": "route_visit", "frame": 0, "region": 0, "k": 0, "stop": 0}]
    metrics = S.level_metrics(world, diag, trace, [0, 1, 0, 1])
    sky = metrics["sky"]
    assert abs(sky["closure_sky_mass_fraction"] - 0.2) < 1e-9, sky
    assert abs(sky["sky_match"] - 1.0) < 1e-9, sky


def test_default_q2_clip_tracks_fixed_world_clip():
    assert S.default_q2_clip().name == "1363_x6_q2_contact_order_6s.mp4"


if __name__ == "__main__":
    test_level_closure_graph_reads_plan_edges()
    test_level_aperture_uses_measured_openness_and_portal_width()
    test_level_sky_match_compares_same_weighted_semantics()
    test_default_q2_clip_tracks_fixed_world_clip()
    print("test_source_fidelity_plan_edges: pass")
