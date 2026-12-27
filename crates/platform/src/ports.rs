//! Who is listening on a TCP or UDP port.

use crate::util::process_path;
use windows::Win32::NetworkManagement::IpHelper::*;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Listener {
    pub port: u16,
    pub pid: u32,
    pub proto: &'static str,
    pub local: String,
}

const AF_INET: u32 = 2;
const AF_INET6: u32 = 23;

/// Processes listening on `port` (TCP and UDP, IPv4 and IPv6). Empty when nothing is found.
pub fn listeners_on(port: u16) -> Vec<Listener> {
    let mut out = Vec::new();
    out.extend(tcp(port, false));
    out.extend(tcp(port, true));
    out.extend(udp(port, false));
    out.extend(udp(port, true));
    out.sort_by_key(|l| (l.proto, l.pid, l.local.clone()));
    out.dedup_by(|a, b| a.pid == b.pid && a.proto == b.proto && a.local == b.local);
    out
}

/// Short name of the process for a pid, when known.
pub fn process_name(pid: u32) -> String {
    process_path(pid).as_deref().and_then(|p| std::path::Path::new(p).file_stem()).map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| format!("pid {pid}"))
}

fn tcp(port: u16, v6: bool) -> Vec<Listener> {
    unsafe {
        let family = if v6 { AF_INET6 } else { AF_INET };
        let mut size = 0u32;
        let _ = GetExtendedTcpTable(None, &mut size, false, family, TCP_TABLE_OWNER_PID_LISTENER, 0);
        if size == 0 {
            return vec![];
        }
        let mut buf = vec![0u8; size as usize];
        if GetExtendedTcpTable(Some(buf.as_mut_ptr() as _), &mut size, false, family, TCP_TABLE_OWNER_PID_LISTENER, 0) != 0 {
            return vec![];
        }
        let size = size as usize;
        if v6 {
            if size < size_of::<MIB_TCP6TABLE_OWNER_PID>() {
                return vec![];
            }
            let table = &*(buf.as_ptr() as *const MIB_TCP6TABLE_OWNER_PID);
            let max = size.saturating_sub(size_of::<u32>()) / size_of::<MIB_TCP6ROW_OWNER_PID>();
            let n = (table.dwNumEntries as usize).min(max);
            let rows = std::slice::from_raw_parts(table.table.as_ptr(), n);
            rows.iter()
                .filter(|r| u16::from_be(r.dwLocalPort as u16) == port)
                .map(|r| Listener { port, pid: r.dwOwningPid, proto: "TCP", local: format!("[{}]:{port}", v6_addr(r.ucLocalAddr)) })
                .collect()
        } else {
            if size < size_of::<MIB_TCPTABLE_OWNER_PID>() {
                return vec![];
            }
            let table = &*(buf.as_ptr() as *const MIB_TCPTABLE_OWNER_PID);
            let max = size.saturating_sub(size_of::<u32>()) / size_of::<MIB_TCPROW_OWNER_PID>();
            let n = (table.dwNumEntries as usize).min(max);
            let rows = std::slice::from_raw_parts(table.table.as_ptr(), n);
            rows.iter()
                .filter(|r| u16::from_be(r.dwLocalPort as u16) == port)
                .map(|r| Listener { port, pid: r.dwOwningPid, proto: "TCP", local: format!("{}:{port}", v4_addr(r.dwLocalAddr)) })
                .collect()
        }
    }
}

fn udp(port: u16, v6: bool) -> Vec<Listener> {
    unsafe {
        let family = if v6 { AF_INET6 } else { AF_INET };
        let mut size = 0u32;
        let _ = GetExtendedUdpTable(None, &mut size, false, family, UDP_TABLE_OWNER_PID, 0);
        if size == 0 {
            return vec![];
        }
        let mut buf = vec![0u8; size as usize];
        if GetExtendedUdpTable(Some(buf.as_mut_ptr() as _), &mut size, false, family, UDP_TABLE_OWNER_PID, 0) != 0 {
            return vec![];
        }
        let size = size as usize;
        if v6 {
            if size < size_of::<MIB_UDP6TABLE_OWNER_PID>() {
                return vec![];
            }
            let table = &*(buf.as_ptr() as *const MIB_UDP6TABLE_OWNER_PID);
            let max = size.saturating_sub(size_of::<u32>()) / size_of::<MIB_UDP6ROW_OWNER_PID>();
            let n = (table.dwNumEntries as usize).min(max);
            let rows = std::slice::from_raw_parts(table.table.as_ptr(), n);
            rows.iter()
                .filter(|r| u16::from_be(r.dwLocalPort as u16) == port)
                .map(|r| Listener { port, pid: r.dwOwningPid, proto: "UDP", local: format!("[{}]:{port}", v6_addr(r.ucLocalAddr)) })
                .collect()
        } else {
            if size < size_of::<MIB_UDPTABLE_OWNER_PID>() {
                return vec![];
            }
            let table = &*(buf.as_ptr() as *const MIB_UDPTABLE_OWNER_PID);
            let max = size.saturating_sub(size_of::<u32>()) / size_of::<MIB_UDPROW_OWNER_PID>();
            let n = (table.dwNumEntries as usize).min(max);
            let rows = std::slice::from_raw_parts(table.table.as_ptr(), n);
            rows.iter()
                .filter(|r| u16::from_be(r.dwLocalPort as u16) == port)
                .map(|r| Listener { port, pid: r.dwOwningPid, proto: "UDP", local: format!("{}:{port}", v4_addr(r.dwLocalAddr)) })
                .collect()
        }
    }
}

fn v4_addr(n: u32) -> String {
    let b = n.to_ne_bytes();
    format!("{}.{}.{}.{}", b[0], b[1], b[2], b[3])
}

fn v6_addr(b: [u8; 16]) -> String {
    let parts: Vec<_> = b.chunks(2).map(|c| format!("{:x}", u16::from_be_bytes([c[0], c[1]]))).collect();
    parts.join(":")
}
