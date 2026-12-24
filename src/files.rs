use super::*;
use std::io::{self, Write};
#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub enum Encoding {
    #[default]
    Utf8,
    Bom,
    Little,
    Big,
}
impl Encoding {
    pub fn label(self) -> &'static str {
        match self {
            Self::Utf8 => "UTF-8",
            Self::Bom => "UTF-8 BOM",
            Self::Little => "UTF-16 LE",
            Self::Big => "UTF-16 BE",
        }
    }
}
#[derive(Clone, Copy, Default)]
pub struct Format {
    pub enc: Encoding,
    pub lf: bool,
}
pub fn decode(bytes: &[u8]) -> Option<(String, Format)> {
    use Encoding::*;
    let (s, enc) = if bytes.starts_with(&[255, 254]) || bytes.starts_with(&[254, 255]) {
        if !bytes.len().is_multiple_of(2) {
            return None;
        }
        let le = bytes[0] == 255;
        let words = bytes[2..]
            .as_chunks::<2>()
            .0
            .iter()
            .map(|p| {
                if le {
                    u16::from_le_bytes([p[0], p[1]])
                } else {
                    u16::from_be_bytes([p[0], p[1]])
                }
            })
            .collect::<Vec<_>>();
        (
            String::from_utf16(&words).ok()?,
            if le { Little } else { Big },
        )
    } else {
        let s = std::str::from_utf8(bytes).ok()?;
        match s.strip_prefix('\u{feff}') {
            Some(x) => (x.to_owned(), Bom),
            None => (s.to_owned(), Utf8),
        }
    };
    if s.contains('\0') {
        return None;
    }
    let lf = s.contains('\n') && !s.contains("\r\n");
    Some((s, Format { enc, lf }))
}
pub fn encode(s: &str, fmt: Format) -> Vec<u8> {
    let mut s = s.replace("\r\n", "\n").replace('\r', "\n");
    if !fmt.lf {
        s = s.replace('\n', "\r\n")
    }
    match fmt.enc {
        Encoding::Utf8 => s.into_bytes(),
        Encoding::Bom => [&[239, 187, 191][..], s.as_bytes()].concat(),
        e => std::iter::once(0xfeff)
            .chain(s.encode_utf16())
            .flat_map(|u| {
                if e == Encoding::Little {
                    u.to_le_bytes()
                } else {
                    u.to_be_bytes()
                }
            })
            .collect(),
    }
}
pub fn write(path: &Path, b: &[u8]) -> io::Result<()> {
    let tmp = path.with_file_name(format!(".tafla-{}-{}.tmp", std::process::id(), unsafe {
        GetTickCount64()
    }));
    let mut f = fs::OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(&tmp)?;
    let result = (|| {
        f.write_all(b)?;
        f.sync_all()?;
        drop(f);
        unsafe {
            let old = wide(path);
            let new = wide(&tmp);
            let ok = if path.try_exists()? {
                ReplaceFileW(old.as_ptr(), new.as_ptr(), null(), 0, null(), null())
            } else {
                MoveFileW(new.as_ptr(), old.as_ptr())
            };
            if ok == 0 {
                return Err(io::Error::last_os_error());
            }
        }
        Ok(())
    })();
    if result.is_err() {
        let _ = fs::remove_file(tmp);
    }
    result
}
pub fn stamp(path: &Path) -> Option<(u64, std::time::SystemTime)> {
    let m = path.metadata().ok()?;
    Some((m.len(), m.modified().ok()?))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn roundtrip() {
        for enc in [
            Encoding::Utf8,
            Encoding::Bom,
            Encoding::Little,
            Encoding::Big,
        ] {
            for lf in [true, false] {
                let b = encode("Łódź 🦀\n世界\n", Format { enc, lf });
                let (s, f) = decode(&b).unwrap();
                assert_eq!(f.enc, enc);
                assert_eq!(lf, f.lf);
                assert_eq!(b, encode(&s, f))
            }
        }
    }
    #[test]
    fn reject_binary() {
        for b in [&[0u8, 14][..], &[255, 254, 1], &[0xff], &[254, 255, 216, 0]] {
            assert!(decode(b).is_none())
        }
    }
    #[test]
    fn save_twice() {
        let p = std::env::temp_dir().join(format!("tafla-test-{}.txt", std::process::id()));
        assert!(!p.exists());
        write(&p, b"first").unwrap();
        write(&p, b"second").unwrap();
        assert_eq!(fs::read(&p).unwrap(), b"second");
        fs::remove_file(p).unwrap();
    }
}
