# FIX-412a — One font scan per Appearance mount (Sonnet)

Goal: stop the repeated system font requests in the profile editor. Read SPEC §14 (Appearance), §15 idle budget. No conversion pitfall applies.

Owns: app/src/lib/screens/profiles/{AppearanceTab.svelte,theme-catalog.svelte.ts,theme-catalog.test.ts}, an adjacent Vitest lifecycle test or test component if necessary, the Appearance sentence in docs/spec/app.md.

## User decisions

- 2026-12-13: "Je suis d'accord avec toi. Peux-tu me donner le message a l'agent qui fait actuellement des taches puis lancer des agnts pour les nouveaux poitns a mettre dans cette phase ?"

## Acceptance

- The current effect calls loadSystemFonts, tracks themes.system and resets it in cleanup. A delayed mock in a reactive owner triggered 1,001 calls before Svelte aborted. Fix the lifetime and test it through the real reactive owner or a shared lifecycle function used by the component. Avoid a test that just calls loadSystemFonts directly.
- One invocation while mounted even with a delayed answer. System choices populate. On unmount release, ignore stale answers, remount successfully. No change to the API or theme behavior. Check Svelte and Vitest.
- Branch fix/412a-fonts. Follow AGENTS.md. Keep the worktree for an independent Mac verifier and report tests. No push, merge, CI or release. Coordinator owns changelog integration.
