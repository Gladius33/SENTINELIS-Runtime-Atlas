"""Defense-in-depth marker guard; not a secret scanner."""
from pathlib import Path
import re
from brand_boundary import strip_approved_brand
import subprocess
root=Path(__file__).resolve().parents[1]
markers=["ops"+"graph","ops"+"core","senti"+"nelis","entitle"+"ment","protected_"+"payloads","BEGIN "+"PRIVATE KEY"]
pattern=re.compile("|".join(re.escape(x) for x in markers),re.I)
paths=subprocess.check_output(["git","ls-files","-z"],cwd=root).decode().split("\0")
for rel in filter(None,paths):
    path=root/rel
    if not path.is_file() or path.is_symlink():raise SystemExit(f"unexpected tracked path: {rel}")
    if path.stat().st_size>1024*1024:raise SystemExit(f"oversize: {rel}")
    try:content=path.read_text(encoding="utf-8")
    except UnicodeError:raise SystemExit(f"unreviewed binary: {rel}")
    if pattern.search(rel) or pattern.search(strip_approved_brand(content)):raise SystemExit(f"restricted marker: {rel}")
print("boundary marker scan passed; manual review required")
