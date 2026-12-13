# Coordinator

Use one session per phase. Start with [STATUS](../STATUS.md), [PLAN](../PLAN.md) and the active [schedule](../WORKFLOW.md). Use the model table on every spawn. Record the model and apply only authorized exceptions. Keep integration review separate.

## Assignment and merge

- Commit only briefs, docs and STATUS directly on main. Even one line of code or tests needs a scoped WP or FIX branch and fresh independent Mac review. Write one-page briefs, splitting larger ones into WP-xxa and WP-xxb. Name exact SPEC sections and pitfall IDs. Quote relevant user decisions verbatim with dates under User decisions.
- Confirm verified dependencies and disjoint ownership across local and remote assignments. Supply full immutable assignment SHAs (base and exact review tip), branch, brief, [Done means](../FW.md#done-means), relevant checks and report location. Review changes to [WP-00 contracts](../archive/WP-00.md) before approval. Follow [the package flow](../PLAN.md#flow-for-one-wp) and [evidence rules](../FW.md#independent-review-and-gate). Authenticate independent reports and retain results before cleanup. Escalate to the user after two FIX rounds.
- Check actual commits with `git merge-tree --write-tree`. Review conflicts. Merge only the reviewed tip after PASS. Update STATUS. After **each** app merge run `cargo clippy --locked -p formwork-app --all-targets -- -D warnings` and `cargo test --locked -p formwork-app` on main with the front end and CLI prepared. Default members omit the app. After each Rust wave dispatch `windows.yml` with `jobs=lint`. Respect [wave blockers](../WORKFLOW.md#coordinator-and-gate).

## Close the phase

Enumerate exact gate job IDs from [CI routing](../FW.md#ci-routing) and the phase gate before accepting results. Check integrated evidence against that independent list. Record the decision. Missing proof stays pending. Obtain user approval at each phase boundary. Never infer publication authority from an earlier release. For releases measure timings and memory on a quiet machine, record load average and repeat above core count. Keep all platform, corpus, manual Word, packaging and release checks. Follow [the engineering gate](../GATE-WORKFLOW.md) this phase.

Update repository docs and name the next phase and packages in STATUS so a fresh session can start from the docs. After preserving evidence, remove obsolete CI artifacts, merged branches locally and remotely, and merged worktrees including targets. Run `cargo clean` in the main checkout. Clear leftover Formwork job containers and volumes inside the home server Linux runner's CI Docker, including failed jobs. Locate the Docker-in-Docker container via the fleet inventory and `docker ps`. Confirm project ownership at `/workspace/<owner>/<repo>`. Protect other jobs and caches. Only CI uses the default sccache directory, capped at 10 GB on Mac and 20 GB on Windows.

Report cleanup and retained sizes. Explicitly tell the user to start a new session for the next phase. Stop here even after approval.
