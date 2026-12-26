This is the largest part of a build from nothing: libraries take 1,891 of 2,658 s of compiler time.
Four settings of [profile.dev] in root Cargo.toml are compared in ONE job each, always with a separate CARGO_TARGET_DIR under $S/tgt-prof (deleted at the end of the job):
 A = as in $S/wt/old2; B = the list of libraries at opt-level 3 (in your folder); C = A plus lto = "off"; D = B plus lto = "off".
Add to the list of B: clap_builder, kittest, accesskit, color_quant, image, zune-jpeg, gif, zmij (check the names in Cargo.lock). Leave write-fonts, read-fonts, skrifa, rust_xlsxwriter at the default.
B leaves procedural macros (syn, serde_derive, clap_derive) unoptimised: this may slow each later build, so also try B2 = B plus syn, serde_derive, clap_derive, proc-macro2 and quote at opt-level 3 in the same list ([profile.dev.build-override] takes no list of packages).
Measure for each setting: (1) cargo build -p argos-app from nothing; (2) after touch crates/core/src/lib.rs: cargo check -p argos-core and cargo build -p argos-app; (3) after touch crates/ops/src/lib.rs: cargo check -p argos-ops; (4) the run time ("finished in") of cargo test -p argos-app, -p argos-calc, -p argos-io, -p argos-plot, twice each.
Take a setting only if the test run time in total is at most 2 % slower and no program more than 5 %, and (2) and (3) are not slower by more than 1 s.

A "touch and time" step needs one untimed build in that folder first.
The runs of the four settings in separate jobs only pick a winner: the speed of this machine drifts by more than the 2 % limit. Then run the test programs of A and of the winner in ONE job, alternating A, winner, A, winner, and decide on that job.

CHANGED BY THE LEAD while the jobs were queued: prof/measure.sh now also times one real edit in core, ops and app with incremental builds (lines edit-*, edit2-*), which counts most for the owner; the settings C and B2 are skipped; there is a new setting E = D plus opt-level 0 for argos-ops, -mcp, -cli and -launcher (job profile-E, queued by the lead). For E also compare the run time of cargo test -p argos-cli and -p argos-mcp with A in the final alternating job. Tests run once per setting; the final job with A and the winner alternates twice. The limit "not more than 1 s slower" applies to the edit lines.
