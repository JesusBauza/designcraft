# INDD-CORPUS verification

- Date: 2026-12-28
- Host: macOS 27.3.1 (26C91), Apple M1 arm64
- Task: test infrastructure, pin real INDD/IDML corpus + open-count metric + baseline. No
  compatibility fix attempted; no product/Rust source changed.
- Deliverables: `docs/corpus/indd-idml/{manifest.json,measure.py,README.md,baseline.md}`;
  binaries fetched into gitignored `corpus/indd-idml/files/` (14 files, 14,648,418 bytes).

## Commands run (verifier)

| Command | Result |
|---|---|
| `cargo build -p designcraft-cli` | exit 0, 1m 12s, no compiler warnings in build output |
| `./target/debug/designcraft-cli --version` | `designcraft-cli 0.23.0` |
| `python3 -I docs/corpus/indd-idml/measure.py fetch` | exit 0: 0 fetched (0 bytes), 14 skipped, 0 failed; no `.part` files |
| `python3 -I docs/corpus/indd-idml/measure.py measure --json` (twice) | exit 0 both; `cmp` byte-identical |
| `python3 -I docs/corpus/indd-idml/measure.py measure` | exit 0; 14/14 `OK` rows, summary and pairs match baseline |
| `rg -n "/Users\|/Volumes\|/private/var\|/var/folders\|bauza" docs/corpus/indd-idml` | no matches |
| `git check-ignore -v corpus/indd-idml/files/...` | ignored by `.gitignore:5:/corpus` |
| `git status --short --untracked-files=all docs/corpus corpus` | only the 4 untracked docs deliverables; `corpus` ignored |
| `python3 -I docs/corpus/indd-idml/measure.py --help` / `measure --help` | exit 0 both |
| `python3 -I docs/corpus/indd-idml/measure.py measure --cli does-not-exist-cli --root .` | exit 1, path-free error with build hint |
| `cargo xtask layers` | `OK: 21 crates, no layering violations.` |
| `cargo xtask ci` | not run: docs/script/corpus-only change, no crate/source edits; known pre-existing unrelated engine `free_transform` failure |

## Baseline numbers (fresh JSON matches `baseline.md` exactly)

- Pass rate: **14/14 (100.0%)**; INDD **8/8**; IDML **6/6**; open errors: **none**.
- Per file (pages/spreads/stories/items/parent_items/warnings):
  - simpleidml-bloc-notes INDD and IDML: 2/2/4/5/0/0 (both)
  - wordpress-wp-reasons INDD: 1/1/13/53/0/0; IDML: 1/1/11/52/0/0
  - pennstate-academic-style-1 INDD: 6/4/9/16/8/1; IDML: 6/4/9/16/8/2
  - woodwing-easycatalog INDD and IDML: 1/1/4/21/0/0 (both)
  - verkeorg-innoboksi INDD and IDML: 2/2/2/14/0/0 (both)
  - smartwrite-bookist INDD and IDML: 2/2/1/2/0/0 (both)
  - openpreserve-neddy-flyer INDD: 1/1/32/52/0/8
  - xmp-toolkit-bluesquare INDD: 1/1/0/1/0/5
- Warnings total 16 across 4 files (counts only in baseline).
- Paired INDD−IDML deltas: wordpress `spreads 0, stories +2, items +1`; other 5 pairs `0/0/0`.
- Rebuilding the CLI changed no count; baseline required no update.

## Review

Reviewer PASS (no blocker/major; minor: sanitizer covers repo/corpus paths not arbitrary CLI
echoed paths — README wording narrowed by Commander; latent manifest field-validation gaps
not fixed; info: standard OS CA-bundle TLS fallback `/etc/ssl/cert.pem` etc. judged acceptable
because this Python 3.14 build has no default CA bundle). Reproducibility: two `--json` runs
byte-identical, also from a different cwd; baseline table, pair table, warning summaries and
environment verified against fresh CLI output.

## Scope / working tree

`git status` shows only `docs/corpus/indd-idml/` as new untracked deliverables (plus
pre-existing unrelated session changes); no commit/push/tracker write; no compatibility fix.

## INDD-CORPUS-RISKS follow-up (2026-12-28)

Attended residual risks in `docs/corpus/indd-idml/measure.py` and `README.md` only
(baseline/manifest/metric unchanged):

- Sanitization: absolute POSIX roots (incl. spaces), generic absolute tokens, Windows
  drive paths (`\` or `/`) and `file://` URIs redact to `<absolute-path>`; trailing
  sentence period, URLs, relative paths (`./a/b`, `../a/b`, `a/b`) and prose unchanged;
  fetch failure messages sanitized; absolute `--cli` shown by basename.
- Manifest validation: kebab-case `source_id`; non-empty strings for `source_path`,
  `licence`, `licence_evidence`; optional string `notes`; https URLs with valid
  non-whitespace hostname for `source_url`/`download_url`; positive non-bool `size`;
  duplicate `(source_id, format)` rejected.
- Help/README document relative `--corpus-dir`/`--cli` resolving against cwd plus
  validation and redaction guarantees.

Reviewer cycle 1 PASS with one sanitizer regex minor; fixed then cycle 2 PASS (no
blocker/major/minor; info only: known-root POSIX redaction may absorb trailing prose after
a path in synthetic error text — cosmetic, no leak). Verifier final: `cargo build -p
designcraft-cli` up-to-date exit 0 (18.9s, 0.23.0); fetch 14 skipped exit 0; `measure
--json` twice byte-identical exit 0; 14/14 (100.0%), INDD 8/8, IDML 6/6, no errors, all
14 rows/6 pairs match `baseline.md` (untouched); text 14 OK; fake CLI `/Users/alice/
secret.docx` -> `<absolute-path>`, `./a/b` unchanged, `file:///Users/...` ->
`<absolute-path>`; path scan clean; `--help` OK; `cargo xtask layers` OK (21 crates);
`cargo xtask ci` not run (docs/script-only, no crate changes, known pre-existing
unrelated engine free_transform failure). Only 4 untracked deliverables; corpus ignored;
no pycache/.part; no commit.

Accepted residuals: structural counts only (no visual/layout/round-trip fidelity); OS
CA-bundle TLS fallback (`/etc/ssl/cert.pem` etc.) for this Python 3.14 build; working
tree uncommitted/tracker left to operator.
