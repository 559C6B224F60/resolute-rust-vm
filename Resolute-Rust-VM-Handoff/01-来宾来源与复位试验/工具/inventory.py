"""Build the ext2 execution candidate register without executing guest files."""
import csv
import hashlib
import posixpath
import re
import stat
import subprocess
import sys
import tarfile
from collections import Counter, defaultdict, deque
from pathlib import Path

root, ubuntu_base, output = (Path(arg).resolve() for arg in sys.argv[1:])
db = root / 'var/lib/dpkg'
source_exts = {'.sh', '.bash', '.py', '.pyc', '.pl', '.pm', '.tcl', '.awk', '.lua', '.so', '.wasm', '.efi'}
owner = defaultdict(list)
status = {}
for paragraph in (db/'status').read_text().split('\n\n'):
    fields = dict(line.split(': ', 1) for line in paragraph.splitlines()
                  if ': ' in line and not line.startswith((' ', '\t')))
    if 'Package' in fields:
        status[fields['Package']] = fields

def guest_target(path):
    pending = deque(path.split('/'))
    current = []
    followed = 0
    while pending:
        part = pending.popleft()
        if part == '..':
            if current:
                current.pop()
        elif part not in ('', '.'):
            full = root.joinpath(*current, part)
            if full.is_symlink():
                followed += 1
                if followed > 40:
                    return '(link loop)'
                target = full.readlink().as_posix()
                if target.startswith('/'):
                    current.clear()
                pending.extendleft(reversed(target.split('/')))
            else:
                current.append(part)
    return '/' + '/'.join(current)

for listing in (db/'info').glob('*.list'):
    package = listing.name.removesuffix('.list')
    for path in listing.read_text().splitlines():
        normalized = posixpath.normpath(path)
        owner[normalized].append(package)

def resolved_owners(path):
    if '/var/lib/dpkg/info/' in path and re.search(r'\.(?:preinst|postinst|prerm|postrm|config)$', path):
        return [Path(path).name.rsplit('.', 1)[0]]
    explicit = {'/usr/bin/dpkg':['resolute-dpkg-version'],
                '/usr/bin/dpkg-deb': ['dpkg (diversion; executable from Resolute)'],
                '/usr/lib/resolute/dpkg.distrib':['dpkg'],
                '/usr/lib/resolute/dpkg-deb.distrib':['dpkg']}
    if path in explicit:
        return explicit[path]
    return owner[path]

def package_data(package):
    record = status.get(package.split(':')[0].split(' ')[0], {})
    return record.get('Source', record.get('Package', '')), record.get('Version', '')

def language(path, classification, prefix, packages):
    if classification == '脚本':
        shebang = prefix.splitlines()[0].decode('ascii','backslashreplace')
        if re.search(r'(?:^|[ /])(?:ba|da|ya|k|z)?sh(?:[\s0-9]|$)', shebang):
            return 'shell '+shebang
        return '按解释器 '+shebang+'，源语言待细查'
    if path in ('/usr/local/sbin/vm-init',):
        return 'Rust + x86-64 手写汇编'
    if path in ('/usr/local/bin/yash3','/usr/bin/dpkg','/usr/bin/dpkg-deb'):
        return 'Rust + 静态 musl/C 运行时，链接来源待完整证明'
    if path.startswith('/usr/lib/x86_64-linux-gnu/libdebconfclient.so.') or path.startswith('/usr/lib/x86_64-linux-gnu/libxxhash.so.'):
        return '本地 Rust 实现，C ABI + glibc 动态依赖'
    pkgs = {p.split(':')[0].split(' ')[0] for p in packages}
    if pkgs.intersection({'apt','libapt-pkg7.0'}):
        return 'APT 原版 C++，依赖的完整语言清单待核'
    if pkgs.intersection({'dpkg','libc6','libc-bin','bash','dash'}):
        return '原版 C 为主，架构汇编按对象取证'
    return '源语言待查'

def get_elf_details(path):
    proc = subprocess.run(['readelf', '-Wld', path], capture_output=True, text=True)
    interp = re.search(r'Requesting program interpreter: (.*?)\]', proc.stdout)
    needed = re.findall(r'\(NEEDED\).*?\[(.*?)\]', proc.stdout)
    return (interp[1] if interp else '', ','.join(needed))

with tarfile.open(ubuntu_base) as base:
    base_names = {m.name.lstrip('./'): m for m in base.getmembers() if m.isfile()}
    with output.open('w') as stream:
        writer = csv.writer(stream, delimiter='\t', lineterminator='\n')
        writer.writerow(['来宾路径', '识别依据', '模式', 'SHA-256', '符号链接解析',
                         '已登记包', '源码包候选', '包版本', '语言或解释器', 'Ubuntu Base 同路径文件',
                         'PT_INTERP', 'DT_NEEDED', '未知项', '下一验证方式'])
        types = {}
        links = []
        for entry in sorted(root.rglob('*')):
            path = '/' + entry.relative_to(root).as_posix()
            info = entry.lstat()
            if stat.S_ISLNK(info.st_mode):
                links.append((entry,path))
                continue
            if not stat.S_ISREG(info.st_mode) or entry.stat().st_size == 0:
                continue
            with entry.open('rb') as f:
                prefix = f.read(256)
            if prefix.startswith(b'\x7fELF'):
                kind = 'ELF'
            elif prefix.startswith(b'#!'):
                kind = '脚本'
            elif entry.suffix in source_exts:
                kind = '代码或运行库候选'
            elif info.st_mode & 0o111:
                kind = '执行位'
            else:
                continue
            with entry.open('rb') as f:
                digest = hashlib.file_digest(f, 'sha256').hexdigest()
            key = path.lstrip('/')
            parity = '原 tar 同路径无普通文件'
            if key in base_names:
                with base.extractfile(base_names[key]) as f:
                    original = hashlib.file_digest(f, 'sha256').hexdigest()
                parity = '字节相同' if original == digest else '字节不同'
            packages = resolved_owners(path)
            sources, versions = zip(*(package_data(pkg) for pkg in packages)) if packages else ((),())
            interp, needed = get_elf_details(entry) if kind == 'ELF' else ('','')
            if kind == 'ELF':
                unknown, next_step = ('静态链接、构建输入和运行时插件待追踪',
                                      '结合源码包配方、链接映射和实际加载跟踪')
            elif kind == '脚本':
                unknown, next_step = ('执行条件、间接命令和源包生成过程待核查',
                                      '比对来源脚本并跟踪触发及子进程')
            else:
                unknown, next_step = ('内容是否参与来宾执行待查', '核对调用者、格式和源码')
            writer.writerow([path, kind, oct(stat.S_IMODE(info.st_mode)), digest,'',';'.join(packages),
                             ';'.join(sources),';'.join(versions),language(path,kind,prefix,packages),parity,
                             interp,needed,unknown,next_step])
            types[path] = kind
        for entry,path in links:
            canonical = guest_target(path)
            if canonical not in types and not entry.suffix in source_exts and path not in (
                '/bin','/sbin','/lib','/lib64','/usr/bin/sh','/usr/bin/sh.distrib'):
                continue
            writer.writerow([path,'符号链接','', '', f'{entry.readlink()} → {canonical}', ';'.join(resolved_owners(path)),
                             '', '', '', '', '', '', '动态调用条件待核查', '结合目标文件及运行时路径核对'])
            types[path] = '符号链接'
    print(len(types), dict(Counter(types.values())))
