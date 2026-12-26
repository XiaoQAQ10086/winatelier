//! TCP endpoint enumeration (IPv4 + IPv6) with owning process ids, used by the
//! M2 "网络连接" manager (`GetExtendedTcpTable`).
//!
//! Read-only: no elevation or special privileges are required.

use std::mem::size_of;
use std::net::{Ipv4Addr, Ipv6Addr};
use std::ptr;

use windows_sys::Win32::Foundation::{ERROR_INSUFFICIENT_BUFFER, NO_ERROR};
use windows_sys::Win32::NetworkManagement::IpHelper::{
    GetExtendedTcpTable, MIB_TCP6ROW_OWNER_PID, MIB_TCPROW_OWNER_PID, TCP_TABLE_OWNER_PID_ALL,
};

use crate::WinError;

const AF_INET: u32 = 2;
const AF_INET6: u32 = 23;

/// One TCP endpoint row.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TcpConnection {
    /// 4 = IPv4, 6 = IPv6.
    pub ip_version: u8,
    pub local_addr: String,
    pub local_port: u16,
    pub remote_addr: String,
    pub remote_port: u16,
    /// Raw `MIB_TCP_STATE` value (2 = LISTEN, 5 = ESTAB, ...).
    pub state: u32,
    /// Owning process id (0 = system / idle).
    pub pid: u32,
}

impl TcpConnection {
    /// True when the socket is listening (accepting inbound connections).
    pub fn is_listening(&self) -> bool {
        self.state == MIB_TCP_STATE_LISTEN
    }

    /// Localized state label used by the UI.
    pub fn state_label_zh(&self) -> &'static str {
        tcp_state_label_zh(self.state)
    }
}

const MIB_TCP_STATE_LISTEN: u32 = 2;

/// Localized label for a raw `MIB_TCP_STATE` value.
pub fn tcp_state_label_zh(state: u32) -> &'static str {
    match state {
        1 => "已关闭",
        2 => "侦听",
        3 => "正在连接",
        4 => "正在接收",
        5 => "已建立",
        6 => "FIN_WAIT1",
        7 => "FIN_WAIT2",
        8 => "CLOSE_WAIT",
        9 => "正在关闭",
        10 => "LAST_ACK",
        11 => "TIME_WAIT",
        12 => "DELETE_TCB",
        _ => "未知",
    }
}

fn query_table(family: u32) -> Result<Vec<u8>, WinError> {
    let mut size: u32 = 0;
    // SAFETY: first call with a null buffer only reports the required size.
    let rc = unsafe {
        GetExtendedTcpTable(
            ptr::null_mut(),
            &mut size,
            0,
            family,
            TCP_TABLE_OWNER_PID_ALL,
            0,
        )
    };
    if rc != ERROR_INSUFFICIENT_BUFFER && rc != NO_ERROR {
        return Err(WinError(rc));
    }
    if size == 0 {
        return Ok(Vec::new());
    }
    // Retry a few times in case the table grows between sizing and fetching.
    for _ in 0..4 {
        let mut buf = vec![0u32; (size as usize).div_ceil(4)];
        let mut cap = (buf.len() * 4) as u32;
        // SAFETY: buffer is 4-byte aligned, `cap` bytes writable.
        let rc = unsafe {
            GetExtendedTcpTable(
                buf.as_mut_ptr().cast(),
                &mut cap,
                0,
                family,
                TCP_TABLE_OWNER_PID_ALL,
                0,
            )
        };
        if rc == NO_ERROR {
            let mut bytes: Vec<u8> = buf.iter().flat_map(|w| w.to_ne_bytes()).collect();
            bytes.truncate(cap as usize);
            return Ok(bytes);
        }
        if rc == ERROR_INSUFFICIENT_BUFFER {
            size = cap.max(size);
            continue;
        }
        return Err(WinError(rc));
    }
    Err(WinError(ERROR_INSUFFICIENT_BUFFER))
}

fn port_from_dword(v: u32) -> u16 {
    u16::from_be((v & 0xffff) as u16)
}

