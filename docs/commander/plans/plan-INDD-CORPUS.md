# Plan INDD-CORPUS

- Date: 2026-12-28
- Environment: macOS 27.3.1 (26C91), Apple M1 arm64; `designcraft-cli 0.23.0`
- Type: test infrastructure; **no compatibility/product fix in this task**
- Budget: estimate $0.70, cap $2.00 (budget agent: WARN, monthly projected 86.8%)
- Status: in progress

## Goal

Pin a real-file corpus of InDesign `.indd` and `.idml` documents with recorded
provenance and SHA-256 hashes, and measure DesignCraft's open result (success/failure,
spreads, stories, items) so later compatibility work is evidence-based.

## Intake / observable result

A manifest, fetch/measure script and baseline report exist; running the script over
the pinned files prints per-file open success/failure and spreads/stories/items counts,
plus overall pass rate and open errors. No product behaviour changes.

## Reconnaissance (explore)

- Synthetic fixtures only today: hand-written IDML XML in `crates/idml/src/tests.rs:60`,
  zipped by `fixture()` at `:202` with builders at `:246`, `:258`, `:3694`; engine IDML
  tests at `crates/engine/src/tests/idml.rs:202`; override-pair tests in
  `crates/idml/src/tests/override_pairs.rs`.
- INDD path: `file.open` (`crates/engine/src/cmd/file/registry.rs:31-33`) routes
  `.indd/.indt` via `ReadContent::Interchange` (`crates/engine/src/cmd/file/open.rs:141-142`)
  to `open_idml_file` (`:169-172`) → `import_interchange`
  (`crates/engine/src/cmd/interchange.rs:815`) → `craft_indd::convert` at `:821-836`
  (indd-utils converts to IDML in memory). `file.openIdml` is at `:22-28`; result is
  `{index, documentFonts, warnings, warningItems, ...}` at `:870`.
- Counts headlessly: `document.inspect` (`crates/engine/src/cmd/inspect.rs:11`) returns
  `pageCount` (`:107`), `spreads: [{index, pages, items}]` (`:77-95`), `stories`
  (`:96-105`), group children recursively in `items[].children` (`:68`). No other stats
  command exists.
- CLI: `designcraft-cli run --in FILE --cmd document.inspect` (`apps/designcraft-cli/src/args.rs:224-233`,
  `src/commands.rs:248-250,271-274`); using `--cmd file.open={"path":...}` prints the
  open result (with `warnings`) as JSON line 1, then `document.inspect` as line 2.
  Prebuilt `target/debug/designcraft-cli` exists (0.23.0); smoke opens on WordPress
  INDD+IDML, SimpleIDML INDD+IDML, Neddy 3.0 big-endian and BlueSquare 4.0 big-endian
  succeeded in ~1-2 s each with stable counts.
- Corpus conventions: `/corpus` is gitignored (`.gitignore:5`); `cargo xtask corpus`
  says test corpora are git-ignored and never committed (`xtask/src/main.rs:332-347`);
  no tracked `scripts/` or `tools/` root dir; automation lives in `xtask/` or `docs/`.
  AGENTS rule 24 requires provenance for fixtures; rule 26 for dependency licences.
- Gaps referenced: `docs/gaps.md:43-55` gap 2 (INDD real-file corpus),
  `:57-75` gap 3 (IDML real-file corpus); `docs/file-format-parity.md:39,41,61,135-138`.

## Deliverables

Tracked (docs/scripts only; no crate source touched):

- `docs/corpus/indd-idml/manifest.json` — pinned entries (8 INDD + 6 IDML, 6 paired
  sources + 2 legacy unpaired INDD, 8 sources), each with local relative `path`,
  `format`, `source_id`, `size`, `sha256`, `licence`, `licence_evidence`, pinned
  `source_url`, `source_path`, `download_url`, notes. Top-level note explains why
  binary files are not committed (gitignored `/corpus` + never-commit convention;
  third-party binaries fetched on demand and sha256-verified).
- `docs/corpus/indd-idml/measure.py` — stdlib-only Python, works with `python3 -I`.
  Subcommands `fetch` (download to `corpus/indd-idml/files/`, verify size+sha256,
  skip correct existing, atomic `.part` replace) and `measure` (verify pinned files,
  open each through `designcraft-cli` in isolation, report status/pages/spreads/
  stories/items/warnings count; overall + per-format pass rate; paired INDD-vs-IDML
  count deltas; deterministic `--json`). Repo root derived from `__file__`, optional
  `--root`, `--corpus-dir`, `--cli`; runtime absolute paths never printed; pass
  relative path to CLI from repo cwd.
