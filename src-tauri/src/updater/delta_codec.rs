use anyhow::{Context, Result, ensure};
use flate2::read::GzDecoder;
use std::io::Read;

fn word(input: &mut impl Read) -> Result<usize> {
    let mut bytes = [0; 4];
    input.read_exact(&mut bytes)?;
    Ok(u32::from_le_bytes(bytes) as usize)
}

pub fn apply(base: &[u8], patch: &[u8], size: usize) -> Result<Vec<u8>> {
    let mut input = GzDecoder::new(patch);
    let mut magic = [0; 4];
    input.read_exact(&mut magic)?;
    ensure!(&magic == b"BXD1", "差分包格式错误");
    let mut out = Vec::with_capacity(size);
    let mut tag = [0];
    let mut count = 0usize;
    while input.read(&mut tag)? != 0 {
        count += 1;
        ensure!(count <= size / 128 + 1, "差分指令过多");
        let len = word(&mut input)?;
        ensure!(
            (1..=65536).contains(&len) && len <= size - out.len(),
            "差分指令长度无效"
        );
        match tag[0] {
            0 => {
                let pos = out.len();
                out.resize(pos + len, 0);
                input.read_exact(&mut out[pos..])?;
            }
            1 => {
                let pos = word(&mut input)?;
                out.extend_from_slice(
                    base.get(pos..pos.checked_add(len).context("offset overflow")?)
                        .context("差分基准范围无效")?,
                );
            }
            _ => anyhow::bail!("差分指令无效"),
        }
    }
    ensure!(out.len() == size, "差分还原长度不符");
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    fn patch(bytes: &[u8]) -> Vec<u8> {
        let mut z = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
        z.write_all(bytes).expect("valid test fixture");
        z.finish().expect("valid test fixture")
    }
    #[test]
    fn bounds_and_copy() {
        let p = patch(b"BXD1\x01\x03\0\0\0\x01\0\0\0");
        assert_eq!(apply(b"base", &p, 3).expect("valid test fixture"), b"ase");
        assert!(apply(b"x", &p, 3).is_err());
        assert!(apply(b"base", &p, 2).is_err());
        assert!(apply(b"base", &p, 4).is_err());
        assert!(apply(b"", &patch(b"BXD1\0\x04\0\0\0bad"), 4).is_err());
    }
}
