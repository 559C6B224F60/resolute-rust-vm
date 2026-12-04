#!/usr/bin/env python3
"""Install the Rust APT front ends and trim their retired Ubuntu runtime."""
from collections import defaultdict
import hashlib
import os
from pathlib import Path, PurePosixPath
import re
import shutil
import subprocess
import sys


# Whole packages are eligible only while both package and ELF dependency edges
# stay within this set. The loader, glibc, libgcc_s and NSS are outside this set.
RETIRABLE = {
    'libapt-pkg7.0', 'libstdc++6', 'libssl3t64', 'libseccomp2', 'liblz4-1',
    'libgnutls30t64', 'libgcrypt20', 'libgpg-error0', 'libnettle8t64',
    'libhogweed6t64', 'libtasn1-6', 'libp11-kit0', 'libunistring5', 'libidn2-0',
    'libgmp10', 'libsystemd0', 'libproc2-0', 'libncursesw6', 'libsmartcols1',
    'libudev1', 'openssl-provider-legacy', 'libc-gconv-modules-extra',
}
PROTECTED_ABI = {
    'libc6', 'libc-bin', 'libgcc-s1', 'libzstd1', 'zlib1g', 'liblzma5',
    'libbz2-1.0', 'libtinfo6',
}
REPLACED = {
    'apt': 'Rust APT with OpenPGP and HTTPS support',
    'bash': 'Rust yash3 shell at the Bash command path',
    'diffutils': 'Rust sysbox diff and cmp',
    'findutils': 'Rust sysbox find and xargs',
    'gpgv': 'Rust OpenPGP signature verifier',
    'grep': 'Rust sysbox grep',
    'gzip': 'Rust sysbox gzip and gunzip',
    'mawk': 'Rust sysbox awk',
    'procps': 'Rust sysbox process utilities',
    'sed': 'Rust sysbox sed',
    'tar': 'Rust tar',
}
SYSBOX = """
    awk mawk ed sort uniq cut tr tee dd stat df du basename dirname realpath readlink
    seq yes expr grep egrep fgrep sed find xargs diff cmp gzip gunzip zcat ps pgrep
    pkill free uptime vmstat kill sleep date hostname which run-parts ischroot
    tempfile clear setpriv mount umount sha256sum sha512sum md5sum nproc dpkg-divert
""".split()
COREBOX = set("""
    cat chmod cp echo env false head ln ls mkdir mv printf ps pwd rm sync tail
    test true uname wc
""".split())
UNUSED = """
    localedef zic iconvconfig debugfs resize2fs e2image dumpe2fs badblocks
    sdiff diff3 rmt-tar rmt scriptlive scriptreplay wall top watch pmap
    lsblk lscpu zramctl partx lsipc clear_console tic infocmp toe tabs tset
    bashbug pidwait pwdx skill slabtop snice tload w
    captoinfo infotocap reset
""".split()
FRONT_ENDS = ('usr/bin/apt', 'usr/bin/apt-get', 'usr/bin/apt-cache', 'usr/lib/apt/apt-helper')
FETCH = 'usr/local/bin/fetch'


def package_name(stanza):
    return next((line[9:] for line in stanza.splitlines() if line.startswith('Package: ')), '')


def package_requirements(stanza):
    for line in stanza.splitlines():
        if line.startswith(('Depends:', 'Pre-Depends:')):
            for name in re.split(r'[,|]', line.partition(':')[2]):
                match = re.match(r'\s*([a-z0-9][a-z0-9+.-]*)', name)
                if match:
                    yield match[1]


def dynamic_entries(file):
    with file.open('rb') as stream:
        if stream.read(4) != b'\x7fELF':
            return [], []
    dynamic = subprocess.check_output(['readelf', '-dW', file], text=True)
    return (re.findall(r'\(NEEDED\).*?\[(.*?)\]', dynamic),
            re.findall(r'\(SONAME\).*?\[(.*?)\]', dynamic))


