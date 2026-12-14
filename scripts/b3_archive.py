#!/usr/bin/env python3
"""Check an existing B3 evidence ZIP against the originals without extraction."""
import argparse
import hashlib
import json
from pathlib import Path, PurePosixPath
import stat
from zipfile import ZipFile

if __package__:
    from .b3_oracle import checked_file, require, sha, verify_sums
else:
    from b3_oracle import checked_file, require, sha, verify_sums


def inspect(root, archive, count, digest, prefix=""):
    root = root.resolve(strict=True)
    require(sha(archive) == digest, "archive digest differs from reference")
    paths = set(verify_sums(root))
    require(len(paths) == count, "unexpected manifest count")
    entries = {}
    total = 0
    with ZipFile(archive) as source:
        for member in source.infolist():
            name = member.filename
            if member.is_dir():
                continue
            if prefix:
                require(name.startswith(prefix + "/"), "unexpected archive root")
                name = name[len(prefix) + 1:]
            path = PurePosixPath(name)
            require(name and name != "." and not path.is_absolute() and ".." not in path.parts
                    and "\\" not in name and str(path) == name, "noncanonical member name")
            require(name not in entries, "duplicate member")
            require(stat.S_IFMT(member.external_attr >> 16) in (0, stat.S_IFREG),
                    "unexpected member type")
            original = checked_file(root, name)
            require(original != archive.resolve() and original == root / name,
                    "archive input alias")
            require(member.file_size == original.stat().st_size, f"size mismatch {name}")
            with source.open(member) as data:
                observed = hashlib.file_digest(data, "sha256").hexdigest()
            require(observed == sha(original), f"content mismatch {name}")
            entries[name] = observed
            total += member.file_size
    require(entries, "empty archive")
    require(sha(archive) == digest, "archive changed during comparison")
    return dict(schema="aegis.b3-archive-review/v1", archive_sha256=digest,
                manifest_files=len(paths), compared_files=len(entries), compared_bytes=total,
                members=entries, manifest_only=sorted(paths - entries.keys()),
                archive_only=sorted(entries.keys() - paths),
                scope="CRC and byte identity of included files. Review omissions and provenance separately.")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("campaign", type=Path)
    parser.add_argument("archive", type=Path)
    parser.add_argument("--expected-count", type=int, required=True)
    parser.add_argument("--archive-sha256", required=True)
    parser.add_argument("--prefix", default="", help="Exact enclosing ZIP directory, if any")
    args = parser.parse_args()
    result = inspect(args.campaign, args.archive, args.expected_count, args.archive_sha256, args.prefix)
    print(json.dumps(result, indent=2))


if __name__ == "__main__":
    main()
