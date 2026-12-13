# Engineering phase after 4.12

**Active since 2026-12-13.** See [STATUS.md](STATUS.md) for verified tips and current assignments. Give each agent a compact assignment, automate the objective checks and retain independent review. This phase ends at an engineering gate. It has no application release, version bump or 4.13 implementation.

## Start in a fresh session

1. Confirm GATE-4.12, WP-155 and the 4.12 handoff are complete in [STATUS.md](STATUS.md) or its archive. Start from the integrated release history on main. Keep the 4.12 release tag unchanged. If this plan was prepared on a side branch, integrate its documentation commit after the handoff. Verify that no reserved ID or branch name has since been taken.
2. Read AGENTS.md, [PLAN.md](PLAN.md) and this page. Make WORKFLOW the active phase in STATUS and copy the seven core rows below. Keep unrelated open points and the completed release history. The coordinator updates that table, never the implementers.
3. Record the base commit and the current baseline from [the checks](WORKFLOW-CHECKS.md#baseline). Confirm no outstanding worktree owns the same files. Dispatch **only [WP-156](WP-156.md)** first, in its own worktree with its assigned model. It bootstraps the checks using the existing rules. The proposed commands do not exist yet.
4. Each later wave starts from verified merges on main. Transfer the brief, exact base, relevant check section and report location. Every WP uses a dedicated branch and worktree. A fresh Mac verifier checks the diff, decisions and evidence. Keep the current Done means commands until the replacement proves parity.

## Core schedule

| Package | Deliverable | Model | Wave | Requires | Initial state |
|---|---|---|---|---|---|
| [WP-156](WP-156.md) | Read the brief and check the actual scope | Opus | 1 | 4.12 closed | ready |
| [WP-157](WP-157.md) | Run checks and collect evidence | Opus | 2 | WP-156 | todo |
| [WP-158](WP-158.md) | Enforce high-signal Rust lints | Sonnet | 2 | WP-156 | todo |
| [WP-159](WP-159.md) | Catch unused UI code and translation drift | Sonnet | 2 | WP-156 | todo |
| [WP-160](WP-160.md) | Check the actual integrated app on pushes and PRs | Opus | 3 | WP-157, WP-158, WP-159 | todo |
| [WP-161](WP-161.md) | Check shell scripts and Forgejo workflows | Sonnet | 4 | WP-160 | todo |
| [WP-162](WP-162.md) | Pilot the smaller root instructions and adopt them last | Opus | 5 | WP-161 | todo |

WP-157, WP-158 and WP-159 own disjoint paths. They may be developed in parallel. Merge in number order and recheck the integrated result. Start with one cold Rust build at a time and two or three test threads per worktree. Adjust for measured load. WP-160 and WP-161 both touch CI and must be serialized. Pilot the new instructions only after the commands and CI are available.

## Selected advisory work

| Package | Deliverable | Model | Wave | Requires | Initial state |
|---|---|---|---|---|---|
| [WP-159b](WP-159b.md) | Compare code quality findings with the phase baseline | Astra 6.3 | 2b | WP-157, WP-158, WP-159 | todo |

Review the report and its false positives at the gate. Keep the existing checks and the high-confidence lint policies in force. The user authorized Astra 6.3 for this phase, including fresh independent Mac reviews.

## Gate correction

| Package | Deliverable | Model | Requires |
|---|---|---|---|
| [WP-162a](WP-162a.md) | Repair the PDF-16 test fixture exposed by Windows PR #1 | Astra 6.3 | WP-162 |

Review the correction separately alongside the eight fixed gate entries. Require the same trusted scope, execution, independent review and integrated checks. Preserve the first failure and use the same authorized PR.

## Prepared extensions

These preserve the remaining audit recommendations. Default to the seven core packages for a short phase. The coordinator may include individual extensions in this engineering session before the gate if the scope and available time permit. Record the decision in STATUS. Reserve the unused IDs and carry forward unselected work explicitly. No extension is a prerequisite for the core gate.

| Package | Deliverable | Model | Wave | Requires | Initial state |
|---|---|---|---|---|---|
| [WP-163a](WP-163a.md) | Check published capabilities against the MCP registry | Sonnet | A | WP-162 | reserve |
| [WP-163b](WP-163b.md) | Link pitfalls to evidence without overstating coverage | Sonnet | A | WP-162 | reserve |
| [WP-164a](WP-164a.md) | Fail on incomplete fixture conversion and validation | Sonnet | A | WP-162 | reserve |
| [WP-164b](WP-164b.md) | Reuse one immutable corpus in the Linux job | Opus | B | WP-164a | reserve |
| [WP-165](WP-165.md) | Verify a release folder offline before publication | Opus | A | WP-162 | reserve |

The extensions cover capability drift and pitfall evidence (E4), integrity before corpus reuse (E5), and an offline release rehearsal (E6). If WP-164b is selected, include WP-164a. Recheck script and workflow ownership after each wave.

## Coordinator and gate

- Use the model column with the existing Opus/Sonnet dispatch rules and a fresh Sonnet verifier on the Mac. Astra 6.3 is also authorized when needed. Record the chosen model. Reserve a separate integration review for the phase gate.
- For a FIX, return the numbered findings to the implementer and rerun verification at the new tip. Escalate after two FIX rounds per PLAN. Use `git merge-tree --write-tree` on actual commits before merging. Treat conflicts as review work. After a Rust wave dispatch Windows lint. The Mac PASS precedes merge. A failed or pending Windows run after wave 2 blocks wave 3 until resolved. After every app merge run both explicit native app checks on main.
- At [GATE-WORKFLOW](GATE-WORKFLOW.md), record package revisions, local and CI outcomes, pilot results, any deferred work, cleanup and the user’s decision. Missing required proof stays pending. Keep the previous root instructions if parity is unproven.
- After approval, update STATUS with the next proposed product phase, 4.13, covering output consistency, file safety, responsive MCP and measured resource use. Close this session. Start 4.13 separately only on request.

## User decisions

- 2026-12-13: "oui" to "GATE-WORKFLOW demande une preuve sur une vraie pull request. Ton accord couvre les pushes Git, mais ouvrir une PR Forgejo crée une entrée durable et peut notifier les abonnés. M’autorises-tu à ouvrir puis fermer sans fusion une seule PR de validation sur les commits vérifiés, sans commentaire ni demande de revue, puis à supprimer la branche temporaire ?"
- 2026-12-13: "Oui, pousser les commits vérifiés pour la CI avec le miroir public"
- 2026-12-13: "Je suis d'accord avec toi, peux-tu preparer cette phase intermediaire, comme ça on peut la commencer des que possible"
- 2026-12-13: "Par exemple avoir le plus de verifications statiques pour eviter de surcharger les agnts de regles a lire et a suivre dans les ficheirs AGENTS.md pour ne pas polluer leur contexte."
- 2026-12-13: "D'ailleurs tu peux lancer des agents Astra 6.3 si besoin, pour le moment je faisais le projet avec claude, mais si toi tu as besoin de lancer des agnts je t'autorise a la faire avec des agents 6.3 astra"

The CI authorization covers verified Git pushes with public mirroring and one validation PR on Forgejo. Close it without merging, commenting or requesting review, then remove its temporary branch. Release tags, publishing app builds and external messages remain outside this phase. The sequence, pilot targets and optional scope are engineering recommendations.