def known_files(root, info):
    packages = defaultdict(set)
    for manifest in info.glob('*.list'):
        package = manifest.stem.split(':', 1)[0]
        for value in manifest.read_text().splitlines():
            path = PurePosixPath(value)
            if path.is_absolute() and '..' not in path.parts and value != '/.':
                staged = root / path.relative_to('/')
                parent = staged.parent.resolve()
                if parent.is_relative_to(root):
                    packages[package].add(str((parent / staged.name).relative_to(root)))
    return packages


def replace_link(root, path, target):
    link = root / path
    link.unlink(missing_ok=True)
    link.symlink_to(target)


def stage_ubuntu_utilities(root):
    for program in ('resolute-sysbox', 'resolute-corebox', 'yash3'):
        if not (root / 'usr/local/bin' / program).is_file():
            raise ValueError(f'missing staged Rust executable: {program}')
    for app in SYSBOX:
        replace_link(root, f'usr/bin/{app}', '../local/bin/resolute-sysbox')
    replace_link(root, 'usr/sbin/nologin', '../local/bin/resolute-sysbox')
    for name in ('sh', 'bash', 'rbash'):
        replace_link(root, f'usr/bin/{name}', '../local/bin/yash3')

    # Only remove a GNU implementation after its public command has another target.
    gnu_bin = root / 'usr/bin'
    rust_coreutils = root / 'usr/lib/cargo/bin/coreutils'
    for prog in sorted(gnu_bin.glob('gnu*')):
        name = prog.name.removeprefix('gnu')
        public = gnu_bin / name
        if name in SYSBOX:
            target = '../local/bin/resolute-sysbox'
        elif name in COREBOX:
            target = '../local/bin/resolute-corebox'
        elif (rust_coreutils / name).is_file():
            target = f'../lib/cargo/bin/coreutils/{name}'
        else:
            continue
        if public.is_symlink() and public.readlink() == Path(prog.name):
            replace_link(root, f'usr/bin/{name}', target)
        prog.unlink()
    for path in root.glob('usr/lib/*-linux-gnu/gconv/*.so'):
        path.unlink()
    for app in UNUSED:
        for folder in ('usr/bin', 'usr/sbin'):
            (root / folder / app).unlink(missing_ok=True)
    for app in ('gpgv', 'tar', 'dpkg-query', 'dpkg-divert'):
        (root / f'usr/lib/resolute/{app}.distrib').unlink(missing_ok=True)


def remove_apt_programs(root, files):
    for path in ('usr/lib/apt/methods', 'usr/lib/apt/solvers'):
        folder = root / path
        if folder.is_dir():
            shutil.rmtree(folder)
    for path in ('usr/bin/apt-cdrom', 'usr/bin/apt-config', 'usr/bin/apt-mark',
                 'usr/lib/apt/apt-extracttemplates'):
        (root / path).unlink(missing_ok=True)
    for path in files:
        if PurePosixPath(path).name.startswith('libapt-private.so'):
            (root / path).unlink(missing_ok=True)
    for path in (*FRONT_ENDS, FETCH):
        replace_link(root, path, '/usr/local/bin/resolute-apt')


def retire_runtime(root, stanzas, packages):
    owned_by = defaultdict(set)
    for pkg, paths in packages.items():
        for path in paths:
            owned_by[path].add(pkg)
    soname_owners = defaultdict(set)
    elf_dependencies = []
    for path in (root / 'usr').rglob('*'):
        if path.is_symlink() or not path.is_file():
            continue
        needed, sonames = dynamic_entries(path)
        owners = owned_by[str(path.relative_to(root))]
        if needed:
            elf_dependencies.append((owners, needed))
        for soname in sonames:
            soname_owners[soname].update(owners)
    candidates = (RETIRABLE - PROTECTED_ABI).intersection(packages)
    retained = set()
    while True:
        before = len(retained)
        for stanza in stanzas:
            if package_name(stanza) not in (candidates - retained) | REPLACED.keys():
                retained.update(set(package_requirements(stanza)) & candidates)
        for owners, needed in elf_dependencies:
            if owners and owners <= candidates - retained:
                continue
            for soname in needed:
                retained.update(soname_owners[soname] & candidates)
        if before == len(retained):
            break
    for pkg in sorted(candidates - retained):
        for path in packages[pkg]:
            dest = root / path
            if (dest.is_symlink() or dest.is_file()) and owned_by[path] <= candidates - retained:
                dest.unlink()
        for meta in (root / 'var/lib/dpkg/info').glob(f'{pkg}.*'):
            meta.unlink()
        for meta in (root / 'var/lib/dpkg/info').glob(f'{pkg}:*.*'):
            meta.unlink()
        print(f'Removed {pkg} after checking installed package dependencies and ELF DT_NEEDED', flush=True)
    return candidates - retained


