# FIX-80 — MCP cancel stops a PDF export; macOS heap trim (Opus)

Close the two MCP open points left after WP-173 (STATUS "Open points").

## Owns and dependencies

```json
{
  "id": "FIX-80",
  "branch": "fix/80-mcp-cancel",
  "dependsOn": [],
  "spec": ["§11", "§13"],
  "pitfalls": [],
  "owns": [
    "crates/pdf/src/**/*",
    "crates/pdf/tests/**/*",
    "crates/cli/src/mcp/**/*",
    "crates/cli/tests/all/mcp.rs",
    "crates/ops/src/memory.rs",
    "crates/ops/src/convert.rs",
    "docs/spec/mcp.md",
    "docs/spec/pdf.md"
  ]
}
```

## User decisions

- 2026-12-16: "Pourquoi tu exclues encore des tâches qui sont dans les tâches non? Faudrait pas en profiter pour tout faire, pour une bonne fois pour toutes, ne plus rien avoir à faire sur l'application, parce que ça fait plusieurs fois qu'en démarrant une phase, je demande à faire tous les points qui sont ouverts Et il y en a toujours qui sont mis de côté."

## Acceptance

1. **Cancel.** An MCP `notifications/cancelled` during a PDF export stops the LibreOffice and ONLYOFFICE child processes (the whole process group on Unix, the job object or tree on Windows) and leaves no partial PDF; Word is asked to close the document, and if it cannot be interrupted the reply says so. Measure the time from cancel to reply before and after.
2. **Heap trim.** Show with figures whether `malloc_zone_pressure_relief` (`memory.rs:74-84`) frees anything on macOS 27; if not, replace it with a call that does (for example per-zone relief), or remove it and its callers as dead code. Linux `malloc_trim` stays.
3. Tests: a cancel test with a slow fake converter, the existing PDF binaries kept. Spec updated; no new MCP message without a pitfall ID.

Out of scope — New MCP tools or parameters (WP-186, WP-189).
