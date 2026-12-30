#!/usr/bin/env python3
"""Scan an exported app container for synthetic sentinel values (spec 003).

Usage: python3 scripts/trust_scan.py <directory> <sentinels-file>

Applies the same rules as the trust lab's `scan` module: each sentinel is
searched for in every regular file's bytes as UTF-8 and as UTF-16 in both byte
orders, and in file and directory names, without following symbolic links.
A finding names the path, the sentinel's line number and the encoding, never
the surrounding bytes. Exits 1 if anything is found, 2 on a usage error.
"""

import argparse
import os
from pathlib import Path
import sys


def parse_sentinels(text: str) -> list:
    lines = (line.strip() for line in text.splitlines())
    return [line for line in lines if line and not line.startswith("#")]


def patterns(sentinel: str) -> list:
    return [
        ("UTF-8", sentinel.encode("utf-8")),
        ("UTF-16LE", sentinel.encode("utf-16-le")),
        ("UTF-16BE", sentinel.encode("utf-16-be")),
    ]


def scan(root: Path, sentinels: list) -> list:
    """Returns (path, sentinel index, encoding) for every match."""
    if not root.is_dir() or root.is_symlink():
        raise NotADirectoryError(root)
    findings = []
    encoded = [patterns(sentinel) for sentinel in sentinels]
    for directory, dirs, files in os.walk(root, followlinks=False):
        dirs.sort()
        for name in sorted(dirs + files):
            path = Path(directory, name)
            for index, sentinel in enumerate(sentinels):
                if sentinel in name:
                    findings.append((path, index, "file name"))
            if name not in files or path.is_symlink() or not path.is_file():
                continue
            data = path.read_bytes()
            for index, variants in enumerate(encoded):
                for encoding, pattern in variants:
                    if pattern in data:
                        findings.append((path, index, encoding))
    return findings


def count_files(root: Path) -> int:
    """The regular files `scan` reads, so a report shows it read something."""
    return sum(1 for directory, _, files in os.walk(root, followlinks=False)
               for name in files
               if not Path(directory, name).is_symlink() and Path(directory, name).is_file())


def main(argv=None) -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("directory", type=Path)
    parser.add_argument("sentinels", type=Path)
    args = parser.parse_args(argv)
    sentinels = parse_sentinels(args.sentinels.read_text(encoding="utf-8"))
    if not sentinels:
        parser.error("the sentinels file lists no values")
    try:
        findings = scan(args.directory, sentinels)
    except NotADirectoryError:
        parser.error(f"not a directory: {args.directory}")
    for path, index, encoding in findings:
        print(f"{path.relative_to(args.directory)}: sentinel {index + 1} ({encoding})")
    print(f"Scanned {count_files(args.directory)} file(s) in {args.directory}: "
          f"{len(findings)} match(es) for {len(sentinels)} sentinel(s).")
    return 1 if findings else 0


if __name__ == "__main__":
    sys.exit(main())
