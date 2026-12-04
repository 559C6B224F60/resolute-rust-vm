"""Compare common control queries for release fixtures against distro dpkg-deb."""
from pathlib import Path
import hashlib
import subprocess
import sys
import os
binary,directory=map(lambda v:Path(v).resolve(),sys.argv[1:])
manifest=Path(__file__).with_name("archive-inputs.txt")
count=0
for line in manifest.read_text().splitlines():
    if line.startswith("#") or not line.strip(): continue
    name,version,filename,expected,*_=line.split()
    pkg=directory/filename
    assert hashlib.sha256(pkg.read_bytes()).hexdigest()==expected
    for fields in [[],["Package"],["Depends"],["Version","Multi-Arch","Description","Package"],
                   ["X-No-Such-Field"],["Installed-size","Maintainer"],["description"],["Version","Version"]]:
        cmd=["-f",pkg,*fields]
        results=[subprocess.run([program,*cmd],capture_output=True) for program in [os.environ.get("REFERENCE_DPKG_DEB","dpkg-deb"),binary]]
        a,b=results
        assert (a.returncode,a.stdout,a.stderr)==(b.returncode,b.stdout,b.stderr),(name,fields,b.stderr)
        count+=1
print(f"PASS {count} control queries on pinned Ubuntu archives (stdout, stderr and exit status).")
