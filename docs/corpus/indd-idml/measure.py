#!/usr/bin/env python3
"""Fetch and measure the real INDD/IDML corpus.

The corpus consists of openly licensed InDesign documents listed in
``manifest.json`` next to this script. The binaries are not committed: they
are downloaded on demand into the git-ignored ``corpus/indd-idml/`` directory
and verified against the size and SHA-256 recorded in the manifest.

Metrics are *structural counts* reported by DesignCraft's ``document.inspect``
command after opening a file with ``file.open`` (which converts INDD to IDML
through indd-utils and then runs the IDML importer). They are not a measure of
visual fidelity, layout, composition or text content:

  pages         value of ``pageCount`` in the inspect result
  spreads       number of entries in ``spreads``
  stories       number of entries in ``stories``
  items         recursive count of every item in each spread's ``items`` list,
                counting each item plus its nested ``children`` recursively;
                parent-page items are excluded from this count
  parent_items  sum of ``items`` counts on the inspect result's ``parents``
  warnings      number of entries in the open result's ``warnings`` array

An IDML file and the INDD file of the same source may not come from the same
save: the paired files are independent artifacts from the source project
(indd-utils records this caveat), so differences between them need not be
importer defects.

Subcommands:
  fetch    download missing files and verify size + SHA-256
  measure  open each file with designcraft-cli and report the counts

Only the Python 3 standard library is used; the script works under
``python3 -I``. Output is deterministic: no timestamps or elapsed times.
"""

import argparse
import hashlib
import json
import os
import re
import ssl
import subprocess
import sys
import urllib.error
import urllib.parse
import urllib.request
from pathlib import Path, PurePosixPath

HERE = Path(__file__).resolve()
DEFAULT_ROOT = HERE.parents[3]
MANIFEST_NAME = "manifest.json"
TIMEOUT_DOWNLOAD = 120
TIMEOUT_OPEN = 180
ERROR_CAP = 600
VALID_FORMATS = ("indd", "idml")

MANIFEST_HINT = "python3 -I docs/corpus/indd-idml/measure.py"


def fail(message):
    print("error: " + message, file=sys.stderr)


def resolve_root(value):
    root = Path(value) if value else DEFAULT_ROOT
    return root.resolve()


def resolve_corpus_dir(root, value):
    if value:
        path = Path(value)
        if not path.is_absolute():
            path = Path.cwd() / path
        return path.resolve()
    return (root / "corpus" / "indd-idml").resolve()


def resolve_cli(root, value):
    if value:
        path = Path(value)
        if not path.is_absolute():
            path = Path.cwd() / path
            display = value
        else:
            display = path.name
        return path.resolve(), display
    path = (root / "target" / "debug" / "designcraft-cli").resolve()
    return path, "target/debug/designcraft-cli"


def valid_https_url(url):
    """Return True if *url* is an https URL with a non-empty valid host."""
    if not isinstance(url, str) or not url.startswith("https://"):
        return False
    if any(ch.isspace() or ord(ch) < 0x20 or ord(ch) == 0x7F for ch in url):
        return False
    try:
        parts = urllib.parse.urlsplit(url)
    except ValueError:
        return False
    host = parts.hostname
    if parts.scheme != "https" or not host:
        return False
    label = r"[A-Za-z0-9](?:[A-Za-z0-9-]*[A-Za-z0-9])?"
    return re.fullmatch(label + r"(?:\." + label + r")*", host) is not None


def validate_rel_path(path):
    """Return an error string if *path* is not a safe relative POSIX path."""
    if not isinstance(path, str) or not path:
        return "empty path"
    if "\\" in path:
        return "path contains a backslash"
    if path.startswith("/"):
        return "path is absolute"
    if re.match(r"^[A-Za-z]:", path):
        return "path is absolute"
    parts = PurePosixPath(path).parts
    if not parts or PurePosixPath(path).as_posix() != path:
        return "path is not normalized"
    for part in parts:
        if part in ("", ".", ".."):
            return "path contains '..' or '.'"
        if part.startswith("."):
            return "path has a hidden-leading component"
    return None


