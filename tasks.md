# Tasks — Rheo-gen integration (complete)

All planned work (I0–I4) is complete and archived in
[`docs/tasks-archive-2026-12-17.md`](docs/tasks-archive-2026-12-17.md)
("Integration plan I0–I4"), alongside the W1–W8/foundation archive
(`docs/tasks-archive-2026-12-13.md` and `docs/archive/`).

**Landed result (2026-12-17):** one versioned `ObservedWorld` contract
(`observed/world`, legacy `observed/rooms` diagnostic projection), rich
per-region invariants with explicit 256-material merge policy, single
`wholeness::bind_observed_world_seed` builder and CLI chain, pure
`ChamberSpec` closure with per-chamber form/style/variant/portal/headroom and
feature relief carriers, same-report `closure_report`/`route_report`,
`dzog-play` route visits + route-pose exposure calibration + `--manifest`/
`--trace`, structured `--diagnostics` with closure/route, deterministic source
region vs closed chamber contact sheets, and manifest-driven
`scripts/rebuild_world.py` builds.

**Canonical evidence:**
- Q2 `q2rtx_1280.lvl` SHA `98b98c58b87c...` (102,358 regions / 1,707 planes;
  14 regions, closure digest `6dae09bac3eb`, route `db7ed4954485`);
  `out/1323_q2_holon_free_6s.mp4` SHA `cc5b2b05ef0f...`.
- Wolf `wolf3d_1280.lvl` SHA `a35d1abff585...` (38,254 regions / 410 planes;
  15 regions, closure `ddb221db61b1`, route `197eed202b0e`);
  `out/1324_wolf3d_holon_free_6s.mp4` SHA `892e058a23c3...`.
- Gates: wholeness 11/11, biome 13/13, observation 17/17, observed-contact
  8/8, conformance 25/25, lawful 33/33, single-world 9/9, observer 18/18,
  world diversity 35/35; `qa.py test` product crates pass; storage 1.8 GiB.

No active tasks remain. Design truth: [`docs/whitepaper.md`](docs/whitepaper.md).
