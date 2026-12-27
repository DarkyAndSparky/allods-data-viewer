//! Ogg Vorbis files from FSB5 Vorbis streams, without re-encoding.
//!
//! FMOD keeps only the audio packets; the identification and comment headers are rebuilt
//! here (block sizes 256 and 2048, see `docs/formats/vorbis-fsb.md`) and the setup packet comes
//! from the built-in table. The result is the original Vorbis data in an Ogg container.

use crate::error::{Error, Result};

/// CRC of an Ogg page (polynomial 0x04C11DB7, not reflected, initial value 0).
fn page_crc(data: &[u8]) -> u32 {
    let mut crc = 0u32;
    for &b in data {
        crc ^= u32::from(b) << 24;
        for _ in 0..8 {
            crc = if crc & 0x8000_0000 != 0 {
                (crc << 1) ^ 0x04C1_1DB7
            } else {
                crc << 1
            };
        }
    }
    crc
}

struct Pages {
    out: Vec<u8>,
    serial: u32,
    seq: u32,
}

impl Pages {
    /// Writes one page holding whole packets.
    fn page(&mut self, packets: &[&[u8]], granule: i64, flags: u8) -> Result<()> {
        let mut lacing: Vec<u8> = Vec::new();
        for p in packets {
            let mut n = p.len();
            while n >= 255 {
                lacing.push(255);
                n -= 255;
            }
            lacing.push(n as u8);
        }
        if lacing.len() > 255 {
            return Err(Error::format("ogg: packet is too large for one page"));
        }
        let start = self.out.len();
        self.out.extend_from_slice(b"OggS");
        self.out.push(0);
        self.out.push(flags);
        self.out.extend_from_slice(&granule.to_le_bytes());
        self.out.extend_from_slice(&self.serial.to_le_bytes());
        self.out.extend_from_slice(&self.seq.to_le_bytes());
        self.out.extend_from_slice(&[0; 4]);
        self.out.push(lacing.len() as u8);
        self.out.extend_from_slice(&lacing);
        for p in packets {
            self.out.extend_from_slice(p);
        }
        let crc = page_crc(&self.out[start..]);
        self.out[start + 22..start + 26].copy_from_slice(&crc.to_le_bytes());
        self.seq += 1;
        Ok(())
    }
}

/// Builds an Ogg Vorbis file from an FSB Vorbis stream (packets with 16-bit length prefixes).
///
/// # Errors
/// Fails for a damaged setup or stream, or when no audio packet can be read.
pub fn vorbis_ogg(
    setup: &[u8],
    channels: usize,
    rate: u32,
    data: &[u8],
    total_samples: u64,
) -> Result<Vec<u8>> {
    let dec = crate::vorbis::Decoder::new(setup, channels)?;
    let mut ident = vec![1];
    ident.extend_from_slice(b"vorbis");
    ident.extend_from_slice(&0u32.to_le_bytes());
    ident.push(u8::try_from(channels).map_err(|_| Error::format("too many channels"))?);
    ident.extend_from_slice(&rate.to_le_bytes());
    ident.extend_from_slice(&[0; 12]);
    ident.push(0xB8); // log2(2048) << 4 | log2(256)
    ident.push(1);
    let mut comment = vec![3];
    comment.extend_from_slice(b"vorbis");
    let vendor = b"Allods Data Viewer";
    comment.extend_from_slice(&(vendor.len() as u32).to_le_bytes());
    comment.extend_from_slice(vendor);
    comment.extend_from_slice(&0u32.to_le_bytes());
    comment.push(1);

    let mut packets: Vec<(&[u8], bool)> = Vec::new();
    let mut pos = 0usize;
    while pos + 2 <= data.len() {
        let size = usize::from(u16::from_le_bytes([data[pos], data[pos + 1]]));
        pos += 2;
        if size == 0 || size == 0xFFFF || pos + size > data.len() {
            break;
        }
        let pkt = &data[pos..pos + size];
        pos += size;
        packets.push((pkt, dec.packet_is_long(pkt)?));
    }
    if packets.is_empty() {
        return Err(Error::format("ogg: the stream has no audio packets"));
    }

    let mut w = Pages {
        out: Vec::new(),
        serial: 0x4144_5601,
        seq: 0,
    };
    w.page(&[&ident], 0, 2)?;
    w.page(&[&comment, setup], 0, 0)?;
    let total = i64::try_from(total_samples).unwrap_or(i64::MAX);
    let mut granule = 0i64;
    let mut before;
    let mut prev: Option<bool> = None;
    let mut batch: Vec<&[u8]> = Vec::new();
    let mut lace = 0usize;
    let last = packets.len() - 1;
    for (i, (pkt, long)) in packets.iter().enumerate() {
        before = granule;
        if let Some(p) = prev {
            let (a, b) = (if p { 512 } else { 64 }, if *long { 512 } else { 64 });
            granule += a + b;
        }
        prev = Some(*long);
        let need = pkt.len() / 255 + 1;
        if lace + need > 255 {
            w.page(&batch, before, 0)?;
            batch.clear();
            lace = 0;
        }
        batch.push(pkt);
        lace += need;
        if i == last {
            let g = if total > 0 {
                granule.min(total)
            } else {
                granule
            };
            w.page(&batch, g, 4)?;
        } else if lace >= 200 {
            w.page(&batch, granule, 0)?;
            batch.clear();
            lace = 0;
        }
    }
    Ok(w.out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn page_crc_matches_a_known_value() {
        // CRC-32/OGG ("123456789") = 0x89A1897F is the check value of the non-reflected variant.
        assert_eq!(page_crc(b"123456789"), 0x89A1_897F);
    }

    #[test]
    fn pages_carry_a_valid_header() {
        let mut w = Pages {
            out: Vec::new(),
            serial: 1,
            seq: 0,
        };
        w.page(&[&[1, 2, 3]], 7, 2).expect("page");
        assert_eq!(&w.out[..4], b"OggS");
        assert_eq!(w.out[26], 1);
        assert_eq!(w.out[27], 3);
        let mut copy = w.out.clone();
        copy[22..26].fill(0);
        assert_eq!(
            u32::from_le_bytes(w.out[22..26].try_into().expect("4")),
            page_crc(&copy)
        );
    }
}
