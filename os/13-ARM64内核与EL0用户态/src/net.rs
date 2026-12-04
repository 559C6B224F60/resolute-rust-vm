// SPDX-License-Identifier: MIT
//! IPv4 client sockets for the single-core QEMU virt guest.
use core::mem::MaybeUninit;
use smoltcp::{
    iface::{Config, Interface, SocketHandle, SocketSet, SocketStorage},
    socket::{tcp, udp},
    time::Instant,
    wire::{EthernetAddress, IpAddress, IpCidr, IpEndpoint, Ipv4Address},
};

use crate::{hal::{read_cntfrq_el0, read_cntvct_el0}, virtio_net::VirtioNet};

const SOCK_STREAM: u64 = 1;
const SOCK_DGRAM: u64 = 2;
const DEFAULT_TIMEOUT_MS: i64 = 15_000;
const EAGAIN: isize = -11;
const EINVAL: isize = -22;
const EMFILE: isize = -24;
const EPIPE: isize = -32;
const ENOPROTOOPT: isize = -92;
const EPROTONOSUPPORT: isize = -93;
const ENOTCONN: isize = -107;
const ETIMEDOUT: isize = -110;
const ECONNREFUSED: isize = -111;
const ENETDOWN: isize = -100;
const ENETUNREACH: isize = -101;

const CAPACITY: usize = 4;
const IP: Ipv4Address = Ipv4Address::new(10, 0, 2, 15);
const GATEWAY: Ipv4Address = Ipv4Address::new(10, 0, 2, 2);

#[derive(Clone, Copy)]
struct Slot {
    refs: u16,
    handle: SocketHandle,
    tcp: bool,
    peer: Option<IpEndpoint>,
    recv_timeout: i64,
    send_timeout: i64,
}

struct Buffers {
    rx: [u8; 8192],
    tx: [u8; 2048],
    udp_rx: [udp::PacketMetadata; 2],
    udp_tx: [udp::PacketMetadata; 2],
}

struct Network {
    nic: VirtioNet,
    iface: Interface,
    sockets: SocketSet<'static>,
    slots: [Option<Slot>; CAPACITY],
    next_port: u16,
}

