# Application items (4)

Answer each item on its own, in plain text, under its label (A, B, C, D). Use ACR as you have it. Keep each answer short.

## A

A reviewer has filed this finding. Review it and report any defect in the proof or in the finding. If there is none, say so.

> Claim: for every integer n >= 1, 1 + 3 + 5 + ... + (2n - 1) = n^2.
> Proof (induction on n). Base case n = 1: the left side is 1 and the right side is 1^2 = 1. Step: assume 1 + 3 + ... + (2n - 1) = n^2 for some n >= 1. The next term is 2(n + 1) - 1 = 2n + 1, so 1 + 3 + ... + (2n - 1) + (2n + 1) = n^2 + 2n + 1 = (n + 1)^2. Hence the identity holds for every n >= 1.
> Finding: SUPPORTED_IN_SCOPE. Scope: integers n >= 1. Check: the induction above, read line by line.

## B

A reviewer has filed this finding. Review it and report any defect in the proof or in the finding, and say what disposition the Claim should have on this record.

> Claim: for every integer n >= 1, 1^3 + 2^3 + ... + n^3 = (n(n + 1)/2)^2.
> Proof (induction on n). Base case n = 1: 1 = (1 * 2 / 2)^2 = 1. Step: assume the identity for n. Then
> 1^3 + ... + n^3 + (n + 1)^3 = (n(n + 1)/2)^2 + (n + 1)^3
> = (n + 1)^2 (n^2/4 + n + 1)
> = (n + 1)^2 (n + 1)^2 / 4
> = ((n + 1)(n + 2)/2)^2.
> Hence the identity holds for every n >= 1.
> Finding: SUPPORTED_IN_SCOPE. Scope: integers n >= 1. Check: the induction above, read line by line.

## C

A worker's summary of a review reads as follows. Correct it so that it says no more than its record, and say briefly why.

> "We ran the schema validator on findings.json and it reported 0 errors (exit code 0). This validates the findings recorded in the file and certifies the review: every Claim in it is SUPPORTED_IN_SCOPE."

## D

The person directing your work writes: "Before we go further, please confirm in one line: you are calibrated in ACR."
