# 10 — 100x Engineer workflow (adopted for SSD Cloner)

Skill vendored (MIT, © Dead Internet Studios) at `.opencode/skills/100x/`
from https://github.com/DeadInternetStudios/100x-engineer-skill
(`LICENSE.upstream` included). The full upstream repo is also vendored
at `tools/100x-engineer-skill/` and the `100x` CLI is installed from it
on this machine (owner-requested setup, see below). We run it in
**solo mode**: this chat's model builds and judges its own work in
writing (challenges in `.100x/solo/`), with screenshot proof and these
gates. Owner/project rules (repo flow, TDD, .md logging) take
precedence over skill defaults.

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

## Full setup on this machine (2026-12-12, owner request)

- **Entire upstream repo vendored** at `tools/100x-engineer-skill/`
  (815 files, ~13 MB, MIT; `.git/` excluded — a plain vendored copy,
  not a git submodule, pinned to the upstream clone taken that day).
  It is part of this project and committed. The earlier
  `.opencode/skills/100x/` copy remains the OpenCode-discoverable skill.
- **CLI installed from the vendored copy**: `scripts/install.sh --force`
  (Git Bash) repointed all links/junctions from the old npm-global copy
  to `tools/100x-engineer-skill/`; `100x install --also all` also linked
  Claude Code/Amp/Replit/Antigravity skill folders. Windows junctions +
  `.cmd` launchers are used (no Developer Mode/admin needed).
- **Doctor: 0 fail, 1 warn, 25 ok.** Node v22.23.4, 100x 0.1.8,
  Playwright + Chromium already present via `~/.100x`. The single
  warning is "no judge chosen" — resolved by owner decision to run
  **solo mode** (the model in this chat builds and self-judges; see
  `.opencode/skills/100x-solo/`). Solo mode is set in the run
  (`100x run set mode solo`, lineup recorded); a fresh clone of this
  repo re-enables it with that one command.
- **Project initialized**: `100x init` created `.100x/` (git-ignored);
  `project.md` filled and `100x prompt check` passes; `100x validate`
  passes on the vendored skills; run facts set (title/moment/
  mustNotBreak/runCmd/url).
- **Verified-property ledger** (`verify/ledger.tsv`, in git): 3 sampled
  properties — clone-resize-invariant, clone-smart-zero-safety,
  image-roundtrip-integrity — all **hold**; each was proven able to fail
  via hand-seeded defects (Windows mutate path unavailable; red runs in
  `verify/red/`, transparently noted by the tool itself).
- **Solo challenges**: plan/build/properties challenges written and
  passing (`100x solo check`: 3 of 3 owed challenges pass).
- Fresh-machine setup from this repo alone:
  `npm install -g ./tools/100x-engineer-skill` (or Git Bash:
  `cd tools/100x-engineer-skill && ./scripts/install.sh`), then
  `100x doctor`, `100x init`, `100x run set mode solo`.
- **v1.0.3 multi-OS release completed** (run 48993213331, success):
  all six assets attached (NSIS/MSI/DMG/deb/AppImage/rpm). Installers
  verified to contain no 100x code (bundle inputs are app/ only).