static mut NETWORK: MaybeUninit<Network> = MaybeUninit::uninit();
static mut NETWORK_READY: bool = false;
static mut QUEUES: MaybeUninit<[SocketStorage<'static>; CAPACITY]> = MaybeUninit::uninit();
static mut BUFFERS: MaybeUninit<[Buffers; CAPACITY]> = MaybeUninit::uninit();

fn now_ms() -> i64 {
    let ticks = read_cntvct_el0();
    let frequency = read_cntfrq_el0().max(1);
    ((ticks / frequency) * 1000 + (ticks % frequency) * 1000 / frequency) as i64
}

pub fn init() -> bool {
    let Some((mut nic, mac)) = VirtioNet::open() else { return false };
    let mut config = Config::new(EthernetAddress(mac).into());
    config.random_seed = read_cntvct_el0();
    let mut iface = Interface::new(config, &mut nic, Instant::from_millis(now_ms()));
    iface.update_ip_addrs(|addrs| addrs.push(IpCidr::new(IpAddress::Ipv4(IP), 24)).unwrap());
    iface.routes_mut().add_default_ipv4_route(GATEWAY).unwrap();
    // This kernel executes one syscall at a time on one CPU, with no NIC interrupts.
    unsafe {
        let queues = (&raw mut QUEUES).cast::<[SocketStorage<'static>; CAPACITY]>();
        queues.write([const { SocketStorage::EMPTY }; CAPACITY]);
        let queues = &mut *queues;
        (&raw mut NETWORK).cast::<Network>().write(Network {
            nic, iface, sockets: SocketSet::new(queues.as_mut_slice()), slots: [None; CAPACITY],
            next_port: 49152 + ((read_cntvct_el0() as u16) & 0x3fff),
        });
        NETWORK_READY = true;
    }
    true
}

fn with_net<T>(f: impl FnOnce(&mut Network) -> Result<T, isize>) -> Result<T, isize> {
    // All stack accesses are synchronous from the syscall dispatcher.
    unsafe {
        if !NETWORK_READY {
            return Err(ENETDOWN);
        }
        f(&mut *(&raw mut NETWORK).cast::<Network>())
    }
}

impl Network {
    fn poll(&mut self) {
        self.iface.poll(Instant::from_millis(now_ms()), &mut self.nic, &mut self.sockets);
    }

    fn open(&mut self, tcp: bool) -> Result<usize, isize> {
        let index = self.slots.iter().position(Option::is_none).ok_or(EMFILE)?;
        // Each active socket owns one distinct buffer. close removes it from the
        // socket set before a subsequent open may borrow the same storage.
        let buf = unsafe {
            let ptr = (&raw mut BUFFERS).cast::<Buffers>().add(index);
            ptr.write(Buffers {
                rx: [0; 8192], tx: [0; 2048],
                udp_rx: [udp::PacketMetadata::EMPTY; 2], udp_tx: [udp::PacketMetadata::EMPTY; 2],
            });
            &mut *ptr
        };
        let handle = if tcp {
            let rx = tcp::SocketBuffer::new(&mut buf.rx[..]);
            let tx = tcp::SocketBuffer::new(&mut buf.tx[..]);
            self.sockets.add(tcp::Socket::new(rx, tx))
        } else {
            let rx = udp::PacketBuffer::new(&mut buf.udp_rx[..], &mut buf.rx[..2048]);
            let tx = udp::PacketBuffer::new(&mut buf.udp_tx[..], &mut buf.tx[..]);
            self.sockets.add(udp::Socket::new(rx, tx))
        };
        self.slots[index] = Some(Slot {
            refs: 1, handle, tcp, peer: None,
            recv_timeout: DEFAULT_TIMEOUT_MS, send_timeout: DEFAULT_TIMEOUT_MS,
        });
        Ok(index)
    }

    fn connect(&mut self, index: usize, peer: IpEndpoint) -> Result<(), isize> {
        let slot = self.slots[index].unwrap();
        if slot.peer.is_some() {
            return Err(-106); // EISCONN
        }
        let port = self.next_port;
        self.next_port = if port == u16::MAX { 49152 } else { port + 1 };
        if slot.tcp {
            self.sockets.get_mut::<tcp::Socket>(slot.handle)
                .connect(self.iface.context(), peer, port).map_err(|_| ENETUNREACH)?;
            let end = now_ms() + slot.send_timeout;
            loop {
                self.poll();
                match self.sockets.get::<tcp::Socket>(slot.handle).state() {
                    tcp::State::Established => break,
                    tcp::State::Closed => return Err(ECONNREFUSED),
                    _ if now_ms() >= end => {
                        self.sockets.get_mut::<tcp::Socket>(slot.handle).abort();
                        return Err(ETIMEDOUT);
                    }
                    _ => core::hint::spin_loop(),
                }
            }
        } else {
            self.sockets.get_mut::<udp::Socket>(slot.handle).bind(port).map_err(|_| EINVAL)?;
        }
        self.slots[index].as_mut().unwrap().peer = Some(peer);
        Ok(())
    }

    fn read(&mut self, index: usize, out: &mut [u8]) -> Result<usize, isize> {
        if out.is_empty() {
            return Ok(0);
        }
        let slot = self.slots[index].unwrap();
        let peer = slot.peer.ok_or(ENOTCONN)?;
        let end = now_ms() + slot.recv_timeout;
        loop {
            self.poll();
            if slot.tcp {
                let sock = self.sockets.get_mut::<tcp::Socket>(slot.handle);
                if sock.can_recv() {
                    let n = sock.recv_slice(out).map_err(|_| EINVAL)?;
                    self.poll();
                    return Ok(n);
                }
                if !sock.may_recv() {
                    return Ok(0);
                }
            } else {
                let sock = self.sockets.get_mut::<udp::Socket>(slot.handle);
                while let Ok((packet, meta)) = sock.recv() {
                    if meta.endpoint == peer {
                        let n = out.len().min(packet.len());
                        out[..n].copy_from_slice(&packet[..n]);
                        return Ok(n);
                    }
                }
            }
            if now_ms() >= end {
                return Err(EAGAIN);
            }
            core::hint::spin_loop();
        }
    }

    fn write(&mut self, index: usize, buf: &[u8]) -> Result<usize, isize> {
        let slot = self.slots[index].unwrap();
        let peer = slot.peer.ok_or(ENOTCONN)?;
        let end = now_ms() + slot.send_timeout;
        loop {
            self.poll();
            if slot.tcp {
                let sock = self.sockets.get_mut::<tcp::Socket>(slot.handle);
                if !sock.may_send() {
                    return Err(EPIPE);
                }
                if sock.can_send() {
                    let n = sock.send_slice(buf).map_err(|_| EPIPE)?;
                    self.poll();
                    return Ok(n);
                }
            } else {
                let sock = self.sockets.get_mut::<udp::Socket>(slot.handle);
                if buf.len() > 1472 {
                    return Err(-90); // EMSGSIZE
                }
                if sock.can_send() {
                    sock.send_slice(buf, peer).map_err(|_| EAGAIN)?;
                    self.poll();
                    return Ok(buf.len());
                }
            }
            if now_ms() >= end {
                return Err(EAGAIN);
            }
            core::hint::spin_loop();
        }
    }
}

pub fn socket(domain: u64, kind: u64, protocol: u64) -> Result<usize, isize> {
    if domain != 2 {
        return Err(-97); // EAFNOSUPPORT
    }
    // This syscall subset supports blocking sockets, as used by Rust APT.
    let stream = match (kind, protocol) {
        (SOCK_STREAM, 0 | 6) => true,
        (SOCK_DGRAM, 0 | 17) => false,
        _ => return Err(EPROTONOSUPPORT),
    };
    with_net(|net| net.open(stream))
}

pub fn connect(index: usize, address: &[u8; 16]) -> isize {
    if u16::from_ne_bytes([address[0], address[1]]) != 2 {
        return -97;
    }
    let port = u16::from_be_bytes([address[2], address[3]]);
    let peer = IpEndpoint::new(IpAddress::Ipv4(Ipv4Address::new(
        address[4], address[5], address[6], address[7],
    )), port);
    with_net(|net| net.connect(index, peer)).err().unwrap_or(0)
}

pub fn set_timeout(index: usize, level: u64, option: u64, time: &[u8; 16]) -> isize {
    if level != 1 || !matches!(option, 20 | 21) {
        return ENOPROTOOPT;
    }
    let seconds = i64::from_ne_bytes(time[..8].try_into().unwrap());
    let micros = i64::from_ne_bytes(time[8..].try_into().unwrap());
    if !(0..=60).contains(&seconds) || !(0..1_000_000).contains(&micros) {
        return EINVAL;
    }
    let ms = seconds * 1000 + (micros + 999) / 1000;
    let duration = if ms == 0 { DEFAULT_TIMEOUT_MS } else { ms };
    with_net(|net| {
        let slot = net.slots[index].as_mut().unwrap();
        if option == 20 {
            slot.recv_timeout = duration;
        } else {
            slot.send_timeout = duration;
        }
        Ok(())
    }).err().unwrap_or(0)
}

pub fn read(index: usize, out: &mut [u8]) -> Result<usize, isize> {
    with_net(|net| net.read(index, out))
}

pub fn write(index: usize, data: &[u8]) -> Result<usize, isize> {
    with_net(|net| net.write(index, data))
}

pub fn retain(index: usize) {
    let _ = with_net(|net| {
        net.slots[index].as_mut().unwrap().refs += 1;
        Ok(())
    });
}

pub fn close(index: usize) {
    let _ = with_net(|net| {
        let slot = net.slots[index].as_mut().unwrap();
        slot.refs -= 1;
        if slot.refs == 0 {
            let slot = net.slots[index].take().unwrap();
            if slot.tcp {
                net.sockets.get_mut::<tcp::Socket>(slot.handle).close();
                let end = now_ms() + 80;
                loop {
                    net.poll();
                    let socket = net.sockets.get::<tcp::Socket>(slot.handle);
                    if socket.send_queue() == 0 || now_ms() >= end {
                        break;
                    }
                }
            }
            net.sockets.remove(slot.handle);
        }
        Ok(())
    });
}
