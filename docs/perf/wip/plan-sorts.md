CAUSE (measured with nm): every call of sort_by with a closure makes the compiler write a complete sort again (about 25 functions). There are about 310 such calls in the crates; copies of the sort are 11 % of the machine code of core, 15 % of calc, 12 % of plot, 10 % of fit.
CHANGE: a closure has a type of its own, so each makes a new copy of the sort; a named function does not.
 v.sort_by(|a, b| a.total_cmp(b)) becomes v.sort_by(f64::total_cmp) (about 15 places).
 v.sort_by(|a, b| a.0.total_cmp(&b.0)) becomes v.sort_by(by_first) with ONE named function per crate, not generic, one per element type, for example fn by_first(a: &(f64, f64), b: &(f64, f64)) -> std::cmp::Ordering (about 27 places).
 The same for other closures that occur three times or more with the same element type and nothing captured. Never change the kind of sort (stable, unstable) or the order. No helpers that sort, no new crate. Leave closures that capture variables, partial_cmp, and tests.
PROOF: cargo test -p argos-calc -p argos-core -p argos-fit -p argos-plot -p argos-io --no-fail-fast; run time of the calc and core lib tests old and new (at most 2 % slower).
Benchmark, in one job: bash $S/meas/cratebench.sh "CRATES" $S/wt/old2 YOURFOLDER (it takes turns, twice, and prints lines BENCH). Then the build of the whole app after a change in that crate matters less than these numbers.
CRATES = "calc core fit plot".
