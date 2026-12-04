// SPDX-License-Identifier: MIT

use resolute_os_rt::{
    O_CREAT, O_EXCL, O_WRONLY, S_IFDIR, S_IFMT, Stat, sys_close, sys_fadvise_dontneed,
    sys_fsync, sys_mkdir, sys_open, sys_rename, sys_stat, sys_symlink, sys_unlink,
    write_all,
};

use crate::{
    decompress::{Archive, CACHE_WINDOW, Member},
    diversions::Diversions,
    ensure_parent_dirs, parse_octal, sanitize_tar_path, validate_symlink_target, verify_tar_checksum,
};

const MAX_TAR_BYTES: usize = 512 * 1024 * 1024;
const TEMP_SUFFIX: &[u8] = b".dpkg-new";

struct OutputFile {
    fd: usize,
    temp: [u8; 272],
    len: usize,
    written: usize,
    released: usize,
}

impl OutputFile {
    fn create(path: &[u8], mode: usize) -> Option<Self> {
        let mut temp = [0; 272];
        let len = path.len() + TEMP_SUFFIX.len();
        temp[..path.len()].copy_from_slice(path);
        temp[path.len()..len].copy_from_slice(TEMP_SUFFIX);
        let _ = sys_unlink(&temp[..len], false);
        let fd = sys_open(&temp[..len], O_WRONLY | O_CREAT | O_EXCL, mode & 0o777);
        Some(Self { fd: fd.try_into().ok()?, temp, len, written: 0, released: 0 })
    }

    fn write(&mut self, chunk: &[u8]) -> Option<()> {
        if write_all(self.fd, chunk) < 0 {
            return None;
        }
        self.written += chunk.len();
        let clean = self.written / 4096 * 4096;
        if clean - self.released >= CACHE_WINDOW {
            if sys_fsync(self.fd) < 0 {
                return None;
            }
            let _ = sys_fadvise_dontneed(self.fd, self.released, clean - self.released);
            self.released = clean;
        }
        Some(())
    }

    fn publish(mut self) -> Option<()> {
        if sys_fsync(self.fd) < 0 {
            return None;
        }
        let _ = sys_fadvise_dontneed(self.fd, self.released, 0);
        let dest = &self.temp[..self.len - TEMP_SUFFIX.len()];
        if sys_rename(&self.temp[..self.len], dest) < 0 {
            return None;
        }
        self.len = 0;
        Some(())
    }
}

impl Drop for OutputFile {
    fn drop(&mut self) {
        let _ = sys_close(self.fd);
        if self.len != 0 {
            let _ = sys_unlink(&self.temp[..self.len], false);
        }
    }
}

struct Body {
    remaining: usize,
    padding: usize,
    file: Option<OutputFile>,
}

struct TarWriter<'a> {
    header: [u8; 512],
    used: usize,
    body: Option<Body>,
    ended: bool,
    list: &'a mut [u8],
    list_used: usize,
    diversions: &'a Diversions,
    package: &'a [u8],
}

impl TarWriter<'_> {
    fn list_path(&mut self, path: &[u8]) -> Option<()> {
        let end = self.list_used + path.len();
        self.list.get_mut(self.list_used..end)?.copy_from_slice(path);
        *self.list.get_mut(end)? = b'\n';
        self.list_used = end + 1;
        Some(())
    }

    fn open_entry(&mut self) -> Option<()> {
        let header = self.header;
        if header.iter().all(|&b| b == 0) {
            self.ended = true;
            return Some(());
        }
        if !verify_tar_checksum(&header) {
            return None;
        }
        let size = parse_octal(&header[124..136])?;
        let mode = parse_octal(&header[100..108]).unwrap_or(0o644);
        let kind = if header[156] == 0 { b'0' } else { header[156] };
        let mut path = [0; 257];
        path[0] = b'/';
        let name = header[..100].split(|&b| b == 0).next()?;
        let relative = sanitize_tar_path(name, &mut path[1..])?;
        let len = 1 + relative.len();
        let path = &path[..len];
        let mut file = None;
        if len > 1 {
            self.list_path(path)?;
            let target = self.diversions.resolve(path, self.package);
            if kind == b'5' && target != path {
                return None;
            }
            let path = target;
            if !ensure_parent_dirs(path) {
                return None;
            }
            match kind {
                b'5' => {
                    let mut stat = Stat::default();
                    if sys_stat(path, &mut stat, true) == 0 {
                        if stat.st_mode & S_IFMT != S_IFDIR {
                            return None;
                        }
                    } else if !matches!(sys_mkdir(path, mode & 0o777), 0 | -17) {
                        return None;
                    }
                }
                b'0' => file = Some(OutputFile::create(path, mode)?),
                b'2' => {
                    let target = header[157..257].split(|&b| b == 0).next()?;
                    if !validate_symlink_target(path, target) {
                        return None;
                    }
                    let _ = sys_unlink(path, false);
                    if sys_symlink(target, path) < 0 {
                        return None;
                    }
                }
                _ => {}
            }
        }
        if size == 0 {
            if let Some(file) = file {
                file.publish()?;
            }
        } else {
            self.body = Some(Body { remaining: size, padding: (512 - size % 512) % 512, file });
        }
        Some(())
    }

    fn write(&mut self, mut chunk: &[u8]) -> Option<()> {
        while !chunk.is_empty() {
            if self.ended {
                return chunk.iter().all(|&b| b == 0).then_some(());
            }
            if let Some(body) = &mut self.body {
                let n = chunk.len().min(body.remaining);
                if let Some(file) = &mut body.file {
                    file.write(&chunk[..n])?;
                }
                body.remaining -= n;
                chunk = &chunk[n..];
                if body.remaining == 0 {
                    let pad = chunk.len().min(body.padding);
                    body.padding -= pad;
                    chunk = &chunk[pad..];
                    if body.padding == 0 {
                        if let Some(file) = body.file.take() {
                            file.publish()?;
                        }
                        self.body = None;
                    }
                }
            } else {
                let n = chunk.len().min(self.header.len() - self.used);
                self.header[self.used..self.used + n].copy_from_slice(&chunk[..n]);
                self.used += n;
                chunk = &chunk[n..];
                if self.used == self.header.len() {
                    self.used = 0;
                    self.open_entry()?;
                }
            }
        }
        Some(())
    }
}

pub fn extract(
    archive: &mut Archive, data: &Member, list: &mut [u8], diversions: &Diversions, package: &[u8],
) -> Option<usize> {
    // Verify the compression trailer before changing existing installed files.
    // Both passes consume bounded chunks of the same open .deb.
    archive.stream(data, MAX_TAR_BYTES, |_| Some(()))?;
    let mut writer = TarWriter {
        header: [0; 512],
        used: 0,
        body: None,
        ended: false,
        list,
        list_used: 0,
        diversions,
        package,
    };
    writer.list_path(b"/.")?;
    archive.stream(data, MAX_TAR_BYTES, |chunk| writer.write(chunk))?;
    writer.ended.then_some(writer.list_used)
}
