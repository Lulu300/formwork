# CHECK-191 — Platform and screen checks before the gate (Sonnet)

Close every STATUS open point that needs a real platform or a screen, and look at what this phase's packages could not see. Checks only: fix nothing; a defect becomes a FIX package. Read SPEC §14 and §15, [STATUS](STATUS.md) "Open points", the notes for CHECK-191 in [PHASE-4.14](PHASE-4.14.md), and [CHECK-167-report](CHECK-167-report.md) for the Appearance method.

## Owns and dependencies

```json
{
  "id": "CHECK-191",
  "branch": "check/191-platforms",
  "dependsOn": ["WP-194", "WP-177"],
  "spec": ["§14", "§15"],
  "pitfalls": ["ENC-06", "TPL-41"],
  "owns": ["docs/work/CHECK-191-report.md"]
}
```

## User decisions

- 2026-12-16: "Pourquoi tu exclues encore des tâches qui sont dans les tâches non? Faudrait pas en profiter pour tout faire, pour une bonne fois pour toutes, ne plus rien avoir à faire sur l'application, parce que ça fait plusieurs fois qu'en démarrant une phase, je demande à faire tous les points qui sont ouverts Et il y en a toujours qui sont mis de côté."

## Acceptance

Build the release app and CLI from the base in your worktree; use a temporary `FORMWORK_HOME` with synthetic profiles. Never touch the user's real Formwork folder, installed apps, settings or `samples/`. Screenshots only where listed, resized with `sips -Z 1000`. If a screen cannot be driven without taking over the user's screen, ask the coordinator before doing it.

1. **Mac screens.** One screenshot each: the work screen's options area opened (WP-187a), the profile card's template check view and the "Inspect a Word template" window (WP-194), and the bake window enabled. Judge each against the app's design.
2. **Windows GUI.** On the Windows VM (see the fleet inventory), install the app from a CI build of the base, walk the main screens once (Convert, Profiles with the bake window, Settings), convert one synthetic document, and take one screenshot of the bake window. Drive ejection (WP-143): no removable drive can be attached, so check the closest thing (a virtual or network drive the VM can detach), and say exactly what stays untested.
3. **Old versions reading 4.11 settings.** Install a real 4.11 app in a temporary home (Mac), save settings with it, then read them with 4.9.0 and 4.10.0, and with the base; report what each keeps.
4. **Appearance.** Five visits of Appearance, three runs, on a quiet machine with load recorded, as CHECK-167; say whether a gap remains.
5. **Network share.** Write-back and `version bump` on a Markdown file on NFS (the OrbStack mount on the Mac, in a `formwork-` folder) and on SMB (a share of the Windows VM or another `formwork-` share you create and remove): confirm the second comparison gives no false "changed" (ENC-06).
6. Report in `docs/work/CHECK-191-report.md`: per item, what was checked, result, evidence and what stays; at most 15 lines of observations; retained paths with sizes. Remove everything you created (VM installs included, unless the coordinator says otherwise).

Out of scope — Code changes, Word release checks (CHECK-193).
