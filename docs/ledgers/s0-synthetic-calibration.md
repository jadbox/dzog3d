# S0 synthetic noise / covariance rows

20 deterministic synthetic scenes. `rheo-bench synthetic` writes them; `rheo-bench run` scores the shuffled-support control and full BA Schur covariance.

**Status:** noise-response calibration only. Empirical 68/95% coverage requires a pose/BA estimator over many noise realizations; it is not claimed here.

| scene | sigma px | holdout mean px | p90 px | rot trace rad^2 | trans trace m^2 | control mean px | verdict |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| synthetic_00 | 0.20 | 0.207 | 0.405 | 3.905e-05 | 6.267e-04 | 428.4 | PASS |
| synthetic_01 | 0.24 | 0.286 | 0.480 | 3.382e-05 | 5.728e-04 | 393.4 | PASS |
| synthetic_02 | 0.28 | 0.329 | 0.529 | 1.528e-05 | 2.040e-04 | 588.5 | PASS |
| synthetic_03 | 0.32 | 0.398 | 0.734 | 1.799e-05 | 3.308e-04 | 411.5 | PASS |
| synthetic_04 | 0.36 | 0.443 | 0.831 | 1.703e-05 | 3.209e-04 | 386.6 | PASS |
| synthetic_05 | 0.40 | 0.502 | 0.856 | 2.486e-05 | 2.914e-04 | 620.1 | PASS |
| synthetic_06 | 0.44 | 0.583 | 0.978 | 3.383e-05 | 5.730e-04 | 402.2 | PASS |
| synthetic_07 | 0.48 | 0.605 | 1.040 | 2.373e-05 | 4.431e-04 | 365.6 | PASS |
| synthetic_08 | 0.52 | 0.668 | 1.135 | 1.176e-05 | 1.497e-04 | 611.0 | PASS |
| synthetic_09 | 0.56 | 0.696 | 1.109 | 1.704e-05 | 3.211e-04 | 394.5 | PASS |
| synthetic_10 | 0.60 | 0.800 | 1.278 | 3.918e-05 | 6.284e-04 | 415.9 | PASS |
| synthetic_11 | 0.64 | 0.840 | 1.399 | 2.147e-05 | 2.648e-04 | 622.2 | PASS |
| synthetic_12 | 0.68 | 0.880 | 1.736 | 2.371e-05 | 4.426e-04 | 367.6 | PASS |
| synthetic_13 | 0.72 | 0.921 | 1.488 | 1.827e-05 | 3.364e-04 | 400.7 | PASS |
| synthetic_14 | 0.76 | 0.928 | 1.603 | 1.079e-05 | 1.405e-04 | 611.7 | PASS |
| synthetic_15 | 0.80 | 1.109 | 1.832 | 4.110e-05 | 6.595e-04 | 428.2 | PASS |
| synthetic_16 | 0.84 | 1.113 | 1.771 | 3.492e-05 | 5.947e-04 | 393.2 | PASS |
| synthetic_17 | 0.88 | 1.160 | 1.996 | 1.659e-05 | 2.196e-04 | 588.3 | PASS |
| synthetic_18 | 0.92 | 1.140 | 1.864 | 1.930e-05 | 3.511e-04 | 411.3 | PASS |
| synthetic_19 | 0.96 | 1.219 | 2.089 | 1.786e-05 | 3.394e-04 | 386.7 | PASS |

Pearson noise↔error **0.996**, Spearman **0.998**.
Pearson noise↔rotation trace **-0.153**, Spearman **-0.096**.
Pearson noise↔translation trace **-0.112**, Spearman **0.005**.

The trace varies with camera/point counts as well as noise; these are structural rows, not coverage.
