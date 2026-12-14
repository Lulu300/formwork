# FIX-75 — Linux app build after WP-169 (Sonnet)

`linux.yml` run 1204 on `88633be0` fails to compile `formwork-app` on Linux: `app/src-tauri/src/lib.rs:170`, error E0283, type annotations needed for `PluginApi<_, _>` in the `formwork-memory` plugin built under `cfg(target_os = "linux")`. Fix it and any other Linux-only or Windows-only compile or lint error in the code WP-169 and WP-174 added.

## Owns and dependencies

```json
{
  "id": "FIX-75",
  "branch": "fix/75-linux-app-build",
  "dependsOn": ["WP-169", "WP-174"],
  "spec": ["§14"],
  "pitfalls": [],
  "owns": ["app/src-tauri/src/**/*"]
}
```

## User decisions

- 2026-12-14: "Oui, ton découpage me paraît bon, pas d'Astra 6.3 cette fois-ci. Pour le point 3, que tu me parles, pour les étiquettes, je suis d'accord avec toi. Et pour le point 2, il me semble que c'était comme ce que tu avais interprété dans Fix74. Tu peux nous démarrer, s'il te plaît?"

## Acceptance

1. Give the plugin builder its config type explicitly (for example `tauri::plugin::Builder::<_, ()>::new`), with no behaviour change.
2. Read every `cfg(target_os = "linux")`, `cfg(windows)` and `cfg(not(...))` item in `app/src-tauri/src` against the exact locked crate sources in the Cargo registry (tauri 2.11.6, webkit2gtk, windows crates) and fix any further compile or clippy error the Mac cannot see. List each item checked in the report.
3. The Mac checks pass (`fw verify`). The coordinator proves the Linux build with `linux.yml` and the Windows lint after merge.

Out of scope — Behaviour changes, app/src and other crates.
