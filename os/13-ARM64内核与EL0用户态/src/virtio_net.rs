// SPDX-License-Identifier: MIT
use smoltcp::{
    phy::{Device, DeviceCapabilities, Medium, RxToken, TxToken},
    time::Instant,
};
use crate::hal::*;

const MMIO_START: u64 = 0x0a00_0000;
const MMIO_STEP: u64 = 0x200;
const RX_START: u64 = 0x4038_5000; // After the block device's buffers.
const TX_START: u64 = 0x4038_6000;
const RX_BUFFERS: u64 = 0x4038_7000;
const TX_BUFFER: u64 = 0x4038_b000;
const QUEUE_LEN: u16 = 8;
const BUFFER_LEN: u64 = 2048;
const HEADER_LEN: u64 = 12; // virtio_net_hdr_v1
const MTU: usize = 1514;

const STATUS: u64 = 0x70;
const QUEUE_SELECTOR: u64 = 0x30;
const QUEUE_READY: u64 = 0x44;
const QUEUE_NOTIFY: u64 = 0x50;

struct Queue {
    base: u64,
    index: u32,
    desc: u64,
    avail: u64,
    used: u64,
    seen: u16,
}

impl Queue {
    fn setup(base: u64, index: u32, mem: u64) -> Option<Self> {
        let queue = Self {
            base, index, desc: mem, avail: mem + 0x100, used: mem + 0x200, seen: 0,
        };
        wr32(base + QUEUE_SELECTOR, index);
        if rd32(base + QUEUE_READY) != 0 || rd32(base + 0x34) < u32::from(QUEUE_LEN) {
            return None;
        }
        wr32(base + 0x38, u32::from(QUEUE_LEN));
        wr16(queue.avail, 1); // Poll rings with the device interrupts suppressed.
        wr16(queue.avail + 2, 0);
        wr16(queue.used + 2, 0);
        for (reg, address) in [(0x80, queue.desc), (0x90, queue.avail), (0xa0, queue.used)] {
            wr32(base + reg, address as u32);
            wr32(base + reg + 4, (address >> 32) as u32);
        }
        dma_fence();
        wr32(base + QUEUE_READY, 1);
        Some(queue)
    }

    fn descriptor(&self, slot: u16, buffer: u64, len: u32, writable: bool) {
        let entry = self.desc + u64::from(slot) * 16;
        wr64(entry, buffer);
        wr32(entry + 8, len);
        wr16(entry + 12, if writable { 2 } else { 0 });
        wr16(entry + 14, 0);
    }

    fn post(&self, id: u16) {
        let old = rd16(self.avail + 2);
        wr16(self.avail + 4 + 2 * u64::from(old % QUEUE_LEN), id);
        dma_fence();
        wr16(self.avail + 2, old.wrapping_add(1));
        dma_fence();
    }

    fn notify(&self) {
        wr32(self.base + QUEUE_NOTIFY, self.index);
    }

    fn consume(&mut self) -> Option<(u32, u32)> {
        if self.seen == rd16(self.used + 2) {
            return None;
        }
        dma_fence();
        let entry = self.used + 4 + 8 * u64::from(self.seen % QUEUE_LEN);
        self.seen = self.seen.wrapping_add(1);
        Some((rd32(entry), rd32(entry + 4)))
    }
}

pub struct VirtioNet {
    rx: Queue,
    tx: Queue,
}

impl VirtioNet {
    pub fn open() -> Option<(Self, [u8; 6])> {
        let base = (0..32).map(|i| MMIO_START + i * MMIO_STEP).find(|&base| {
            rd32(base) == 0x7472_6976 && rd32(base + 4) == 2 && rd32(base + 8) == 1
        })?;
        let result = Self::setup(base);
        if result.is_none() {
            wr32(base + STATUS, rd32(base + STATUS) | 128);
        }
        result
    }

