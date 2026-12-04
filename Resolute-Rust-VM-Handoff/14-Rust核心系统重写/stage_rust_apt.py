#!/usr/bin/env python3
"""Install the Rust APT front ends and trim their retired Ubuntu runtime."""
from collections import defaultdict
import hashlib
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
    'libhogweed6t64', 'libtasn1-6', 'libp11-kit0',
}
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
        target = root / path
        target.unlink(missing_ok=True)
        target.symlink_to('/usr/local/bin/resolute-apt')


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
    candidates = RETIRABLE.intersection(packages)
    retained = set()
    while True:
        before = len(retained)
        for stanza in stanzas:
            if package_name(stanza) not in (candidates - retained) | {'apt'}:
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


def replace_apt_record(stanza):
    rewritten = []
    for line in stanza.splitlines():
        if line.startswith((' ', '\t')):
            continue
        field, delim, value = line.partition(': ')
        if field in {'Depends', 'Pre-Depends', 'Suggests', 'Recommends', 'Breaks', 'Conflicts',
                     'Replaces', 'Installed-Size', 'Conffiles'}:
            continue
        if field == 'Version':
            value += '+resolute2'
        elif field == 'Status':
            value = 'hold ok installed'
        elif field == 'Maintainer':
            value = 'Resolute Rust VM'
        elif field == 'Description':
            value = 'Resolute Rust APT with OpenPGP and HTTPS support'
        rewritten.append(field + delim + value)
    return '\n'.join(rewritten)


def main(root):
    if not (root / 'usr/local/bin/resolute-apt').is_file():
        raise ValueError('The Rust APT build must be installed in the staging root')
    status = root / 'var/lib/dpkg/status'
    info = root / 'var/lib/dpkg/info'
    stanzas = status.read_text().strip().split('\n\n')
    packages = known_files(root, info)
    remove_apt_programs(root, packages['apt'])
    dropped = retire_runtime(root, stanzas, packages)
    result = []
    for stanza in stanzas:
        package = package_name(stanza)
        if package == 'apt':
            result.append(replace_apt_record(stanza))
        elif package not in dropped:
            result.append(stanza)
    status.write_text('\n\n'.join(result) + '\n')

    # Transfer ownership of the Rust implementation into the replacement package.
    files = sorted(packages['apt'] | {'usr/local/bin/resolute-apt', FETCH})
    installed = [name for name in files if (root / name).exists() or (root / name).is_symlink()]
    (info / 'apt.list').write_text('/.\n' + ''.join(f'/{name}\n' for name in installed))
    (info / 'apt.md5sums').write_text(''.join(
        f'{hashlib.md5((root / name).read_bytes()).hexdigest()}  {name}\n'
        for name in installed if (root / name).is_file() and not (root / name).is_symlink()
    ))
    for script in ('preinst', 'postinst', 'prerm', 'postrm', 'triggers'):
        (info / f'apt.{script}').unlink(missing_ok=True)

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