def load_manifest():
    manifest_path = HERE.parent / MANIFEST_NAME
    try:
        with open(manifest_path, "r", encoding="utf-8") as handle:
            manifest = json.load(handle)
    except OSError:
        fail("cannot read manifest " + MANIFEST_NAME + " next to the script")
        return None
    except ValueError as exc:
        fail("manifest is not valid JSON: " + str(exc))
        return None
    if not isinstance(manifest, dict):
        fail("manifest root must be an object")
        return None
    if manifest.get("version") != 1:
        fail("manifest version must be 1")
        return None
    files = manifest.get("files")
    if not isinstance(files, list) or not files:
        fail("manifest has no files array")
        return None
    seen_ids = set()
    seen_paths = set()
    seen_source_formats = {}
    counts = {"indd": 0, "idml": 0}
    for index, entry in enumerate(files):
        label = "manifest entry " + str(index)
        if not isinstance(entry, dict):
            fail(label + " is not an object")
            return None
        for key in (
            "id",
            "path",
            "format",
            "source_id",
            "size",
            "sha256",
            "licence",
            "licence_evidence",
            "source_url",
            "source_path",
            "download_url",
        ):
            if key not in entry:
                fail(label + " is missing field " + key)
                return None
        entry_id = entry["id"]
        if not isinstance(entry_id, str) or not re.fullmatch(r"[a-z0-9]+(?:-[a-z0-9]+)*", entry_id):
            fail(label + " has an invalid id")
            return None
        if entry_id in seen_ids:
            fail("duplicate manifest id: " + entry_id)
            return None
        seen_ids.add(entry_id)
        path_error = validate_rel_path(entry["path"])
        if path_error:
            fail("invalid path for " + entry_id + ": " + path_error)
            return None
        if entry["path"] in seen_paths:
            fail("duplicate manifest path: " + entry["path"])
            return None
        seen_paths.add(entry["path"])
        if entry["format"] not in VALID_FORMATS:
            fail("invalid format for " + entry_id + ": " + str(entry["format"]))
            return None
        source_id = entry["source_id"]
        if not isinstance(source_id, str) or not re.fullmatch(
            r"[a-z0-9]+(?:-[a-z0-9]+)*", source_id
        ):
            fail("invalid source_id for " + entry_id)
            return None
        for key in ("source_path", "licence", "licence_evidence"):
            if not isinstance(entry[key], str) or not entry[key].strip():
                fail("invalid " + key + " for " + entry_id)
                return None
        if "notes" in entry and not isinstance(entry["notes"], str):
            fail("invalid notes for " + entry_id)
            return None
        if not valid_https_url(entry["source_url"]):
            fail("source_url for " + entry_id + " must be https with a host")
            return None
        if not valid_https_url(entry["download_url"]):
            fail("download_url for " + entry_id + " must be https with a host")
            return None
        size = entry["size"]
        if not isinstance(size, int) or isinstance(size, bool) or size <= 0:
            fail("invalid size for " + entry_id + " (must be a positive integer)")
            return None
        if not isinstance(entry["sha256"], str) or not re.fullmatch(r"[0-9a-f]{64}", entry["sha256"]):
            fail("invalid sha256 for " + entry_id)
            return None
        pair_key = (source_id, entry["format"])
        if pair_key in seen_source_formats:
            fail(
                "duplicate (source_id, format) pair: source_id "
                + source_id
                + ", format "
                + entry["format"]
                + " in "
                + entry_id
                + " conflicts with "
                + seen_source_formats[pair_key]
            )
            return None
        seen_source_formats[pair_key] = entry_id
        counts[entry["format"]] += 1
    return manifest


def sha256_file(path):
    digest = hashlib.sha256()
    with open(path, "rb") as handle:
        while True:
            chunk = handle.read(1024 * 1024)
            if not chunk:
                break
            digest.update(chunk)
    return digest.hexdigest()


def file_matches(path, size, sha256):
    try:
        stat = path.stat()
    except OSError:
        return False
    if not path.is_file() or stat.st_size != size:
        return False
    try:
        return sha256_file(path) == sha256
    except OSError:
        return False


