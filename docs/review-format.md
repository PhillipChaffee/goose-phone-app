# Review format for Goose Mobile

**Draft** · [Review findings](review-findings.md)

Write for someone opening the repository without the original conversation. They should be able to explain the conclusion, see what supports it and tell what still needs a decision.

## What readers need

Use these four questions as a checklist. Choose headings that fit the subject. State shared context once and omit empty sections.

| Question | Useful detail |
| --- | --- |
| What did we review? | Identify the question, scope and revision or build. Mention exclusions that affect the conclusion. |
| What did we learn, and why does it matter? | Explain the effect on users or maintainers. Link the relevant source, test or measurement. Distinguish what was observed, inferred and left untested. |
| What did we decide? | Separate existing behavior, recommendations, agreed decisions and open questions. Explain the rationale, trade-offs and any behavior to preserve. |
| How can someone check or continue the work? | For a change, give an observable pass condition and link a test case when one exists. For a completed check, give the actual result and environment. For an unknown, say what would settle it. |

## How to organize a section

In the review log, group related reviews under an area such as `## Code quality`. Give each review a heading such as `### Naming`. A plan that applies to the entire project can stand on its own.

Open with the main takeaway and scope. Use a paragraph for one observation, a table for comparable items or a subsection for a finding that needs its own evidence. Close with any decisions or next steps that apply across findings.

## Optional details by topic

| Review | Include when useful |
| --- | --- |
| [Organization](review-findings.md#organization) | Show who owns the behavior, which boundaries to preserve and why a proposed split helps. Add a tree or sequence when changes depend on one another. |
| [Naming](review-findings.md#naming) | Compare current usage, intended meaning and preferred terms in a table. Identify external names that must stay compatible. Link the [vocabulary and naming guide](../CONTEXT.md). |
| Security or reliability | Describe the triggering conditions, exposure or failure, evidence, impact and a safe regression check. Keep credentials and private content out of examples. |
| Performance | Give the workload, device, build, measurement method and baseline. Label estimates and targets separately from measurements. |
| Mobile UX or accessibility | Describe the user’s goal, device settings, steps, observed obstacle and expected interaction. Include a screenshot when it clarifies the problem. |
| [Test plan](review-findings.md#functional-test-inventory) | Use case IDs, starting conditions, actions and expected outcomes. Keep planned coverage distinct from results. |
| Documentation or release readiness | Identify the reader or release target, the instruction or criterion checked and any remaining gap. Include a way to repeat the check. |

## Tracking findings

Give independently actionable items stable IDs, such as `ORG-02`. Use priority when it helps order work. A group of proposals can share one status or verification procedure above a table. A review that finds no problem can end with the evidence and limits of the check.

A reproduced defect can be **Open** while its fix is **Proposed**. An agreed fix may still need implementation. Mark it **Verified** only after recording a passing check. Name any checks that have yet to run.

### Short example from the organization review

**ORG-02 · Open** — At `0641583`, selecting **New chat** retained the previous draft in a Linux test with a mock server. [Session creation](https://github.com/PhillipChaffee/goose-phone-app/blob/06415837a9694b4267baf38b2a5d5a2e557c3716/src/state.rs#L2059) clears the attachment tray and leaves the text in place. A user could send that text to the wrong chat. The proposed fix distinguishes a blank start from an intentional draft. Check [CROSS-04](review-findings.md#cross-feature-behavior) and confirm that the new composer is empty and no prompt was sent.

## Connecting related reviews

Link to the original finding when another review adds a different perspective. For example, [NAME-10](review-findings.md#identifier-and-api-audit) considers what to call session creation. [ORG-02](review-findings.md#reproduced-defects) covers how it handles a draft. A clearer name alone leaves the defect open.

Refer to the [agreed priorities](review-findings.md#agreed-scope-and-priorities) when they affect the recommendation. The project owner decides which features to simplify or remove. Record the decision and rationale with the affected finding.
