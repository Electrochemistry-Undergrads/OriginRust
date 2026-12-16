# End Points Weighted baseline probes (T328)

`epw-ref.c` (our own Origin C) calls Origin 2016's `ocmath_create_baseline_end_weighted_linear` on
columns A and B of the active sheet and writes the baseline into C and D. `p1.txt` .. `p4.txt` are
LabTalk scripts for `../run-labtalk-safe.ps1 -Script pN.txt -WorkDir <dir with epw-ref.c>`;
`anchors.py` / `runs.py` list the rows where the baseline equals the data (the anchors). `sm-ref.c`
and `p5.txt` write Origin's own smoothings of the two end stretches for comparison. Results are in
docs/spec/analysis-tools.md 11.7.