def ssl_contexts():
    """Return SSL contexts to try, falling back to standard OS CA bundles.

    A Python build without its own installed CA file (the default context has
    no readable CA bundle) still works when the operating system provides one.
    """
    contexts = [ssl.create_default_context()]
    default_cafile = ssl.get_default_verify_paths().cafile
    candidates = (
        "/etc/ssl/cert.pem",
        "/etc/pki/tls/certs/ca-bundle.crt",
        "/etc/ssl/certs/ca-certificates.crt",
    )
    for candidate in candidates:
        if candidate == default_cafile or not os.path.isfile(candidate):
            continue
        try:
            contexts.append(ssl.create_default_context(cafile=candidate))
        except (OSError, ssl.SSLError):
            continue
    return contexts


def open_url(url, contexts):
    last_error = None
    for index, context in enumerate(contexts):
        request = urllib.request.Request(
            url, headers={"User-Agent": "designcraft-corpus-fetch/1"}
        )
        try:
            return urllib.request.urlopen(
                request, timeout=TIMEOUT_DOWNLOAD, context=context
            )
        except urllib.error.URLError as exc:
            reason = exc.reason
            cert_error = isinstance(reason, ssl.SSLCertVerificationError) or (
                "CERTIFICATE_VERIFY_FAILED" in str(reason)
            )
            if cert_error and index + 1 < len(contexts):
                last_error = exc
                continue
            raise
    raise last_error


def fetch_entry(corpus_dir, entry, contexts):
    """Return (status, bytes_downloaded, error) where status is fetched/skipped/failed."""
    target = corpus_dir / entry["path"]
    size = entry["size"]
    expected = entry["sha256"]
    if file_matches(target, size, expected):
        return "skipped", 0, None
    url = entry["download_url"]
    part = target.with_name(target.name + ".part")
    try:
        target.parent.mkdir(parents=True, exist_ok=True)
        digest = hashlib.sha256()
        received = 0
        with open_url(url, contexts) as response:
            final_url = response.geturl()
            if not final_url.startswith("https://"):
                raise ValueError("download redirected away from https")
            with open(part, "wb") as handle:
                while True:
                    chunk = response.read(64 * 1024)
                    if not chunk:
                        break
                    received += len(chunk)
                    if received > size:
                        raise ValueError(
                            "download exceeds manifest size " + str(size)
                        )
                    digest.update(chunk)
                    handle.write(chunk)
        if received != size:
            raise ValueError(
                "size mismatch: got "
                + str(received)
                + ", expected "
                + str(size)
            )
        actual = digest.hexdigest()
        if actual != expected:
            raise ValueError("sha256 mismatch: got " + actual)
        os.replace(part, target)
        return "fetched", received, None
    except Exception as exc:  # noqa: BLE001 - report any download failure
        try:
            if part.exists():
                part.unlink()
        except OSError:
            pass
        message = str(exc)
        if not message:
            message = exc.__class__.__name__
        return "failed", 0, message


def cmd_fetch(root, corpus_dir):
    sanitize = make_sanitizer(root, corpus_dir)
    manifest = load_manifest()
    if manifest is None:
        return 1
    fetched = 0
    skipped = 0
    failed = 0
    total_bytes = 0
    contexts = ssl_contexts()
    for entry in manifest["files"]:
        status, received, message = fetch_entry(corpus_dir, entry, contexts)
        if status == "fetched":
            fetched += 1
            total_bytes += received
            print("fetched " + entry["path"] + " (" + str(received) + " B)")
        elif status == "skipped":
            skipped += 1
            print("skipped " + entry["path"])
        else:
            failed += 1
            print("failed " + entry["path"] + ": " + sanitize(message).strip())
    print(
        "summary: "
        + str(fetched)
        + " fetched ("
        + str(total_bytes)
        + " bytes), "
        + str(skipped)
        + " skipped, "
        + str(failed)
        + " failed"
    )
    return 0 if failed == 0 else 1


def relative_display(root, corpus_dir):
    try:
        return corpus_dir.relative_to(root).as_posix()
    except ValueError:
        return corpus_dir.name


def _redact_token(match):
    token = match.group(0)
    stripped = token.rstrip(".")
    return "<absolute-path>" + token[len(stripped):]


