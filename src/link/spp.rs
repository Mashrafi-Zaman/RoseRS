//! RFCOMM (Bluetooth serial port) link over Winsock.

use std::mem::{size_of, zeroed};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use windows_sys::core::GUID;
use windows_sys::Win32::Devices::Bluetooth::{AF_BTH, BTHPROTO_RFCOMM, SOCKADDR_BTH};
use windows_sys::Win32::Networking::WinSock::*;

use super::{OnData, Pipe};

const CONTROL: GUID = GUID::from_u128(0x0cf12d31_fac3_4553_bd80_d6832e7b3931);

pub struct Spp {
    sock: SOCKET,
    closed: Arc<AtomicBool>,
}

fn error_text(code: i32) -> String {
    match code {
        WSAETIMEDOUT | WSAEHOSTDOWN | WSAEHOSTUNREACH => {
            "The device did not answer. Check that it is on and nearby.".into()
        }
        WSAECONNREFUSED | WSAEADDRINUSE | WSAEACCES => {
            format!("The control channel is busy ({code}). Close the ROSELINK app here and on your phone.")
        }
        WSASERVICE_NOT_FOUND | WSAEADDRNOTAVAIL => {
            "This device has no control channel. Check the selected model.".into()
        }
        WSAENETDOWN | WSAEAFNOSUPPORT => "Bluetooth is turned off".into(),
        c => format!("Bluetooth connection failed (error {c})"),
    }
}

pub fn open(mac: u64, mut on_data: OnData) -> Result<Spp, String> {
    unsafe {
        let mut wsa: WSADATA = zeroed();
        if WSAStartup(0x0202, &mut wsa) != 0 {
            return Err("Windows networking is not available".into());
        }
        let sock = socket(AF_BTH as i32, SOCK_STREAM, BTHPROTO_RFCOMM as i32);
        if sock == INVALID_SOCKET {
            return Err(error_text(WSAGetLastError()));
        }
        let addr = SOCKADDR_BTH {
            addressFamily: AF_BTH,
            btAddr: mac,
            serviceClassId: CONTROL,
            port: 0,
        };
        let ok = connect(
            sock,
            &addr as *const SOCKADDR_BTH as *const SOCKADDR,
            size_of::<SOCKADDR_BTH>() as i32,
        );
        if ok != 0 {
            let e = WSAGetLastError();
            closesocket(sock);
            return Err(error_text(e));
        }
        let closed = Arc::new(AtomicBool::new(false));
        let flag = closed.clone();
        std::thread::spawn(move || {
            let mut buf = [0u8; 1024];
            loop {
                let n = recv(sock, buf.as_mut_ptr(), buf.len() as i32, 0);
                if n <= 0 {
                    break;
                }
                on_data(Some(&buf[..n as usize]));
            }
            if !flag.load(Ordering::Relaxed) {
                on_data(None);
            }
        });
        Ok(Spp { sock, closed })
    }
}

impl Pipe for Spp {
    fn write(&mut self, data: &[u8]) -> Result<(), String> {
        let mut at = 0;
        while at < data.len() {
            let n = unsafe {
                send(self.sock, data[at..].as_ptr(), (data.len() - at) as i32, 0)
            };
            if n <= 0 {
                return Err("The device closed the connection".into());
            }
            at += n as usize;
        }
        Ok(())
    }

    fn close(&mut self) {
        if !self.closed.swap(true, Ordering::Relaxed) {
            unsafe {
                shutdown(self.sock, SD_BOTH);
                closesocket(self.sock);
            }
        }
    }
}

impl Drop for Spp {
    fn drop(&mut self) {
        self.close();
    }
}
