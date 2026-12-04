// SPDX-License-Identifier: MIT
use crate::{MmapArena, read_file_exact, sanitize_tar_path, valid_pkg_name};

pub struct Diversions {
    arena: MmapArena,
    len: usize,
}

impl Diversions {
    pub fn load() -> Option<Self> {
        let mut arena = MmapArena::new(16 * 1024)?;
        let len = match read_file_exact(b"/var/lib/dpkg/diversions", arena.slice_mut()) {
            Ok(len) => len,
            Err(-2) => 0,
            Err(_) => return None,
        };
        let data = arena.as_slice(len);
        if !data.is_empty() {
            let mut lines = data.strip_suffix(b"\n")?.split(|&byte| byte == b'\n');
            while let Some(from) = lines.next() {
                let to = lines.next()?;
                let owner = lines.next()?;
                if !valid_path(from) || !valid_path(to) || from == to
                    || (owner != b":" && !valid_pkg_name(owner))
                {
                    return None;
                }
            }
        }
        Some(Self { arena, len })
    }

    pub fn resolve<'a>(&'a self, path: &'a [u8], package: &[u8]) -> &'a [u8] {
        let mut lines = self.arena.as_slice(self.len).split(|&byte| byte == b'\n');
        while let (Some(from), Some(to), Some(owner)) = (lines.next(), lines.next(), lines.next()) {
            if path == from && package != owner {
                return to;
            }
        }
        path
    }
}

fn valid_path(path: &[u8]) -> bool {
    let Some(relative) = path.strip_prefix(b"/") else { return false };
    let mut buffer = [0; 255];
    !relative.is_empty() && sanitize_tar_path(relative, &mut buffer) == Some(relative)
}