FILE_URI_RE = re.compile(r"""\bfile://[^\s"'`<>|,;:()\[\]]*""")
WINDOWS_PATH_RE = re.compile(
    r"""(?<![A-Za-z0-9_])[A-Za-z]:(?:\\|/(?!/))[^\s"'`<>|,;:()\[\]]*"""
)
KNOWN_POSIX_RE = re.compile(
    r"""(?<![A-Za-z0-9_.:/\\])/(?:Users|Volumes|private|var|tmp|home|root|opt|mnt|srv|etc|Applications|Library|System)(?=/|[^A-Za-z0-9_.-]|$)[^"'`<>|,;:()\[\]\r\n\t]*"""
)
ABSOLUTE_PATH_RE = re.compile(
    r"""(?<![A-Za-z0-9_.:/\\])/[^\s"'`<>|,;:()\[\]]+"""
)


def make_sanitizer(root, corpus_dir):
    corpus_rel = relative_display(root, corpus_dir)
    pairs = []
    for candidate in {str(corpus_dir), str(corpus_dir.resolve())}:
        pairs.append((candidate, corpus_rel))
    for candidate in {str(root), str(root.resolve())}:
        pairs.append((candidate + os.sep, ""))
        pairs.append((candidate, "."))
    pairs.sort(key=lambda item: len(item[0]), reverse=True)

    def sanitize(text):
        if not text:
            return ""
        for old, new in pairs:
            if old:
                text = text.replace(old, new)
        text = FILE_URI_RE.sub(_redact_token, text)
        text = WINDOWS_PATH_RE.sub(_redact_token, text)
        text = KNOWN_POSIX_RE.sub(_redact_token, text)
        text = ABSOLUTE_PATH_RE.sub(_redact_token, text)
        return text

    return sanitize


def count_items(items):
    if not isinstance(items, list):
        return 0
    total = 0
    for item in items:
        total += 1
        if isinstance(item, dict):
            total += count_items(item.get("children") or [])
    return total


def count_parent_items(parents):
    if not isinstance(parents, list):
        return 0
    total = 0
    for parent in parents:
        if not isinstance(parent, dict):
            continue
        value = parent.get("items")
        if isinstance(value, list):
            total += len(value)
        elif isinstance(value, bool):
            continue
        elif isinstance(value, int):
            total += value
    return total


def run_measure(cli, root, corpus_dir, entry):
    # Compute the path passed to the CLI relative to root so no absolute path
    # ever appears in the invocation or its output.
    file_path = corpus_dir / entry["path"]
    try:
        rel_open = file_path.relative_to(root).as_posix()
    except ValueError:
        rel_open = Path(os.path.relpath(file_path, root)).as_posix()
    command = [
        str(cli),
        "run",
        "--cmd",
        "file.open=" + json.dumps({"path": rel_open}),
        "--cmd",
        "document.inspect",
    ]
    try:
        proc = subprocess.run(
            command,
            cwd=str(root),
            timeout=TIMEOUT_OPEN,
            capture_output=True,
            text=True,
            encoding="utf-8",
            errors="replace",
        )
    except subprocess.TimeoutExpired:
        return "error", "timed out after " + str(TIMEOUT_OPEN) + "s", rel_open
    except OSError as exc:
        return "error", "failed to run CLI: " + str(exc), rel_open
    stderr = (proc.stderr or "").strip()
    if proc.returncode != 0:
        if stderr:
            return "error", stderr, rel_open
        return "error", "exit status " + str(proc.returncode), rel_open
    # Split on '\n' only: str.splitlines() would also split on Unicode line
    # separators (U+2028) that can appear unescaped inside JSON strings.
    lines = [line for line in (proc.stdout or "").split("\n") if line.strip()]
    if len(lines) != 2:
        if stderr:
            return "error", stderr, rel_open
        return (
            "error",
            "stdout did not contain exactly two JSON objects (got "
            + str(len(lines))
            + " lines)",
            rel_open,
        )
    try:
        open_result = json.loads(lines[0])
        inspect = json.loads(lines[1])
    except ValueError as exc:
        if stderr:
            return "error", stderr, rel_open
        return "error", "invalid JSON on stdout: " + str(exc), rel_open
    if not isinstance(open_result, dict) or not isinstance(inspect, dict):
        return "error", "stdout JSON objects are not objects", rel_open
    try:
        pages = int(inspect["pageCount"])
        spreads_list = inspect["spreads"]
        stories_list = inspect["stories"]
        if not isinstance(spreads_list, list) or not isinstance(stories_list, list):
            raise ValueError("spreads and stories must be arrays")
        items = sum(count_items(spread.get("items") if isinstance(spread, dict) else [])
                    for spread in spreads_list)
        parent_items = count_parent_items(inspect.get("parents", []))
        warnings = len(open_result.get("warnings", []))
    except (KeyError, TypeError, ValueError) as exc:
        if stderr:
            return "error", stderr, rel_open
        return "error", "unexpected inspect result: " + str(exc), rel_open
    return (
        "ok",
        {
            "pages": pages,
            "spreads": len(spreads_list),
            "stories": len(stories_list),
            "items": items,
            "parent_items": parent_items,
            "warnings": warnings,
        },
        rel_open,
    )


