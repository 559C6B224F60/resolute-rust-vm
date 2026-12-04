"""Compare the Rust candidate with the bundled Ubuntu amd64 dpkg-query."""
import argparse
import hashlib
import os
from pathlib import Path
import subprocess
import tempfile
from zipfile import ZipFile

HERE = Path(__file__).resolve().parent
BUNDLE = HERE.parent
STATUS_SHA = "c9f3c87a4e4823e3f9f088236fa0e83a4e00ffc85935874cb4229fdabed44588"
ENV = {**os.environ, "LC_ALL": "C", "LANGUAGE": ""}
FORMAT = r"${binary:Package}\t${Version}\n"
INVENTORY_FORMAT = r"${Package}\t${Version}\t${Architecture}\n"


def run(binary, directory, query):
    result = subprocess.run(
        [binary, "--admindir", directory, *query],
        check=False, capture_output=True, env=ENV, timeout=5,
    )
    return result.returncode, result.stdout, result.stderr


def require(test, expected, actual):
    if actual != expected:
        raise ValueError(f"{test}: expected {expected!r}, got {actual!r}")


def package(name, state, arch="", version="", multiarch="no"):
    fields = [
        ("Package", name), ("Status", state), ("Architecture", arch),
        ("Version", version), ("Multi-Arch", multiarch),
        ("Maintainer", "Test <test@example.invalid>"), ("Description", "fixture"),
    ]
    return "".join(f"{key}: {value}\n" for key, value in fields if value).encode() + b" \xff\n\n"


def missing(*names):
    return b"".join(b"dpkg-query: no packages found matching " + name + b"\n" for name in names)