def replace_record(stanza, description):
    rewritten = []
    for line in stanza.splitlines():
        if line.startswith((' ', '\t')):
            continue
        field, delim, value = line.partition(': ')
        if field in {'Depends', 'Pre-Depends', 'Suggests', 'Recommends', 'Breaks', 'Conflicts',
                     'Replaces', 'Installed-Size', 'Conffiles'}:
            continue
        if field == 'Version':
            if not value.endswith('+resolute2'):
                value += '+resolute2'
        elif field == 'Status':
            value = 'hold ok installed'
        elif field == 'Maintainer':
            value = 'Resolute Rust VM'
        elif field == 'Description':
            value = f'Resolute {description}'
        rewritten.append(field + delim + value)
    return '\n'.join(rewritten)


def main(root):
    if not (root / 'usr/local/bin/resolute-apt').is_file():
        raise ValueError('The Rust APT build must be installed in the staging root')
    status = root / 'var/lib/dpkg/status'
    info = root / 'var/lib/dpkg/info'
    stanzas = status.read_text().strip().split('\n\n')
    packages = known_files(root, info)
    stage_ubuntu_utilities(root)
    remove_apt_programs(root, packages['apt'])
    dropped = retire_runtime(root, stanzas, packages)
    result = []
    for stanza in stanzas:
        package = package_name(stanza)
        if package in REPLACED:
            result.append(replace_record(stanza, REPLACED[package]))
        elif package not in dropped:
            result.append(stanza)
    status.write_text('\n\n'.join(result) + '\n')

    packages['apt'].update({'usr/local/bin/resolute-apt', FETCH, *FRONT_ENDS})
    packages['mawk'].add('usr/bin/awk')
    for manifest in info.glob('*.list'):
        package = manifest.stem.split(':', 1)[0]
        files = sorted(packages[package])
        installed = [name for name in files if os.path.lexists(root / name)]
        if package in REPLACED or len(files) != len(installed):
            manifest.write_text('/.\n' + ''.join(f'/{name}\n' for name in installed))
            manifest.with_suffix('.md5sums').write_text(''.join(
                f'{hashlib.md5((root / name).read_bytes()).hexdigest()}  {name}\n'
                for name in installed if (root / name).is_file() and not (root / name).is_symlink()
            ))
        if package in REPLACED:
            for script in ('preinst', 'postinst', 'prerm', 'postrm', 'triggers', 'conffiles'):
                manifest.with_suffix('.' + script).unlink(missing_ok=True)

    # Staged Ubuntu 26.04 may already include the signed official deb822 sources.
    conf = root / 'etc/apt/sources.list.d/ubuntu.sources'
    if not conf.exists():
        conf.parent.mkdir(parents=True, exist_ok=True)
        conf.write_text(
            'Types: deb\nURIs: https://archive.ubuntu.com/ubuntu\n'
            'Suites: resolute resolute-updates\nComponents: main universe\n'
            'Signed-By: /usr/share/keyrings/ubuntu-archive-keyring.gpg\n\n'
            'Types: deb\nURIs: https://security.ubuntu.com/ubuntu\n'
            'Suites: resolute-security\nComponents: main universe\n'
            'Signed-By: /usr/share/keyrings/ubuntu-archive-keyring.gpg\n'
        )
    print('Installed Rust APT at the four default entry points', flush=True)


if __name__ == '__main__':
    main(Path(sys.argv[1]).resolve())
