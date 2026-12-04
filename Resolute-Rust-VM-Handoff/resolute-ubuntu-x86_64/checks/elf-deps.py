"""Report DT_NEEDED closure for selected programs in an extracted Resolute amd64 root."""
from pathlib import Path
from functools import cache
import re
import subprocess
import sys
root=Path(sys.argv[1]).resolve()
lib=root/"usr/lib/x86_64-linux-gnu"
@cache
def needed(file):
    output=subprocess.check_output(["readelf","-Wd",file],text=True)
    return re.findall(r"\(NEEDED\).*?\[(.*?)\]",output)

print("entry\ttransitive_needed_count\tDT_NEEDED_closure")
for entry in ("usr/local/sbin/vm-init","usr/local/bin/yash3","usr/bin/apt-get","usr/bin/dpkg",
              "usr/lib/resolute/dpkg.distrib","usr/bin/dpkg-query","usr/bin/dpkg-deb",
              "usr/lib/resolute/dpkg-deb.distrib","usr/sbin/update-passwd"):
    stack=needed(root/entry).copy()
    seen=set()
    while stack:
        soname=stack.pop()
        if soname in seen: continue
        seen.add(soname)
        target=(lib/soname).resolve(strict=True)
        if not target.is_relative_to(root): raise ValueError(f"Library outside extracted root: {target}")
        stack.extend(needed(target))
    print(f"/{entry}\t{len(seen)}\t{','.join(sorted(seen))}")