def build_pairs(entries, results_by_id):
    order = []
    by_source = {}
    for entry in entries:
        source_id = entry["source_id"]
        if source_id not in by_source:
            order.append(source_id)
            by_source[source_id] = {}
        by_source[source_id][entry["format"]] = entry
    pairs = []
    for source_id in order:
        formats = by_source[source_id]
        if "indd" not in formats or "idml" not in formats:
            continue
        sides = {}
        for fmt in VALID_FORMATS:
            entry = formats[fmt]
            result = results_by_id[entry["id"]]
            if result["status"] != "ok":
                sides[fmt] = None
            else:
                sides[fmt] = {
                    "spreads": result["spreads"],
                    "stories": result["stories"],
                    "items": result["items"],
                }
        indd = sides["indd"]
        idml = sides["idml"]
        delta = None
        if indd is not None and idml is not None:
            delta = {
                "spreads": indd["spreads"] - idml["spreads"],
                "stories": indd["stories"] - idml["stories"],
                "items": indd["items"] - idml["items"],
            }
        pairs.append(
            {
                "source_id": source_id,
                "indd": indd,
                "idml": idml,
                "delta": delta,
            }
        )
    return pairs


def cmd_measure(root, corpus_dir, cli_arg, as_json):
    manifest = load_manifest()
    if manifest is None:
        return 1
    entries = manifest["files"]
    problems = []
    for entry in entries:
        target = corpus_dir / entry["path"]
        if not target.is_file():
            problems.append(entry["path"] + ": missing")
        elif target.stat().st_size != entry["size"]:
            problems.append(entry["path"] + ": size does not match manifest")
        else:
            try:
                if sha256_file(target) != entry["sha256"]:
                    problems.append(entry["path"] + ": sha256 does not match manifest")
            except OSError:
                problems.append(entry["path"] + ": unreadable")
    if problems:
        for problem in problems:
            fail(problem)
        fail("corpus files missing or mismatched; run: " + MANIFEST_HINT + " fetch")
        return 1
    cli, cli_display = resolve_cli(root, cli_arg)
    if not cli.is_file() or not os.access(cli, os.X_OK):
        fail(
            "CLI not found or not executable: "
            + cli_display
            + " (build with: cargo build -p designcraft-cli)"
        )
        return 1
    sanitize = make_sanitizer(root, corpus_dir)
    results = []
    results_by_id = {}
    for entry in entries:
        status, payload, rel_open = run_measure(cli, root, corpus_dir, entry)
        del rel_open
        result = {
            "id": entry["id"],
            "path": entry["path"],
            "format": entry["format"],
            "source_id": entry["source_id"],
        }
        if status == "ok":
            result["status"] = "ok"
            result.update(payload)
        else:
            result["status"] = "error"
            error_text = sanitize(payload).strip()
            if len(error_text) > ERROR_CAP:
                error_text = error_text[:ERROR_CAP]
            result["error"] = error_text
        results.append(result)
        results_by_id[result["id"]] = result
    passed = sum(1 for item in results if item["status"] == "ok")
    total = len(results)
    by_format = {}
    for fmt in VALID_FORMATS:
        fmt_results = [item for item in results if item["format"] == fmt]
        by_format[fmt] = {
            "passed": sum(1 for item in fmt_results if item["status"] == "ok"),
            "total": len(fmt_results),
        }
    pairs = build_pairs(entries, results_by_id)
    if as_json:
        output = {
            "passed": passed,
            "total": total,
            "by_format": by_format,
            "results": results,
            "pairs": pairs,
        }
        print(json.dumps(output, indent=2))
    else:
        for item in results:
            if item["status"] == "ok":
                print(
                    "OK   "
                    + item["format"].upper().ljust(4)
                    + " "
                    + item["path"]
                    + " pages="
                    + str(item["pages"])
                    + " spreads="
                    + str(item["spreads"])
                    + " stories="
                    + str(item["stories"])
                    + " items="
                    + str(item["items"])
                    + " parent_items="
                    + str(item["parent_items"])
                    + " warnings="
                    + str(item["warnings"])
                )
            else:
                print(
                    "FAIL "
                    + item["format"].upper().ljust(4)
                    + " "
                    + item["path"]
                    + " error="
                    + item["error"]
                )
        print("passed " + format_rate(passed, total))
        for fmt in VALID_FORMATS:
            stats = by_format[fmt]
            print(fmt.upper() + " " + format_rate(stats["passed"], stats["total"]))
        for pair in pairs:
            label = pair["source_id"]
            indd = pair["indd"]
            idml = pair["idml"]
            if indd is None or idml is None:
                indd_state = "ok" if indd is not None else "failed"
                idml_state = "ok" if idml is not None else "failed"
                print(
                    "pair " + label + ": incomplete (INDD " + indd_state + ", IDML " + idml_state + ")"
                )
                continue
            delta = pair["delta"]
            indd_text = (
                "spreads=" + str(indd["spreads"])
                + " stories=" + str(indd["stories"])
                + " items=" + str(indd["items"])
            )
            idml_text = (
                "spreads=" + str(idml["spreads"])
                + " stories=" + str(idml["stories"])
                + " items=" + str(idml["items"])
            )
            if all(delta[key] == 0 for key in ("spreads", "stories", "items")):
                print("pair " + label + ": equal (" + indd_text + ")")
            else:
                delta_text = (
                    "spreads=" + str(delta["spreads"])
                    + " stories=" + str(delta["stories"])
                    + " items=" + str(delta["items"])
                )
                print(
                    "pair " + label + ": INDD " + indd_text + " | IDML " + idml_text
                    + " | delta (INDD-IDML) " + delta_text
                )
    return 0 if passed == total else 1


