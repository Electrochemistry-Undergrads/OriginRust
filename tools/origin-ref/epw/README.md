# End Points Weighted baseline probes (T328)

`epw-ref.c` (our own Origin C) calls Origin 2016's `ocmath_create_baseline_end_weighted_linear` on
columns A and B of the active sheet and writes the baseline into C and D. `p1.txt` .. `p4.txt` are
LabTalk scripts for `../run-labtalk-safe.ps1 -Script pN.txt -WorkDir <dir with epw-ref.c>`;
`anchors.py` / `runs.py` list the rows where the baseline equals the data (the anchors). `sm-ref.c`
and `p5.txt` write Origin's own smoothings of the two end stretches for comparison. Results are in
docs/spec/analysis-tools.md 11.7.

`p6.txt` adds outlier sizes, rescaled and offset data, a step, ripples and noise. `pack.py p1 p2 p3 p4 p6`
(run where the `pN.out` dumps are) packs every case into `cases.json`; `evalrule.py cand.py` scores a rule
module `anchors(x, y, endsize, smoothwin, method)` against them; `final.py` is the rule Sheaf builds
(`calc::end_points_weighted_anchors`), with 46 rows wrong over the rippled and noisy cases.
