#!/usr/bin/env python3
"""Compare infinite planes with local, co-visible support on disjoint tracks."""

import argparse
import hashlib
import json
from pathlib import Path
import subprocess
import tempfile

import numpy as np
from PIL import Image, ImageDraw


def components(points, views, radius):
    """An edge needs both spatial proximity and a common fit observer."""
    close = np.linalg.norm(points[:, None] - points[None, :], axis=2) <= radius
    remaining = set(range(len(points)))
    groups = []
    while remaining:
        stack = [min(remaining)]
        remaining.remove(stack[0])
        group = []
        while stack:
            i = stack.pop()
            group.append(i)
            neighbours = [int(j) for j in np.flatnonzero(close[i])
                          if j in remaining and views[i] & views[j]]
            remaining.difference_update(neighbours)
            stack.extend(neighbours)
        groups.append(sorted(group))
    return sorted(groups, key=lambda group: (-len(group), group[0]))


def patch_tracks(evidence, annotations, canvas):
    """Assign only tracks whose annotated pixels name a single patch."""
    width, height = canvas
    sensor = evidence['intrinsics']
    masks = {}
    for label, frames in annotations.items():
        for frame, polygon in frames.items():
            mask = Image.new('1', (width, height))
            ImageDraw.Draw(mask).polygon([tuple(p) for p in polygon], fill=1)
            masks.setdefault(frame, []).append((label, np.asarray(mask)))
    result = {name: [] for name in annotations}
    for i, point in enumerate(evidence['points']):
        labels = set()
        for obs in point['observations']:
            u, v = obs['uv']
            x, y = int(u * width / sensor['width']), int(v * height / sensor['height'])
            if 0 <= u and 0 <= v and x < width and y < height:
                labels.update(label for label, mask in masks.get(obs['camera'], []) if mask[y, x])
        if len(labels) == 1:
            result[labels.pop()].append(i)
    return result


def interleaved_tracks(views, fit, holdout):
    # Reserve whole tracks, including any fit-camera observations of them.
    # A fixed fifth is independent of the plane seed and of the patch labels.
    def reserved(index):
        return int.from_bytes(hashlib.sha256(str(index).encode()).digest(), 'big') % 5 == 0

    return (np.array([i for i, names in enumerate(views) if names & fit and not reserved(i)], dtype=int),
            np.array([i for i, names in enumerate(views) if names & holdout and reserved(i)], dtype=int))


def relation_labels(patches, relations):
    """Associate named patches using fit tracks only; abstain on split votes."""
    def owner(name):
        votes = patches[name]['fit_votes']
        winner = int(np.argmax(votes))
        return winner if votes[winner] >= 3 and 2 * votes[winner] > sum(votes) else None

    labels = []
    for a, b, kind in relations:
        left, right = owner(a), owner(b)
        if left is not None and right is not None and left != right:
            labels.append(dict(a=left, b=right, kind=kind))
    return labels


def score_relations(binary, fit, inventory, path, labels):
    reference = dict(pairs=[[r['a'], r['b']] for r in labels], labels=labels)
    path.write_text(json.dumps(reference))
    output = subprocess.check_output([binary, 'evaluate', 'relations', '--evidence', str(fit),
                                      '--primitives', str(inventory), '--reference', str(path)], text=True)
    return output.splitlines()[-1]


