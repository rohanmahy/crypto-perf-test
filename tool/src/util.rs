//! Small helpers shared by all modules (wasm-safe).

/// Random bytes from the OS (getrandom). Used for benchmark inputs and hybrid seeds.
pub fn random_bytes(n: usize) -> Vec<u8> {
    let mut v = vec![0u8; n];
    getrandom::fill(&mut v).expect("getrandom failed");
    v
}

pub fn hex(b: &[u8]) -> String {
    const H: &[u8; 16] = b"0123456789abcdef";
    let mut s = String::with_capacity(b.len() * 2);
    for &x in b {
        s.push(H[(x >> 4) as usize] as char);
        s.push(H[(x & 15) as usize] as char);
    }
    s
}

pub fn unhex(s: &str) -> Option<Vec<u8>> {
    if s.len() % 2 != 0 {
        return None;
    }
    let v = |c: u8| match c {
        b'0'..=b'9' => Some(c - b'0'),
        b'a'..=b'f' => Some(c - b'a' + 10),
        b'A'..=b'F' => Some(c - b'A' + 10),
        _ => None,
    };
    s.as_bytes().chunks(2).map(|p| Some(v(p[0])? << 4 | v(p[1])?)).collect()
}

/// Short hex preview for error messages.
pub fn short(b: &[u8]) -> String {
    if b.len() <= 24 {
        hex(b)
    } else {
        format!("{}..({} B)", hex(&b[..16]), b.len())
    }
}

/// ECDSA signature conversions between IEEE P1363 r||s and DER (for backends that need DER).
pub mod ecdsa_sig {
    /// Fixed-length r||s -> DER SEQUENCE { INTEGER r, INTEGER s }.
    pub fn p1363_to_der(sig: &[u8]) -> Option<Vec<u8>> {
        if sig.is_empty() || sig.len() % 2 != 0 {
            return None;
        }
        let (r, s) = sig.split_at(sig.len() / 2);
        let enc_int = |x: &[u8]| {
            let mut i = 0;
            while i + 1 < x.len() && x[i] == 0 {
                i += 1;
            }
            let x = &x[i..];
            let mut out = Vec::with_capacity(x.len() + 3);
            out.push(0x02);
            let pad = x[0] & 0x80 != 0;
            push_len(&mut out, x.len() + pad as usize);
            if pad {
                out.push(0);
            }
            out.extend_from_slice(x);
            out
        };
        let (ri, si) = (enc_int(r), enc_int(s));
        let mut out = Vec::with_capacity(ri.len() + si.len() + 4);
        out.push(0x30);
        push_len(&mut out, ri.len() + si.len());
        out.extend_from_slice(&ri);
        out.extend_from_slice(&si);
        Some(out)
    }

    fn push_len(out: &mut Vec<u8>, n: usize) {
        if n < 0x80 {
            out.push(n as u8);
        } else if n < 0x100 {
            out.push(0x81);
            out.push(n as u8);
        } else {
            out.push(0x82);
            out.push((n >> 8) as u8);
            out.push(n as u8);
        }
    }

    /// DER -> fixed-length r||s with each half `n` bytes.
    pub fn der_to_p1363(der: &[u8], n: usize) -> Option<Vec<u8>> {
        let mut p = 0;
        let rd = |p: &mut usize| -> Option<usize> {
            let b = *der.get(*p)?;
            *p += 1;
            if b < 0x80 {
                Some(b as usize)
            } else {
                let k = (b & 0x7f) as usize;
                let mut l = 0usize;
                for _ in 0..k {
                    l = l << 8 | *der.get(*p)? as usize;
                    *p += 1;
                }
                Some(l)
            }
        };
        if *der.get(p)? != 0x30 {
            return None;
        }
        p += 1;
        let _seq = rd(&mut p)?;
        let mut out = Vec::with_capacity(2 * n);
        for _ in 0..2 {
            if *der.get(p)? != 0x02 {
                return None;
            }
            p += 1;
            let l = rd(&mut p)?;
            let mut x = der.get(p..p + l)?;
            p += l;
            while x.len() > 1 && x[0] == 0 {
                x = &x[1..];
            }
            if x.len() > n {
                return None;
            }
            out.extend(std::iter::repeat(0).take(n - x.len()));
            out.extend_from_slice(x);
        }
        Some(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hex_roundtrip() {
        assert_eq!(unhex("00ff10"), Some(vec![0, 255, 16]));
        assert_eq!(hex(&[0, 255, 16]), "00ff10");
        assert_eq!(unhex("0"), None);
    }

    #[test]
    fn der_roundtrip() {
        let mut sig = vec![0u8; 64];
        sig[0] = 0x80; // r needs a leading zero in DER
        sig[63] = 1; // s = 1
        let der = ecdsa_sig::p1363_to_der(&sig).unwrap();
        assert_eq!(der[..5], [0x30, 0x26, 0x02, 0x21, 0x00]);
        assert_eq!(ecdsa_sig::der_to_p1363(&der, 32).unwrap(), sig);
        // P-521: 132-byte r||s gives a long-form length.
        let sig = vec![1u8; 132];
        let der = ecdsa_sig::p1363_to_der(&sig).unwrap();
        assert_eq!(der[1], 0x81);
        assert_eq!(ecdsa_sig::der_to_p1363(&der, 66).unwrap(), sig);
    }
}
