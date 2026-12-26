CAUSE (measured with nm): 44 % of the machine code of argos-io (8600 functions) is serde code, most of it for reading and writing a whole Project (290 types derived in core). It is generic, so it is compiled in each crate and test program that calls serde_json::from_* / to_* with a Project or a part of it, three times over: from bytes (SliceRead), from text (StrRead) and from Value.
FIRST the experiment of $S/advice/json.md, item "First step".
CHANGE: items 1 and 2 of that file (non-generic functions in core: reading and writing a Project), and in addition ONE kind of reader and writer per type: texts are read with from_slice(text.as_bytes()) when the error text stays the same (check: the position in the text must be equal), files are written through the same formatter where the bytes stay identical. Measure with nm after each step how many functions are left in io.
 This moves work from io into core once, and takes it away from all others: count the total, not only io.
PROOF: saved project files byte-identical (same input, old and new program), all error texts of damaged project files identical, cargo test -p argos-core -p argos-io --no-fail-fast, python3 tools/feature-sets.py.
Benchmark, in one job: bash $S/meas/cratebench.sh "CRATES" $S/wt/old2 YOURFOLDER (it takes turns, twice, and prints lines BENCH). Then the build of the whole app after a change in that crate matters less than these numbers.
CRATES = "core io". Also the two test programs recalc and surface_fit of core.

Keep to_vec_pretty for the project file and compact to_vec for its parts: they give different bytes. Leave from_value calls alone. If the experiment shows no large gain, stop and report it.