def audit(evidence, planes, train, test, fit_views, tolerance, radius, patches):
    xyz = np.array([p['xyz'] for p in evidence['points']])
    normals = np.array([p['normal'] for p in planes])
    residual = np.abs(xyz @ normals.T + [p['offset'] for p in planes])
    owners = residual.argmin(axis=1)
    candidate = residual[np.arange(len(xyz)), owners] <= tolerance
    retained = np.zeros(len(test), dtype=bool)
    bounded = np.zeros(len(test), dtype=bool)
    report = []
    for i, normal in enumerate(normals):
        fit_ids = train[candidate[train] & (owners[train] == i)]
        test_mask = candidate[test] & (owners[test] == i)
        # Normal distance was already checked; connectivity is in the plane.
        tangent = xyz - (xyz @ normal)[:, None] * normal
        groups = components(tangent[fit_ids], [fit_views[j] for j in fit_ids], radius)
        if groups:
            distances = np.linalg.norm(tangent[test[test_mask], None] - tangent[fit_ids], axis=2)
            bounded[test_mask] = distances.min(axis=1) <= radius
            retained[test_mask] = distances[:, groups[0]].min(axis=1) <= radius
        report.append(dict(plane=i, fit_tracks=int(len(fit_ids)),
                           components=[len(g) for g in groups], bounded=int(bounded[test_mask].sum()),
                           infinite=int(test_mask.sum()), local=int(retained[test_mask].sum()),
                           fit_component_ids=[fit_ids[g].tolist() for g in groups]))
    by_patch = {}
    for name, ids in patches.items():
        mask = np.isin(test, ids)
        fit_mask = np.isin(train, ids) & candidate[train]
        by_patch[name] = dict(test_tracks=int(mask.sum()), infinite=int((candidate[test] & mask).sum()),
                              bounded=int((bounded & mask).sum()), local=int((retained & mask).sum()),
                              fit_votes=np.bincount(owners[train[fit_mask]], minlength=len(planes)).tolist())
    return dict(test_tracks=len(test), infinite=int(candidate[test].sum()), bounded=int(bounded.sum()),
                local=int(retained.sum()), planes=report, patches=by_patch)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('evidence', type=Path)
    parser.add_argument('--rheo', default='target/fast/dzog-tool')
    parser.add_argument('--seed', type=int, action='append', required=True)
    parser.add_argument('--out', type=Path, required=True)
    parser.add_argument('--patches', type=Path)
    args = parser.parse_args()
    evidence = json.loads(args.evidence.read_text())
    fit_names = {c['name'] for c in evidence['cameras'] if c['split'] == 'fit'}
    holdout_names = {c['name'] for c in evidence['cameras'] if c['split'] == 'holdout'}
    points = evidence['points']
    views = [{o['camera'] for o in p['observations']} for p in points]
    train = np.array([i for i, names in enumerate(views) if names & fit_names], dtype=int)
    test = np.array([i for i, names in enumerate(views) if names and names <= holdout_names], dtype=int)
    patches = {}
    relations = []
    if args.patches:
        annotations = json.loads(args.patches.read_text())
        scene = args.evidence.stem.removesuffix('_evidence')
        patches = patch_tracks(evidence, annotations[scene], annotations['canvas'])
        relations = annotations['relations'][scene]
        # Adjacent registered frames supply the new view split. No track used
        # for scoring may be used by either fitter.
        frame_names = sorted(fit_names | holdout_names)
        new_fit, new_holdout = set(frame_names[::2]), set(frame_names[1::2])
        new_train, new_test = interleaved_tracks(views, new_fit, new_holdout)
        for name, ids in patches.items():
            shared = sum(bool(views[i] & fit_names and views[i] & holdout_names) for i in ids)
            print(f'{name}: original fit-visible/shared/holdout-only '
                  f'{np.isin(train, ids).sum()}/{shared}/{np.isin(test, ids).sum()}; '
                  f'interleaved fit/test {np.isin(new_train, ids).sum()}/{np.isin(new_test, ids).sum()}')
        fit_names, holdout_names, train, test = new_fit, new_holdout, new_train, new_test
    if not len(train) or not len(test):
        parser.error('need fit tracks and disjoint holdout-only tracks')
    tolerance_m = 0.05  # incumbent CLI plane tolerance
    tolerance = tolerance_m / evidence['gauge']['scale_m_per_unit']
    radius = 8 * tolerance  # incumbent plane sampler's spatial cell scale
    fit = dict(evidence,
               cameras=[dict(c, split='fit' if c['name'] in fit_names else 'holdout')
                        for c in evidence['cameras']],
               points=[dict(points[j], observations=[o for o in points[j]['observations']
                                                      if o['camera'] in fit_names]) for j in train])
    assert not np.intersect1d(train, test).size
    runs = []
    with tempfile.TemporaryDirectory(dir=args.out.parent) as tmp:
        fit_path, fit_planes = [Path(tmp) / name for name in ('fit.json', 'planes.json')]
        fit_path.write_text(json.dumps(fit))
        for seed in args.seed:
            subprocess.run([args.rheo, 'evaluate', 'primitives', '--evidence', str(fit_path),
                            '--tolerance', str(tolerance_m), '--seed', str(seed),
                            '--out', str(fit_planes)], check=True, stdout=subprocess.DEVNULL)
            planes = json.loads(fit_planes.read_text())
            if not planes:
                raise ValueError(f'no fitted planes for seed {seed}')
            run = audit(evidence, planes, train, test, [names & fit_names for names in views],
                        tolerance, radius, patches)
            runs.append(dict(seed=seed, inventory=planes, **run))
            print(f'{seed}: infinite {run["infinite"]}/{len(test)}, '
                  f'bounded {run["bounded"]}/{len(test)}, largest {run["local"]}/{len(test)}')
            if args.patches:
                labels = relation_labels(run['patches'], relations)
                wrong = [dict(r, kind={'parallel': 'orthogonal', 'orthogonal': 'parallel'}[r['kind']])
                         for r in labels]
                ref_path = Path(tmp) / 'reference.json'
                scores = [score_relations(args.rheo, fit_path, fit_planes, ref_path, ref)
                          for ref in (labels, wrong)]
                runs[-1]['relations'] = dict(labels=labels, reference_pairs=len(relations),
                                             score=scores[0], wrong_kind=scores[1])
                print(f'  mapped pairs {len(labels)}/{len(relations)}; {scores[0]}; wrong: {scores[1]}')
    args.out.write_text(json.dumps(runs, indent=2) + '\n')


if __name__ == '__main__':
    main()
