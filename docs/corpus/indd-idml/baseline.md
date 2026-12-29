# INDD/IDML corpus baseline

> Generated: 2026-12-28. No compatibility fix attempted; this records what the current
> DesignCraft CLI reports on the corpus.

## Environment

- OS / CPU: macOS 27.3.1 (26C91), Apple M1 arm64
- CLI: `designcraft-cli 0.23.0` (`target/debug/designcraft-cli`)
- Commit: `aa3b8c146` with an uncommitted working tree
- Python: 3.14.0 (`python3 -I`)

## Method

Corpus files are fetched on demand into the git-ignored `corpus/indd-idml/` directory from
`manifest.json` and verified by size and SHA-256. Each file is then opened sequentially:

```sh
designcraft-cli run --cmd 'file.open={"path":"<path>"}' --cmd 'document.inspect'
```

Metrics are structural counts from the `document.inspect` result (not visual fidelity):

- `pages`: `pageCount`
- `spreads`: number of entries in `spreads`
- `stories`: number of entries in `stories`
- `items`: recursive count of each spread's `items`, counting each item and nested `children`;
  parent-page items are excluded
- `parent_items`: sum of `items` counts on `parents`
- `warnings`: number of entries in the open result's `warnings`

A file passes when the CLI exits 0 and stdout contains exactly two JSON objects (open result,
then inspect result). Paired-source delta is `INDD - IDML`.

Reproduction from the repository root:

```sh
python3 -I docs/corpus/indd-idml/measure.py fetch
python3 -I docs/corpus/indd-idml/measure.py measure
python3 -I docs/corpus/indd-idml/measure.py measure --json
```

## Corpus summary

- 14 files: 8 INDD, 6 IDML
- 8 sources: 6 paired sources (INDD + IDML) and 2 legacy unpaired big-endian INDD files
  (`openpreserve-neddy-flyer`, InDesign 3.0; `xmp-toolkit-bluesquare`, InDesign 4.0)
- Licences: BSD-3-Clause, CC0-1.0, MIT, CC-BY-SA-4.0 (see `manifest.json` for per-file evidence)
- Files are not committed; third-party binaries are fetched on demand and hash-verified.

## Per-file results

| Path | Format | Source | Status | Pages | Spreads | Stories | Items | Parent items | Warnings |
|---|---|---|---|---:|---:|---:|---:|---:|---:|
| `files/simpleidml-bloc-notes/magazineA-bloc-notes.indd` | INDD | simpleidml-bloc-notes | ok | 2 | 2 | 4 | 5 | 0 | 0 |
| `files/simpleidml-bloc-notes/magazineA-bloc-notes.idml` | IDML | simpleidml-bloc-notes | ok | 2 | 2 | 4 | 5 | 0 | 0 |
| `files/wordpress-wp-reasons/WordPress.indd` | INDD | wordpress-wp-reasons | ok | 1 | 1 | 13 | 53 | 0 | 0 |
| `files/wordpress-wp-reasons/WordPress.idml` | IDML | wordpress-wp-reasons | ok | 1 | 1 | 11 | 52 | 0 | 0 |
| `files/pennstate-academic-style-1/academic-style-1.indd` | INDD | pennstate-academic-style-1 | ok | 6 | 4 | 9 | 16 | 8 | 1 |
| `files/pennstate-academic-style-1/academic-style-1.idml` | IDML | pennstate-academic-style-1 | ok | 6 | 4 | 9 | 16 | 8 | 2 |
| `files/woodwing-easycatalog/full-page-easycatalog.indd` | INDD | woodwing-easycatalog | ok | 1 | 1 | 4 | 21 | 0 | 0 |
| `files/woodwing-easycatalog/full-page-easycatalog.idml` | IDML | woodwing-easycatalog | ok | 1 | 1 | 4 | 21 | 0 | 0 |
| `files/verkeorg-innoboksi/sticker_96x184.indd` | INDD | verkeorg-innoboksi | ok | 2 | 2 | 2 | 14 | 0 | 0 |
| `files/verkeorg-innoboksi/sticker_96x184.idml` | IDML | verkeorg-innoboksi | ok | 2 | 2 | 2 | 14 | 0 | 0 |
| `files/smartwrite-bookist/template-miolo.indd` | INDD | smartwrite-bookist | ok | 2 | 2 | 1 | 2 | 0 | 0 |
| `files/smartwrite-bookist/template-miolo.idml` | IDML | smartwrite-bookist | ok | 2 | 2 | 1 | 2 | 0 | 0 |
| `files/openpreserve-neddy-flyer/Neddy_Flyer_HeatherRyan.indd` | INDD | openpreserve-neddy-flyer | ok | 1 | 1 | 32 | 52 | 0 | 8 |
| `files/xmp-toolkit-bluesquare/BlueSquare.indd` | INDD | xmp-toolkit-bluesquare | ok | 1 | 1 | 0 | 1 | 0 | 5 |

## Pass rate

- Overall: **14/14 (100.0%)**
- INDD: **8/8 (100.0%)**
- IDML: **6/6 (100.0%)**

## Open errors

None.

## Warnings summary

Counts are in the table above. Only four files report warnings; warning texts are not reproduced
because the Penn State IDML warnings contain author-local absolute paths embedded in the
document's hyperlink destinations.

- `pennstate-academic-style-1.indd` (1): unknown text orientation warning (written as
  horizontal).
- `pennstate-academic-style-1.idml` (2): hyperlink destination warnings (text includes
  author-local paths).
- `openpreserve-neddy-flyer.indd` (8): 6 corrupt graphic layer database chunks left out, 1
  unknown document preferences block, 1 unknown section page-number style.
- `xmp-toolkit-bluesquare.indd` (5): 4 unknown text-frame object style settings, 1 unknown
  document preferences block.

All other files have 0 warnings.

## Paired fidelity (structural counts)

Delta is `INDD - IDML`.

| Source | INDD spreads/stories/items | IDML spreads/stories/items | Delta spreads/stories/items |
|---|---|---|---|
| simpleidml-bloc-notes | 2 / 4 / 5 | 2 / 4 / 5 | 0 / 0 / 0 |
| wordpress-wp-reasons | 1 / 13 / 53 | 1 / 11 / 52 | 0 / +2 / +1 |
| pennstate-academic-style-1 | 4 / 9 / 16 | 4 / 9 / 16 | 0 / 0 / 0 |
| woodwing-easycatalog | 1 / 4 / 21 | 1 / 4 / 21 | 0 / 0 / 0 |
| verkeorg-innoboksi | 2 / 2 / 14 | 2 / 2 / 14 | 0 / 0 / 0 |
| smartwrite-bookist | 2 / 1 / 2 | 2 / 1 / 2 | 0 / 0 / 0 |

## Limitations

- Structural counts only: no visual, rendering, layout or text-composition comparison, and no
  IDML export → reopen round-trip measurement.
- Parent-page items are excluded from `items` and reported separately in `parent_items`.
- An INDD and its sibling IDML may come from different InDesign saves (indd-utils caveat), so the
  WordPress deltas need not be importer defects.
- The two legacy big-endian files are unpaired.
- Corpus files are not committed and must be fetched into the git-ignored `corpus/` directory.

No compatibility fix attempted.
