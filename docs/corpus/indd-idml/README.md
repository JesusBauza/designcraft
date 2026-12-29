# Real INDD/IDML corpus

This directory holds the tracked half of DesignCraft's real-file InDesign corpus: a manifest of
openly licensed `.indd` and `.idml` documents, a fetch/measure script, and a baseline report of
what DesignCraft currently opens. The binary documents are not stored in the repository.

## Purpose

It addresses the two open file-format gaps in [gaps.md](../../gaps.md):

- Gap 2 (`gaps.md:43-55`): INDD opening is not measured on real files. `.indd` and `.indt` open
  through [storytold/indd-utils](https://github.com/storytold/indd-utils), which converts them to
  IDML in memory for the IDML importer, but DesignCraft's own tests use synthetic bytes only.
- Gap 3 (`gaps.md:57-75`): IDML round-trip and real InDesign-authored IDML are not measured on
  real documents.

The file-format parity document records the same gaps and scoring dependency: see
[file-format-parity.md](../../file-format-parity.md) at lines 39, 41, 61 and 135-138. A measured
corpus is a prerequisite for replacing the "unmeasured" status of INDD and IDML; this directory
supplies the corpus, the metric and the baseline, and makes **no compatibility fix**.

## Why the files are not committed

- `/corpus` is git-ignored (`.gitignore:5`), and `cargo xtask corpus` states that test corpora
  live under `corpus/` and are never committed.
- The files are third-party InDesign documents. They are fetched on demand into the git-ignored
  `corpus/indd-idml/files/` directory and verified against the exact byte size and SHA-256 in
  `manifest.json`.
- AGENTS rule 24 requires fixture provenance: every entry records its source, pinned URL or
  record, original source path, licence, licence evidence, size and SHA-256.

## Corpus composition

14 files from 8 openly licensed sources:

- **8 INDD** and **6 IDML** files.
- **6 paired sources** (one INDD and one IDML each): `simpleidml-bloc-notes`,
  `wordpress-wp-reasons`, `pennstate-academic-style-1`, `woodwing-easycatalog`,
  `verkeorg-innoboksi`, `smartwrite-bookist`.
- **2 legacy unpaired INDD** files: `openpreserve-neddy-flyer` (InDesign 3.0, big-endian) and
  `xmp-toolkit-bluesquare` (InDesign 4.0, big-endian).
- Licences: BSD-3-Clause (SimpleIDML, Adobe XMP-Toolkit-SDK), CC0-1.0 (WordPress WP-Reasons,
  Penn State Zenodo record, openpreserve format-corpus), MIT (WoodWing elvis-easycatalog-integration,
  smartwrite-bookist), CC-BY-SA-4.0 (verkeorg/Innoboksi). The WordPress source's CC0 evidence notes
  that the WordPress logo and trademark are excluded.

Paths in `manifest.json` are relative to the corpus directory (`files/<source>/<file>`). The
manifest order is deterministic and is the order used by reports and JSON output.

Loading validates the manifest: required fields must have the right types; `id` and `source_id`
are unique kebab-case strings (`source_id` may repeat only with a different format); `format` is
`indd` or `idml`; `path` is a unique clean relative path; `source_url` and `download_url` are
HTTPS URLs with a host; `size` is a positive integer (not a boolean); `sha256` is 64 lowercase hex
characters; `source_path`, `licence` and `licence_evidence` are non-empty strings; optional
`notes` is a string; and each `(source_id, format)` pair may appear only once.

## Commands

Run from the repository root:

```sh
python3 -I docs/corpus/indd-idml/measure.py fetch
python3 -I docs/corpus/indd-idml/measure.py measure
python3 -I docs/corpus/indd-idml/measure.py measure --json
```

- `fetch` downloads missing files with HTTPS (`urllib`, 120 s timeout) to a temporary `.part`
  file, checks the manifest size and SHA-256, replaces the target atomically, and skips files
  already present and correct. It exits 1 if any file fails.
- `measure` first verifies every manifest file exists and matches its size and SHA-256, refusing
  to run when files are missing or mismatched (run `fetch`). It then opens each file sequentially
  with:
  `designcraft-cli run --cmd 'file.open={"path":"<path>"}' --cmd document.inspect`
  from the repository root, with a 180 s timeout per file.
- `--json` prints only deterministic JSON:
  `{passed, total, by_format: {indd: {passed, total}, idml: {...}}, results: [...], pairs: [...]}`.
  Results keep manifest order; pairs are ordered by first manifest appearance. No timestamps or
  elapsed times are emitted.
- Optional flags: `--root DIR` (default: repository root derived from the script's location),
  `--corpus-dir DIR` (default `<root>/corpus/indd-idml`), and `--cli PATH` (default
  `<root>/target/debug/designcraft-cli`; build it with `cargo build -p designcraft-cli`).
  Relative `--corpus-dir` and `--cli` values resolve against the current directory.
- The script uses only the Python 3 standard library and works under `python3 -I`. Paths are
  passed to the CLI relative to the repository root. Repository/corpus paths in error text are
  rewritten to relative form and absolute POSIX/Windows path tokens (including Windows drive
  paths with either slash and `file://` URIs, and paths containing spaces under known roots) are
  replaced by `<absolute-path>`, so a successful run's output contains no machine paths and a
  failing CLI's echoed paths are scrubbed; an absolute `--cli` is shown by basename, and fetch
  failure messages are sanitized too.

## Metric

Metrics are **structural counts** reported by DesignCraft's `document.inspect` command after
`file.open` (for INDD, after indd-utils converts the file to IDML in memory for the IDML
importer). They are not a measure of visual fidelity, layout geometry, composition or text
content.

| Field | Definition |
|---|---|
| `pages` | `pageCount` in the inspect result |
| `spreads` | number of entries in `spreads` |
| `stories` | number of entries in `stories` |
| `items` | recursive count of every item in each spread's `items` list: each item plus its nested `children` recursively; parent-page items are excluded |
| `parent_items` | sum of the `items` counts on the inspect result's `parents` array |
| `warnings` | number of entries in the open result's `warnings` array |

A file passes when `designcraft-cli` exits 0 and stdout contains exactly two JSON objects (the
open result and the inspect result). A non-zero exit or unparseable output records an error with
path-free stderr text (capped at 600 characters), and the run continues with the remaining files.

Paired-source comparison reports INDD, IDML and delta (`INDD - IDML`) for spreads, stories and
items. **Caveat from indd-utils: an INDD file and the sibling IDML file of the same source may
not come from the same InDesign save.** Differences between an INDD and its paired IDML
therefore need not be importer defects.

## Adding or replacing files

1. Pick an openly licensed source with a pinned commit or record URL.
2. Download it manually or add a `download_url` (direct HTTPS URL, not an archive) to
   `manifest.json`. Choose a unique kebab-case `id`, a clean relative `path` under `files/`, and
   set `format`, `source_id`, `size`, `sha256`, `licence`, `licence_evidence`, `source_url`,
   `source_path`, and optional `notes`.
3. Run `python3 -I docs/corpus/indd-idml/measure.py fetch` to verify the URL, size and hash.
4. Run `measure` (and `measure --json` twice to confirm determinism), then update `baseline.md`
   from the actual output.
5. Never commit the downloaded binaries.

## Limitations

- Only structural counts are measured: no visual, rendering, text-composition or IDML
  export/re-import round-trip measure yet.
- Parent-page items are excluded from `items` and reported separately as `parent_items`.
- The two legacy big-endian files are unpaired; no IDML comparison exists for them.
- Paired INDD and IDML files may be different saves.
- Corpus files are not committed; `measure` requires `fetch` first.
- Nothing here fixes or changes compatibility behaviour.
