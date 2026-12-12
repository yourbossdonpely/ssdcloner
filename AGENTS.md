# AGENTS.md — standing rules for any agent working in this repo

1. **100x first, always.** Nothing is built without going through the
   100x system. Invoke the vendored skill (`/100x-solo` in this repo;
   CLI at `tools/100x-engineer-skill/`, installed on this machine).
   Solo mode: this chat's model builds and judges itself in writing.
   Full workflow: `guide/10-100x-workflow.md`. This rule is also
   notarized in `README.md` ("Development rule — 100x first, always").
2. **Design language:** `theme-design/` — read its README first for any
   UI work. Frosted-glass iOS/macOS system; no web dropdowns, no
   visible scrollbars, no bracketed label text, buttons bold+centered.
3. **Test-first + prove it:** red test before logic, full suites green,
   screenshot-QA every UI change, CLI smoke for engine changes.
4. **Safety invariants** live in `verify/ledger.tsv` — they must hold
   (`100x verify status`) before any release.
5. **Log everything** in `guide/08-project-log.md`; keep `README.md`
   status tables honest (never mark a stub as done).
6. Dev tooling (100x, verify ledger) is **never** shipped inside the
   installers — bundles contain only `app/` output.