    fn setup(base: u64) -> Option<(Self, [u8; 6])> {
        wr32(base + STATUS, 0);
        for _ in 0..100_000 {
            if rd32(base + STATUS) == 0 {
                break;
            }
            core::hint::spin_loop();
        }
        if rd32(base + STATUS) != 0 {
            return None;
        }
        wr32(base + STATUS, 1);
        wr32(base + STATUS, 3);
        // Require the device's MAC address and the modern transport.
        wr32(base + 0x14, 0);
        let has_mac = rd32(base + 0x10) & (1 << 5) != 0;
        wr32(base + 0x14, 1);
        if !has_mac || rd32(base + 0x10) & 1 == 0 {
            return None;
        }
        wr32(base + 0x24, 0);
        wr32(base + 0x20, 1 << 5);
        wr32(base + 0x24, 1);
        wr32(base + 0x20, 1);
        wr32(base + STATUS, 11);
        if rd32(base + STATUS) != 11 {
            return None;
        }
        let generation = rd32(base + 0xfc);
        let mac = core::array::from_fn(|i| rd8(base + 0x100 + i as u64));
        if generation != rd32(base + 0xfc) {
            return None;
        }
        let rx = Queue::setup(base, 0, RX_START)?;
        let tx = Queue::setup(base, 1, TX_START)?;
        for id in 0..QUEUE_LEN {
            let buffer = RX_BUFFERS + u64::from(id) * BUFFER_LEN;
            rx.descriptor(id, buffer, BUFFER_LEN as u32, true);
            rx.post(id);
        }
        wr32(base + STATUS, 15);
        rx.notify();
        Some((Self { rx, tx }, mac))
    }

    fn tx_ready(&self) -> bool {
        rd16(self.tx.used + 2) == rd16(self.tx.avail + 2)
    }
}

pub struct Received<'a> {
    queue: &'a mut Queue,
    id: u16,
    len: usize,
}

impl Drop for Received<'_> {
    fn drop(&mut self) {
        self.queue.post(self.id);
        self.queue.notify();
    }
}

impl RxToken for Received<'_> {
    fn consume<R, F: FnOnce(&[u8]) -> R>(self, f: F) -> R {
        let buffer = RX_BUFFERS + u64::from(self.id) * BUFFER_LEN + HEADER_LEN;
        // This descriptor belongs to the driver until Received requeues it.
        f(unsafe { core::slice::from_raw_parts(buffer as *const u8, self.len) })
    }
}

pub struct Transmit<'a>(&'a Queue);

impl TxToken for Transmit<'_> {
    fn consume<R, F: FnOnce(&mut [u8]) -> R>(self, len: usize, f: F) -> R {
        assert!(len <= MTU);
        dma_fence();
        // No device offloads are negotiated. The entire VirtIO header is zero.
        let result = unsafe {
            core::ptr::write_bytes(TX_BUFFER as *mut u8, 0, HEADER_LEN as usize);
            f(core::slice::from_raw_parts_mut((TX_BUFFER + HEADER_LEN) as *mut u8, len))
        };
        self.0.descriptor(0, TX_BUFFER, len as u32 + HEADER_LEN as u32, false);
        self.0.post(0);
        self.0.notify();
        result
    }
}

impl Device for VirtioNet {
    type RxToken<'a> = Received<'a>;
    type TxToken<'a> = Transmit<'a>;

    fn capabilities(&self) -> DeviceCapabilities {
        let mut caps = DeviceCapabilities::default();
        caps.medium = Medium::Ethernet;
        caps.max_transmission_unit = MTU;
        caps.max_burst_size = Some(1);
        caps
    }

    fn receive(&mut self, _: Instant) -> Option<(Self::RxToken<'_>, Self::TxToken<'_>)> {
        if !self.tx_ready() {
            return None;
        }
        let (id, len) = self.rx.consume()?;
        if id >= u32::from(QUEUE_LEN) {
            return None;
        }
        let id = id as u16;
        if len < HEADER_LEN as u32 || len > HEADER_LEN as u32 + MTU as u32 {
            self.rx.post(id);
            self.rx.notify();
            return None;
        }
        let frame = Received { queue: &mut self.rx, id, len: len as usize - HEADER_LEN as usize };
        Some((frame, Transmit(&self.tx)))
    }

    fn transmit(&mut self, _: Instant) -> Option<Self::TxToken<'_>> {
        self.tx_ready().then_some(Transmit(&self.tx))
    }
}
