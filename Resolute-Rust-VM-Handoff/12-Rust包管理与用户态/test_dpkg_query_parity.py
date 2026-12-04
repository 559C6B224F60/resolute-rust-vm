"""Extended differential parity test for resolute-dpkg-query vs Ubuntu dpkg-query 1.23.7ubuntu1."""
import argparse
import os
from pathlib import Path
import subprocess
import tempfile

HERE = Path(__file__).resolve().parent
BUNDLE = HERE.parent
ENV = {**os.environ, "LC_ALL": "C", "LANGUAGE": "", "RESOLUTE_STRICT_RUST": "1"}
FORMAT = r"${binary:Package}\t${Version}\n"


def run(binary, directory, query):
    result = subprocess.run(
        [binary, "--admindir", directory, *query],
        check=False, capture_output=True, env=ENV, timeout=10,
    )
    return result.returncode, result.stdout, result.stderr


def require(test, expected, actual):
    if actual != expected:
        raise ValueError(f"{test}:\n  expected: {expected!r}\n  actual:   {actual!r}")


def package(name, state, arch="", version="", multiarch="no", extra=""):
    fields = [
        ("Package", name), ("Status", state), ("Architecture", arch),
        ("Version", version), ("Multi-Arch", multiarch),
        ("Maintainer", "Test <test@example.invalid>"),
        ("Section", "utils"),
        ("Priority", "optional"),
        ("Description", "fixture package\n Second line"),
    ]
    out = "".join(f"{k}: {v}\n" for k, v in fields if v) + extra + "\n"
    return out.encode()


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--candidate", type=Path, required=True)
    args = parser.parse_args()
    candidate = args.candidate.resolve()

    with tempfile.TemporaryDirectory(prefix="resolute-dq-ext-") as td:
        scratch = Path(td)
        deb = BUNDLE / "05-验收输入/dpkg_1.23.7ubuntu1_amd64.deb"
        ref = scratch / "ref"
        subprocess.run(["dpkg-deb", "-x", deb, ref], check=True, env=ENV)
        oracle = ref / "usr/bin/dpkg-query"

        admin = scratch / "admin"
        (admin / "info").mkdir(parents=True)
        (admin / "info/format").write_text("1\n")
        (admin / "status").write_bytes(b"".join([
            package("zeta", "install ok installed", "amd64", "0:9"),
            package("alpha", "install ok installed", "amd64", "0002:4.1-1", "same"),
            package("alpha", "install ok installed", "i386", "2:4.1-1", "same"),
            package("alpha", "hold ok installed", "arm64", "1", "same"),
            package("bravo", "deinstall ok config-files", "amd64", "0.6"),
            package("charlie", "purge ok not-installed", "amd64", "1"),
            package("echo", "install ok installed", "all", "1:1.7-3", "foreign"),
            package("foreign", "install ok installed", "arm64", "2"),
        ]))
        (admin / "info/zeta.list").write_text("/usr\n/usr/bin\n/usr/bin/zeta\n")
        (admin / "info/echo.list").write_text("/usr\n/usr/share/echo.txt\n")
        (admin / "info/alpha:amd64.list").write_text("/usr/lib/x86_64-linux-gnu/libalpha.so\n")
        (admin / "info/alpha:i386.list").write_text("/usr/lib/i386-linux-gnu/libalpha.so\n")
        (admin / "info/alpha:arm64.list").write_text("/usr/lib/aarch64-linux-gnu/libalpha.so\n")
        (admin / "info/foreign.list").write_text("/usr/bin/foreign\n")

        cases = [
            ["-W"],
            ["-W", "alpha"],
            ["-W", "alpha:amd64"],
            ["-W", "a*"],
            ["-W", "*o"],
            ["-W", "-f", r"${Package;-10}|${Version;10}|${db:Status-Abbrev}\n"],
            ["-W", "-f", r"${db:Status-Want}:${db:Status-Status}:${db:Status-Eflag}:${Section}\n", "bravo", "alpha:arm64"],
            ["-W", "-f", r"${Description}\n", "zeta"],
            ["-W", "missing"],
            ["-s", "zeta"],
            ["-s", "zeta", "echo"],
            ["-s", "charlie"],
            ["-L", "zeta"],
            ["-L", "alpha:amd64"],
            ["-L", "missing"],
            ["-S", "/usr/bin/zeta"],
            ["-S", "libalpha.so"],
            ["-S", "/usr"],
            ["-S", "nonexistent-path"],
        ]

        for c in cases:
            exp = run(oracle, admin, c)
            got = run(candidate, admin, c)
            if c[0] == "-S":
                require(f"case {c}", (exp[0], sorted(exp[1].splitlines()), exp[2]), (got[0], sorted(got[1].splitlines()), got[2]))
            else:
                require(f"case {c}", exp, got)

        # Also check -W on full v0.7 88-package database
        v07 = scratch / "v07"
        v07.mkdir()
        (v07 / "status").write_bytes((BUNDLE / "08-dpkg查询/fixtures/v07.status").read_bytes())
        for c in [["-W"], ["-W", "-f", r"${Package}\t${Version}\t${Architecture}\t${db:Status-Abbrev}\n"]]:
            exp = run(oracle, v07, c)
            got = run(candidate, v07, c)
            require(f"v07 {c}", exp, got)

        print(f"PASS extended dpkg-query parity: {len(cases) + 2} exact stdout/stderr/exit-code checks")


if __name__ == "__main__":
    main()
