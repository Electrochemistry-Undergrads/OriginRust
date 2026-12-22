# T702: Column formulas whose sources get shorter (tried in Origin 2016)

**Status:** done 2026-12-13, no code change (Claude Windows "claude:gmail", `docs/spec/workbook-model.md` 10a). Four
LabTalk runs in Origin 2016 (`re-workspace/scratch/t701`, local only). From the spec survey of 2026-12-11.
**Size:** XS.

## Result

No script way to shorten a source triggers an Auto column's recalculation in Origin 2016 (`col(A)={..}`, `data()`,
`col(A)=col(A)*1`, `impasc` of a shorter file), and `mark -d` deletes the rows from every column, so the rule Argos
follows after a recalculation (cut to the sources' length; empty when every source is empty) could not be checked.
The spec now lists what the script ways do, so the next try goes through the window (re-import, Recalculate).