def validate(oracle, candidate, scratch):
    admin = scratch / os.fsdecode(b"snapshot\xff")
    admin.mkdir()
    status = admin / "status"
    status.write_bytes(b"".join([
        package("zeta", "install ok installed", "amd64", "0:9"),
        package("alpha", "install ok installed", "amd64", "0002:4.1-1", "same"),
        package("alpha", "install ok installed", "i386", "2:4.1-1", "same"),
        package("alpha", "hold ok installed", "arm64", "1", "same"),
        package("bravo", "deinstall ok config-files", "amd64", "0.6"),
        package("charlie", "purge ok not-installed", "amd64", "1"),
        package("delta", "install reinstreq unpacked", "amd64", "1.2"),
        package("echo", "install ok installed", "all", "1:1.7-3", "foreign"),
        package("foreign", "install ok installed", "arm64", "2"),
        package("unknown", "purge ok not-installed"),
        package("selected", "install ok not-installed", "arm64", "5", "same"),
        package("deferred", "hold ok not-installed", "amd64", "6"),
    ]))
    alpha = b"alpha:amd64\t2:4.1-1\nalpha:arm64\t1\nalpha:i386\t2:4.1-1\n"
    full = alpha + b"bravo\t0.6\ndelta\t1.2\necho\t1:1.7-3\nforeign:arm64\t2\nzeta\t9\n"
    cases = [
        (["-W"], (0, full, b"")),
        (["--show", "--showformat=" + FORMAT], (0, full, b"")),
        (["-W", "-f", FORMAT, "alpha"], (0, alpha, b"")),
        (["-W", "-f" + FORMAT, "alpha:amd64"], (0, alpha.splitlines(keepends=True)[0], b"")),
        (["-W", "alpha:i386"], (0, b"alpha:i386\t2:4.1-1\n", b"")),
        (["-W", "alpha:all"], (1, b"", missing(b"alpha:all"))),
        (["-W", "alpha:native"], (1, b"", missing(b"alpha:native"))),
        (["-W", "echo:amd64"], (1, b"", missing(b"echo:amd64"))),
        (["-W", "echo:all"], (0, b"echo\t1:1.7-3\n", b"")),
        (["-W", "other"], (1, b"", missing(b"other"))),
        (["-W", "bravo"], (0, b"bravo\t0.6\n", b"")),
        (["-W", "charlie"], (0, b"charlie\t\n", b"")),
        (["-W", "--", "charlie:amd64"], (0, b"charlie\t\n", b"")),
        (["-W", "selected"], (0, b"selected:arm64\t5\n", b"")),
        (["-W", "deferred:amd64"], (0, b"deferred\t6\n", b"")),
        (["-W", "unknown"], (0, b"unknown\t\n", b"")),
        (["-W", "unknown:amd64"], (1, b"", missing(b"unknown:amd64"))),
        (["-W", "delta", "foreign"], (0, b"delta\t1.2\nforeign:arm64\t2\n", b"")),
        (["-W", "zeta", "alpha", "zeta", "alpha:amd64", "missing"],
         (1, alpha + b"zeta\t9\n", missing(b"missing"))),
        (["-W", "zeta", "missing", "missing", "Alpha:amd64"],
         (1, b"zeta\t9\n", missing(b"missing", b"missing", b"Alpha:amd64"))),
        (["-W", "-f", INVENTORY_FORMAT, "alpha"],
         (0, b"alpha\t2:4.1-1\tamd64\nalpha\t1\tarm64\nalpha\t2:4.1-1\ti386\n", b"")),
        (["-W", "--showformat=" + INVENTORY_FORMAT, "selected", "unknown", "charlie"],
         (0, b"charlie\t\tamd64\nselected\t5\tarm64\nunknown\t\t\n", b"")),
        (["-W", "-f", r"A\t${PACKAGE}:${VERSION}:${ArchitecturE}\r\n", "echo"],
         (0, b"A\techo:1:1.7-3:all\r\n", b"")),
        (["-W", "-f", r"${architecture}/${binary:package}", "alpha:arm64"],
         (0, b"arm64/alpha:arm64", b"")),
        (["-W", "-f", r"\\${Package}", "bravo"], (0, b"\\bravo", b"")),
        (["-W", "-f", "cost=$5", "bravo", "zeta"], (0, b"cost=$5cost=$5", b"")),
        (["-W", "-f", os.fsdecode(b"\xff:${Package}"), "zeta"], (0, b"\xff:zeta", b"")),
        (["-W", "-f", "${Version}", "-f", "${Package}", "bravo"], (0, b"bravo", b"")),
        (["-W", "zeta", "--show"], (1, b"zeta\t9\n", missing(b"--show"))),
        (["-W", "zeta", "--", "zeta"], (1, b"zeta\t9\n", missing(b"--"))),
    ]
    for args, expected in cases:
        require(f"Ubuntu {args}", expected, run(oracle, admin, args))
        if candidate is not None:
            require(f"Rust {args}", expected, run(candidate, admin, args))

    v07 = scratch / "v07"
    v07.mkdir()
    original = (HERE / "fixtures/v07.status").read_bytes()
    require("v0.7 status SHA-256", STATUS_SHA, hashlib.sha256(original).hexdigest())
    (v07 / "status").write_bytes(original)
    code, output, errors = result = run(oracle, v07, ["-W"])
    require("Ubuntu v0.7 database", (0, b"", 88), (code, errors, len(output.splitlines())))
    with ZipFile(BUNDLE / "Resolute-Rust-VM-0.7.zip") as archive:
        manifest_rows = archive.read("checks/installed-packages.tsv").splitlines()[1:]
        inventory = {
            package: (version, architecture) for package, version, architecture in
            (line.split(b"\t") for line in manifest_rows)
        }
    names = set()
    for line in output.splitlines():
        qualified, version = line.split(b"\t")
        record_name, _, architecture = qualified.partition(b":")
        expected_version, expected_arch = inventory[record_name]
        require(f"Ubuntu version for {record_name!r}", expected_version, version)
        if architecture:
            require(f"Ubuntu architecture for {record_name!r}", expected_arch, architecture)
        names.add(record_name)
    require("Ubuntu query matches release package inventory", set(inventory), names)
    if candidate is not None:
        require("Rust v0.7 database", result, run(candidate, v07, ["-W"]))
    for binary in (oracle, candidate):
        if binary is not None:
            code, output, errors = run(binary, v07, ["-W", "-f", INVENTORY_FORMAT])
            require("v0.7 package/version/architecture inventory",
                    (0, sorted(manifest_rows), b""), (code, sorted(output.splitlines()), errors))

    status.write_bytes(package("plain", "install ok installed", "amd64"))
    for binary in (oracle, candidate):
        if binary is not None:
            code, output, _ = run(binary, admin, ["-W"])
            require("missing mandatory Version field", (2, b""), (code, output))

    status.write_bytes(package("zeta", "install ok installed", "amd64", "1"))
    updates = admin / "updates"
    updates.mkdir()
    (updates / "0000").write_bytes(package("zeta", "install ok installed", "amd64", "2"))
    require("journal changes official result", (0, b"zeta\t2\n", b""), run(oracle, admin, ["-W"]))
    if candidate is not None:
        code, output, _ = run(candidate, admin, ["-W"])
        require("Rust refuses unmerged journal", (2, b""), (code, output))
        (updates / "0000").unlink()
        for args in (["-W", "*"], ["-W", "-f", "${Description}"]):
            code, output, _ = run(candidate, admin, args)
            require("Rust refuses unsupported CLI", (2, b""), (code, output))

    mode = "Ubuntu reference and Rust candidate" if candidate is not None else "Ubuntu reference only"
    print(f"{mode}: {len(cases)} exact standard-output/error/exit-code cases, v0.7's 88 rows and error paths")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--candidate", type=Path)
    args = parser.parse_args()
    candidate = args.candidate.resolve() if args.candidate else None
    with tempfile.TemporaryDirectory(prefix="resolute-dpkg-query-") as directory:
        scratch = Path(directory)
        deb = BUNDLE / "05-验收输入/dpkg_1.23.7ubuntu1_amd64.deb"
        require(
            "Ubuntu oracle .deb SHA-256",
            "6e0ee5877c0d27b0d8fbe36387035e8f03074eed055112595ab2e85ac8b5711e",
            hashlib.sha256(deb.read_bytes()).hexdigest(),
        )
        identity = subprocess.check_output(["dpkg-deb", "-f", deb, "Package", "Version", "Architecture"], env=ENV)
        require("Ubuntu comparison package", b"Package: dpkg\nVersion: 1.23.7ubuntu1\nArchitecture: amd64\n", identity)
        root = scratch / "reference"
        subprocess.run(["dpkg-deb", "-x", deb, root], check=True, env=ENV)
        validate(root / "usr/bin/dpkg-query", candidate, scratch)


if __name__ == "__main__":
    main()
