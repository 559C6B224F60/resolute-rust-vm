// SPDX-License-Identifier: MIT

pub struct Input<F> {
    read: F,
    buf: [u8; 8192],
    pos: usize,
    end: usize,
}

impl<F: FnMut(&mut [u8]) -> Option<usize>> Input<F> {
    pub fn new(read: F) -> Self {
        Self { read, buf: [0; 8192], pos: 0, end: 0 }
    }

    pub fn available(&mut self) -> Option<&[u8]> {
        if self.pos == self.end {
            self.end = (self.read)(&mut self.buf)?;
            self.pos = 0;
        }
        self.buf.get(self.pos..self.end)
    }

    pub fn consume(&mut self, count: usize) {
        self.pos += count;
    }

    pub fn byte(&mut self) -> Option<u8> {
        let byte = *self.available()?.first()?;
        self.consume(1);
        Some(byte)
    }

    pub fn exact(&mut self, mut out: &mut [u8]) -> Option<()> {
        while !out.is_empty() {
            let bytes = self.available()?;
            let n = bytes.len().min(out.len());
            if n == 0 {
                return None;
            }
            out[..n].copy_from_slice(&bytes[..n]);
            self.consume(n);
            out = &mut out[n..];
        }
        Some(())
    }
}
