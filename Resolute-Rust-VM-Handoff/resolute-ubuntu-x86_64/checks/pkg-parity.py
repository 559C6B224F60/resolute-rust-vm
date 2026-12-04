"""Compare Rust operations with distro binaries; takes dpkg, stock DSO, Rust DSO paths."""
import os
from pathlib import Path
import random
import subprocess
import sys
import tempfile
BASE=Path(__file__).resolve().parents[1]
reference=os.environ.get("REFERENCE_DPKG","dpkg")
dispatcher,stock,rust=map(lambda s:Path(s).resolve(),sys.argv[1:])
versions=[row.split("\t")[1] for row in (BASE/"checks/base-packages.tsv").read_text().splitlines()[1:]]
versions+=["","0","0:0","1","1-0","0:0001-00000","1~rc1","1~~","1.0+git","1:2:3-4","2-1~1","1"+("9"*128),"2147483647:1"]
ops=["lt","le","eq","ne","ge","gt","lt-nl","le-nl","gt-nl","ge-nl","<<",">>","=",">=","<="]
def result(cmd):
    p=subprocess.run(cmd,capture_output=True);return (p.returncode,p.stdout,p.stderr)
rng=random.Random(42)
pairs=[(s,rng.choice(versions)) for s in versions]+[(s,s) for s in versions]+[("",s) for s in versions[-13:]]+[(s,"") for s in versions[-13:]]
count=0
for a,b in pairs:
    for op in ops:
        args=["--compare-versions",a,op,b]
        r=result([dispatcher,*args]); want=result([reference,*args])
        assert r==want,(args,r,want)
        count+=1
print(f"PASS {count} version comparisons: status and both output streams matched.")
for v in versions:
    if v:
        args=["--validate-version",v]
        assert result([dispatcher,*args])==result([reference,*args])
with tempfile.TemporaryDirectory() as temp:
    d=Path(temp);probe=d/"probe"
    subprocess.run(["rustc","--edition","2021",BASE/"checks/debconf-probe.rs","-o",probe],check=True)
    def probe_result(lib,data,redirect):
        protocol=d/"protocol";childstdout=d/"childstdout"
        script='exec 3>"$3" 5>"$4"; unset DEBCONF_REDIR; exec "$1" "$2"' if redirect else 'exec 3>&-; DEBCONF_REDIR=1; export DEBCONF_REDIR; exec "$1" "$2"'
        for f in (protocol,childstdout): f.unlink(missing_ok=True)
        p=subprocess.run(["sh","-c",script,"probe",probe,lib,protocol,childstdout],input=data,capture_output=True)
        return p.returncode,p.stdout,p.stderr,protocol.read_bytes() if redirect else b""
    for sample in (b"0 ok\n30  back\n0\n10\tno template\n0 bye\n", b"0 "+b"a"*2045+b"\n0 text\n0 test\n0\n0\n",
                   b"0 \xff\n  1 a\n\n10 \t x\n0 z", b"20 one\n0\n0\t\t\n0 two words\n0 three\n"):
        for mode in (False,True):
            r=probe_result(rust,sample,mode); want=probe_result(stock,sample,mode)
            assert r==want and r[0]==0,(r,want)
    print("PASS 8 debconf sessions: stock and Rust command bytes, reply data, return codes and fd 3 routing matched.")
