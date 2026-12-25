//! Cameras, by VISCA over IP (UDP): recalling a preset.
use std::{net::UdpSocket, time::Duration};

/// `81 01 04 3F 02 pp FF`, wrapped with its kind, length and number.
pub fn recall(preset: u8, number: u32) -> Vec<u8> {
    let say = [0x81, 0x01, 0x04, 0x3f, 0x02, preset & 0x7f, 0xff];
    let mut out = vec![0x01, 0x00, 0x00, say.len() as u8];
    out.extend(number.to_be_bytes());
    out.extend(say);
    out
}

/// Ask a camera for a preset, and hear whether it took it.
pub fn go(address: &str, preset: u8, number: u32) -> Result<(), String> {
    let s = UdpSocket::bind(("0.0.0.0", 0)).map_err(|e| e.to_string())?;
    s.connect(address).map_err(|e| format!("{address}: {e}"))?;
    s.set_read_timeout(Some(Duration::from_millis(400))).map_err(|e| e.to_string())?;
    let mut buf = [0u8; 64];
    for _ in 0..3 {
        s.send(&recall(preset, number)).map_err(|e| format!("{address}: {e}"))?;
        while let Ok(n) = s.recv(&mut buf) {
            // An answer is `90 4y FF` (taken), `90 5y FF` (done) or `90 6y ee FF` (refused).
            match buf[..n].get(9).map(|b| b >> 4) { Some(4 | 5) => return Ok(()), Some(6) => return Err(format!("{address} has no preset {preset}.")), _ => {} }
        }
    }
    Err(format!("{address} doesn't answer. Check that it is on and that its address is right."))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_camera_that_answers_and_one_that_refuses() {
        let camera = UdpSocket::bind("127.0.0.1:0").unwrap();
        let at = camera.local_addr().unwrap().to_string();
        let t = std::thread::spawn(move || for answer in [&[0x90, 0x41, 0xff][..], &[0x90, 0x60, 0x02, 0xff]] {
            let mut b = [0u8; 64];
            let (n, who) = camera.recv_from(&mut b).unwrap();
            assert_eq!(b[..n], *[1, 0, 0, 7, 0, 0, 0, 9, 0x81, 1, 4, 0x3f, 2, 3, 0xff].as_slice());
            let mut a = vec![1, 0x11, 0, answer.len() as u8, 0, 0, 0, 9 - 8];
            a.push(0x90); a.extend(&answer[1..]);
            camera.send_to(&a, who).unwrap();
        });
        assert_eq!(go(&at, 3, 9), Ok(()));
        assert!(go(&at, 3, 9).unwrap_err().contains("no preset 3"));
        t.join().unwrap();
    }
}
