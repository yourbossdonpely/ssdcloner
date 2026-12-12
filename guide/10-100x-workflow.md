# 10 — 100x Engineer workflow (adopted for SSD Cloner)

Skill vendored (MIT, © Dead Internet Studios) at `.opencode/skills/100x/`
from https://github.com/DeadInternetStudios/100x-engineer-skill
(`LICENSE.upstream` included). The upstream `100x` CLI is **not** installed
by agents (upstream trust rule); the owner can install it via the pinned
release in upstream `docs/install.md` whenever they want the full harness.
Until then we follow the skill's stages manually, solo-style: written
judge challenges, screenshot proof, and these gates. Owner/project rules
(repo flow, TDD, .md logging) take precedence over skill defaults.

## Pre-flight (this run: Home/Backup restructure, v1.0.2)

- **Goal**: Home opens on the calendar/activity chart; backup health lives
  in Backup; everything reads as a native macOS/iOS-style GUI.
- **Moment**: "Open it cold — the mirrored pink/blue chart tells the
  backup story in ten seconds, no warning banner shouting at you."
- **Riskiest unknown**: does the single-screen layout still fit with the
  chart first and health banner in Backup at 1440×900?
- **Number phrases**: none.
- **Assumptions**: (1) "calendar stuff" = the 14-day activity chart;
  (2) health guidance moves, it is not deleted; (3) this repo's mainline
  release flow overrides the skill's branch/tag defaults.

## Must-not-break properties (checked every run)

1. Test suites green end-to-end (Vitest + cargo) — and shown able to fail
   (red first) for new logic.
2. No destructive op without typed CLONE + plan validation (UI and Rust).
3. No feature reports success unless bytes/hashes actually verified.
4. Release binary embeds requireAdministrator; NSIS stays perMachine.
5. No visible scrollbar / top bar; Home chart first, health in Backup.
6. Every UI change screenshot-QA'd (Home + touched pages) before release.

## Stage notes (solo judge)

- Polish pass 1 (structure): chart-first Home, health banner in Backup.
  Judge: compare against Little Snitch-style references — pass when the
  chart leads and no health card remains on Home.
- Polish pass 2 (craft): radius/typography/spacing consistency with the
  frosted system; picker GUIs only, no <select>.
- Must-not-break: full test suites + CLI smoke where engines changed.
- Finish: bump, tag, multi-OS CI green, assets verified on the release.
