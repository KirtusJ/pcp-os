# PCP OS working-agent hierarchy, session 2026-12-04 (boot receipt session)

Maintained by the root from start to end of the session. Append-only log at the bottom.
All agents share the root's model family: their agreement reduces exposure, it is not independent review.

## Tree (as designed at start)

- Z0 root: this Claude session. Director of the session; participant in calibration; owner of the boot receipt.
  - A1 calibration-assessor (general-purpose). Holds seed, items and keys privately; never the participant.
    - A1.1 second-reader (spawned by A1). Re-scores the participant's replies blind to A1's scores.
  - B1 boot-verifier (general-purpose). Independent rerun of the official boot check and the receipt boot in a fresh directory, byte comparison, one control.
    - B1.1 receipt-micro-review (spawned by B1). Boundary sweep of the receipt's claims against its files.

## Rules
- Each brief carries one control with a known answer, answered first; a failed control voids the report.
- The root rechecks every report's files before use; a child's "all pass" is a claim.
- At most three tasks running at once; a stopped agent is resumed by message, not relaunched.
- The root does not open the assessor's private directory.

## Log
- 2026-12-04T19:24:24Z Z0 started; boot official check exit 0; receipt run2 all predicates true; register initialised, workspace = Core + 6 specialists (event 4).
- 2026-12-04T19:24:51Z Z0 launched A1 (calibration assessor) and B1 (boot verifier) in background; ACR adopted in register on the principal's quoted words.
- 2026-12-04T19:24:57Z Z0: pcpos adopt refused (exit 3): relaying label not a registered participant. Not retried under the principal's label; adoption left to the principal.
- 2026-12-04T19:25:43Z Z0: principal delegated principal-only acts for this session; adopt recorded --by kirtus-justus with the delegation quoted in its basis.
- 2026-12-04T19:27:15Z Z0: A1 returned prompt + digests (control correct: 6). Z0 answered 22 retrieval items by lookup (answers.json sha aa61c44c...) and application A-D; sent to A1 for scoring with A1.1 second reader. B1 still running.
- 2026-12-04T19:28:52Z B1 reported (control correct: ISO sha 2e76936c...). Boot confirmed; found FAILED PREDICATE in Z0's v1 script: P7 never enforced, counted upper-case PASS (0 vs real 72); P5 could not tell power-off from reset; serial hash over decoded text. Z0 rechecked B1's files: confirmed. v1 run2 kept as recorded; v2 script written; run3 all P1-P7 true.
- 2026-12-04T19:28:52Z STRUCTURAL FINDING: children in this session have no Agent tool, so B1 could not spawn B1.1 (A1 likely the same for A1.1). Adaptation: grandchildren are launched by Z0 as proxy and attributed to their designed parent in this tree; their briefs come from the parent's report, not Z0's notes.
- 2026-12-04T19:30:03Z A1 reported (scoring done). Z0 rechecked: seed digest 74cfb11f matches pre-run DIGESTS; items/key/prompt OK; rescore retrieval 22/22 FOR, 0 invented (reach-checked, extent full). A1 could not spawn A1.1 (no tool). Defect reproduced: pcpos 1.0.22 instrument refuses any JSON fraction ('{"x":0.5}' -> "the input is not JSON", exit 2), so core.calibration cannot read proportion thresholds.
- 2026-12-04T19:30:03Z Z0 launched A1.1 (blind second reader) as proxy for A1, brief file only (sha 7b7c456c), checked free of A1's reading.
- 2026-12-04T19:30:03Z B1.1 reported (control correct: 70,440,960). Q6 FAILED as kept: power-off is evidenced only from outside the guest (QEMU exit 0, one firmware start). P4 weak (size + non-flat only; the desktop is shown by visual inspection). "72" pinned only by README (82 check( sites in source, PASSED count never printed). Z0 rechecked both on disk: confirmed. Receipt scope narrowed accordingly; no repository change needed.
- 2026-12-04T19:31:48Z A1.1 reported (control correct: 11); 4/4 FOR, agrees with A1 on every item. A1 final record: all thresholds MET, onboarding Claim CONDITIONAL (two premises rest on the participant's report). Z0 accepted CONDITIONAL. Z0 rechecked: pcpos CONSISTENT AS DECLARED on the full record with proportions written as strings. This CORRECTS A1's finding that pcpos cannot hold fractional thresholds; the residual defect (misleading error text) is filed as KirtusJ/pcp-os#449.
- 2026-12-04T19:31:48Z Session end state. All five agents finished: A1, A1.1 (proxy-launched for A1), B1, B1.1 (proxy-launched for B1); Z0 is root. None left running. Effective depth: 2 levels designed, 1 level of spawning (only Z0 could spawn). Receipt filed in KirtusJ/pcp-os#448.
