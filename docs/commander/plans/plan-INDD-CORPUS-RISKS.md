# Plan INDD-CORPUS-RISKS

- Date: 2026-12-28
- Environment: macOS 27.3.1 (26C91), Apple M1 arm64
- Type: test infrastructure follow-up; **no compatibility/product fix**
- Budget: estimate $0.25, cap $0.60 (budget check pending)
- Status: in progress

## Goal

Attend the residual risks from INDD-CORPUS without changing the measured baseline:

1. **Error-path sanitization gap** (`measure.py`): only repo root/corpus paths were rewritten;
   arbitrary absolute paths echoed by a failing CLI (e.g. `/Users/alice/…`), an absolute
   user-supplied `--cli` display, and fetch failure messages could leak machine paths.
   Fix: redact absolute POSIX/Windows path tokens (`<absolute-path>`) in every printed error /
   fetch failure, show an absolute `--cli` by basename, sanitize fetch results; update README.
2. **Manifest validation gaps** (`measure.py`): don't type/URL-check `source_id`, `source_url`,
   `source_path`, `licence`, `licence_evidence`; accept `bool` as `size`; accept duplicate
   `(source_id, format)` silently (`build_pairs` keeps last). Fix validation: kebab-case
   `source_id`, non-empty strings for metadata, https URLs with host for `source_url` and
   `download_url`, positive int (not bool) `size`, optional string `notes`, reject duplicate
   `(source_id, format)`; document validation in README.
3. **Relative `--corpus-dir`/`--cli` info**: document that relative values resolve against the
   current directory (in `--help` and README).
4. **Accepted / operator-owned residuals** (documented, not changed): structural counts only
   (no visual/layout/round-trip metric); standard OS CA-bundle fallback (`/etc/ssl/cert.pem`
   etc., judged acceptable by reviewer); uncommitted working tree/commit left to operator.

## Files to change

- `docs/corpus/indd-idml/measure.py` (validation + sanitization + help text)
- `docs/corpus/indd-idml/README.md` (accurate guarantees, validation, relative path note)
- Session: `docs/commander/state.md`, `docs/commander/budget.json`,
  `docs/commander/verification/indd-corpus.md` (append risks verification), this plan.
- Baseline numbers must be unchanged; `baseline.md` needs no metric change (re-verify matching).

## Tasks

- **T1 general (high)**: implement fixes in `measure.py` + `README.md`; add no product/Rust
  changes. Verify: fetch idempotent; `measure --json` twice byte-identical and matching
  `baseline.md`; fake CLI emitting `/Users/alice/secret.docx`, `/Volumes/...`, `C:\\Users\\...`
  is redacted to `<absolute-path>` in error output; absolute missing `--cli` shows basename;
  invalid manifest copies in temp (duplicate `(source_id, format)`, bool size, http source_url,
  empty licence) rejected with exit 1; path scan clean.
- **T2 reviewer (max)**: confirm both minors closed, no regressions, reproducibility and
  path-free outputs, scope clean; PASS/FAIL with findings.
- **T3 verifier (medium)**: run fetch, measure text + `--json` twice and compare with
  `baseline.md`; run sanitization/validation checks; `cargo xtask layers`; git status; report.
- **Close**: review diff, update state/budget/verification, final report.

## Acceptance

- Scenario from reviewer minor 1 (CLI stderr with `/Users/alice/secret.docx`) no longer emits
  the absolute path; absolute `--cli` and fetch failures are path-free.
- Manifest validation rejects all listed malformed cases (duplicate `(source_id, format)`,
  bool size, non-https URLs, empty required strings).
- Baseline remains 14/14 (100.0%), INDD 8/8, IDML 6/6, no open errors; `--json` deterministic.
- No product/Rust changes, no compatibility fix, no commit.