- `docs/corpus/indd-idml/README.md` — what/how/why, licence + provenance, metric
  definitions, reproduction commands, relation to gaps 2/3.
- `docs/corpus/indd-idml/baseline.md` — baseline report: environment (macOS 27.3.1
  (26C91), Apple M1 arm64, CLI 0.23.0, git revision), corpus summary, method/metric
  definitions, per-file results table, pass rate overall/per format, open errors
  (none or exact path-free messages), warnings summary, paired fidelity deltas,
  limitations (structure counts only; no visual parity; IDML pairing caveat; binaries
  not committed), no-fixes statement.

Local only (gitignored, not committed): `corpus/indd-idml/files/**` (pinned downloads).

Session files: `docs/commander/state.md`, `docs/commander/budget.json`,
`docs/commander/verification/indd-corpus.md`, this plan.

## Selected corpus (from indd-utils openly licensed manifests; re-verify sha256 on fetch)

Paired sources (INDD + IDML):

1. `Starou/SimpleIDML` @ `f72114d4` — BSD-3-Clause; `magazineA-bloc-notes.indd` (1,966,080 B) + `.idml` (49,511 B).
2. `WordPress/WP-Reasons` @ `7f5410ee` — CC0-1.0; `InDesignFiles/WordPress.indd` (1,130,496 B) + `.idml` (72,122 B).
3. Zenodo 15800294 (Penn State academic style 1) — CC0-1.0; INDD (2,490,368 B) + IDML (201,251 B).
4. `WoodWing/elvis-easycatalog-integration` @ `77a8af67` — MIT; `template/full-page-easycatalog.indd` (4,120,576 B) + `.idml` (55,053 B).
5. `verkeorg/Innoboksi` @ `a4b7f361` — CC-BY-SA-4.0; `english/indesign/Sticker/sticker_96x184.indd` (778,240 B) + `.idml` (56,935 B).
6. `zandercpzed/smartwrite-bookist` @ `14e3c526` — MIT; `_templates/template miolo.indd` (1,400,832 B) + `.idml` (65,962 B).

Unpaired legacy INDD:

7. `openpreserve/format-corpus` @ `0bd37b0d` — CC0-1.0; `Neddy_Flyer_HeatherRyan.indd` (1,503,232 B, InDesign 3.0 big-endian).
8. `adobe/XMP-Toolkit-SDK` @ `7093513b` — BSD-3-Clause; `samples/testfiles/BlueSquare.indd` (757,760 B, InDesign 4.0 big-endian).

Exact URL/size/sha256/licence metadata source: indd-utils
`tools/corpus-manifest.json` (sources 1-7) and `tests/fixtures/manifest.json`
(source 8) in the cargo git checkout; values verified by SHA-256 on download.

## Tasks

- **T1 general (high)**: create manifest, script, README; fetch corpus into
  `corpus/indd-idml/`; smoke-run `measure`; draft `baseline.md` from actual output.
  No product/crate edits. Output: files list, commands, per-file counts, pass rate.
- **T2 reviewer (max)**: adversarial check of manifest/script/report: reproducibility
  (same counts/pass rate on two runs), no machine-specific paths in tracked files or
  outputs, checksum/fetch integrity, licence/provenance present, metric defensible,
  no product changes. Return findings by severity + PASS/FAIL.
- **T3 verifier (medium)**: build `designcraft-cli` if stale, run script twice,
  confirm baseline numbers match report, run `cargo xtask layers`, check git status
  scoped to expected paths. Return commands + outputs summary.
- **Close (Commander)**: review `git diff`/new files, update state/budget/verification,
  final report with Result/Changes/Verification/Risks/Cost.

## Constraints / acceptance

- No compatibility fix; no crate/source edits; no commits, pushes or tracker writes.
- ≥5 INDD and ≥5 IDML from varied sources; currently 8 + 6 from 8 sources.
- Metric reproducible and free of machine-specific paths (`/Users`, `/Volumes`,
  temp dirs) in tracked files and printed JSON.
- Baseline report shows pass rate and any open errors; metrics defined explicitly.
- Budget cap $2.00; reviewer max 2 cycles then escalate.