def format_rate(passed, total):
    if total == 0:
        return "0/0"
    percent = 100.0 * passed / total
    return str(passed) + "/" + str(total) + " (" + format(percent, ".1f") + "%)"


def build_parser():
    common = argparse.ArgumentParser(add_help=False)
    common.add_argument(
        "--root",
        default=argparse.SUPPRESS,
        help="repository root (default: derived from this script's location)",
    )
    common.add_argument(
        "--corpus-dir",
        default=argparse.SUPPRESS,
        help="corpus directory (default: <root>/corpus/indd-idml; relative values resolve against the current directory)",
    )
    common.add_argument(
        "--cli",
        default=argparse.SUPPRESS,
        help="designcraft-cli path (default: <root>/target/debug/designcraft-cli; relative values resolve against the current directory)",
    )
    parser = argparse.ArgumentParser(
        description="Fetch and measure the real INDD/IDML corpus.",
        parents=[common],
    )
    subparsers = parser.add_subparsers(dest="command", required=True)
    subparsers.add_parser(
        "fetch",
        parents=[common],
        help="download missing corpus files and verify size and SHA-256",
    )
    measure_parser = subparsers.add_parser(
        "measure",
        parents=[common],
        help="open every corpus file with designcraft-cli and print counts",
    )
    measure_parser.add_argument(
        "--json", action="store_true", help="print only deterministic JSON"
    )
    return parser


def main(argv=None):
    parser = build_parser()
    args = parser.parse_args(argv)
    root = resolve_root(getattr(args, "root", None))
    corpus_dir = resolve_corpus_dir(root, getattr(args, "corpus_dir", None))
    if args.command == "fetch":
        return cmd_fetch(root, corpus_dir)
    return cmd_measure(
        root, corpus_dir, getattr(args, "cli", None), args.json
    )


if __name__ == "__main__":
    sys.exit(main())