/// Enumerate all TCP endpoints (IPv4 first, then IPv6).
pub fn tcp_connections() -> Result<Vec<TcpConnection>, WinError> {
    let mut out = Vec::new();

    // ---- IPv4 ---------------------------------------------------------------
    let v4 = query_table(AF_INET)?;
    if v4.len() >= 4 {
        let count = u32::from_ne_bytes([v4[0], v4[1], v4[2], v4[3]]) as usize;
        for i in 0..count {
            let off = 4 + i * size_of::<MIB_TCPROW_OWNER_PID>();
            if off + size_of::<MIB_TCPROW_OWNER_PID>() > v4.len() {
                break;
            }
            // SAFETY: length checked above; unaligned read of a POD struct.
            let row =
                unsafe { ptr::read_unaligned(v4.as_ptr().add(off).cast::<MIB_TCPROW_OWNER_PID>()) };
            let local = Ipv4Addr::from(row.dwLocalAddr.to_ne_bytes());
            let remote = Ipv4Addr::from(row.dwRemoteAddr.to_ne_bytes());
            out.push(TcpConnection {
                ip_version: 4,
                local_addr: local.to_string(),
                local_port: port_from_dword(row.dwLocalPort),
                remote_addr: remote.to_string(),
                remote_port: port_from_dword(row.dwRemotePort),
                state: row.dwState,
                pid: row.dwOwningPid,
            });
        }
    }

    // ---- IPv6 ---------------------------------------------------------------
    let v6 = query_table(AF_INET6)?;
    if v6.len() >= 4 {
        let count = u32::from_ne_bytes([v6[0], v6[1], v6[2], v6[3]]) as usize;
        for i in 0..count {
            let off = 4 + i * size_of::<MIB_TCP6ROW_OWNER_PID>();
            if off + size_of::<MIB_TCP6ROW_OWNER_PID>() > v6.len() {
                break;
            }
            // SAFETY: length checked above; unaligned read of a POD struct.
            let row = unsafe {
                ptr::read_unaligned(v6.as_ptr().add(off).cast::<MIB_TCP6ROW_OWNER_PID>())
            };
            let local = Ipv6Addr::from(row.ucLocalAddr);
            let remote = Ipv6Addr::from(row.ucRemoteAddr);
            out.push(TcpConnection {
                ip_version: 6,
                local_addr: local.to_string(),
                local_port: port_from_dword(row.dwLocalPort),
                remote_addr: remote.to_string(),
                remote_port: port_from_dword(row.dwRemotePort),
                state: row.dwState,
                pid: row.dwOwningPid,
            });
        }
    }

    Ok(out)
}

/// Own TCP listeners on a given port (used by tests and the connection
/// manager's "which process owns this port" helper).
pub fn listening_on(port: u16) -> Vec<TcpConnection> {
    tcp_connections()
        .map(|rows| {
            rows.into_iter()
                .filter(|c| c.state == MIB_TCP_STATE_LISTEN && c.local_port == port)
                .collect()
        })
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn enumerates_endpoints_and_finds_our_own_listener() {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("bind loopback");
        let port = listener.local_addr().unwrap().port();
        let me = std::process::id();
        let rows = tcp_connections().expect("GetExtendedTcpTable");
        let hit = rows
            .iter()
            .find(|c| c.ip_version == 4 && c.local_port == port && c.pid == me)
            .unwrap_or_else(|| {
                panic!(
                    "own listener 127.0.0.1:{} (pid {}) missing from {} rows",
                    port,
                    me,
                    rows.len()
                )
            });
        assert_eq!(hit.state, MIB_TCP_STATE_LISTEN);
        assert!(hit.is_listening());
        assert_eq!(hit.local_addr, "127.0.0.1");
        assert_eq!(hit.state_label_zh(), "侦听");
        // The helper finds the same listener by port.
        assert!(listening_on(port).iter().any(|c| c.pid == me));
        drop(listener);
    }

    #[test]
    fn state_labels_and_port_conversion() {
        assert_eq!(tcp_state_label_zh(5), "已建立");
        assert_eq!(tcp_state_label_zh(11), "TIME_WAIT");
        assert_eq!(tcp_state_label_zh(999), "未知");
        // Network-order 80 (0x0050) appears as 0x5000 in the low word on LE.
        assert_eq!(port_from_dword(0x5000), 80);
        assert_eq!(port_from_dword(0xbb01), 443);
    }
}
