# FIX-83 report

Base 9d976e3092a9ac61bf94fd374fe679042ba7ef39, code tip 7df0cce67bd7608a8bf7b46ff054e47c1ff8bc32.

- Product code: `run_job` waits for its helper with `wait_with_output`, so the helper is reaped. The engine is the helper's child. After the group kill it is orphaned and reparented to PID 1, so only the parent can reap it, and the app has no way to. A container without an init leaves it a zombie. No product change.
- Test fix (`app/src-tauri/src/commands.rs`): the test polls `ps -o stat= -p <engine>` for up to 5 s. It counts an empty state or one starting with `Z` as gone, and still fails if the engine runs.
- Comment fix (`crates/ops/src/convert.rs`): `diagram_cli` is skipped in the JSON of a front end, and only the `app-job` helper takes it as its own job field.
- Mac, 20 runs of `a_running_job_stops_with_the_processes_it_started` at 3 test threads: 20/20 pass.
- Linux without init: the full app was not built there (Tauri system libraries). A `formwork-fix83-noinit` container (rust:1.99.1-bookworm, `sleep` as PID 1, no `--init`) ran the same scenario 3 times: group kill, then `kill -0` still succeeded and `ps` showed state `Z` every time. The old check fails there. The new check sees `Z` and passes. The container and the temporary script were removed. I pulled no image.
- `fw check FIX-83`: scope OK. App `cargo clippy --all-targets -D warnings`: clean.
- `fw verify FIX-83` (fw from the base, `RUST_TEST_THREADS=3`, temporary FORMWORK_HOME): ok in 357 s. cargo 1969 passed, 9 unavailable. node 74. npm 578. app 142 passed, 2 unavailable. Log: /tmp/fix83-verify.log.
- Retained: worktree and its `target/`.

## Independent review

## FIX-83 review: PASS
Base 9d976e30, tip cc105258 (clean worktree, branch not modified).
1. Test: polls ps -o stat= -p up to 5 s; gone (empty) or Z counts as gone; a live sleep shows S and fails after 5 s. ps parsing checked on macOS (Ss, error on bad pid); procps on Linux gives the same stat column. Note: busybox ps (Alpine) may lack -p; not a CI case.
2. Zombie claim: run_job reaps the helper via wait_with_output; the engine is the helper's grandchild, orphaned by the group kill, so only init can reap it. Confirmed; no product fix possible.
3. Comment in convert.rs matches the AppJob::Convert diagram_cli field in cli/main.rs.
4. Test 10/10 pass (3 threads). fw check scope OK. fw verify ok: cargo 1969, node 74, npm 578, app 142 (9+2 unavailable). App clippy -D warnings clean.
Not run: Linux container (implementer reported it); coordinator checks CI.
Log: $TMPDIR/formwork-review-XXXX.grSmOuGp6U/verify.log

### CI

- ci.yml run 3857 on cc105258 (jobs=linux): all six jobs success, app job included.
