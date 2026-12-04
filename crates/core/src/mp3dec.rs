//! Decoding of MP3 frames to PCM, on top of the `symphonia-bundle-mp3` decoder (MPL-2.0).
//!
//! Used for the music of FSB4 banks, whose streams are plain MP3 frames (see `fsb4::mpeg_frames`).
//! Playing and saving the stream as MP3 does not need this module; it exists so that the same
//! stream can also be saved as WAV.

use crate::error::{Error, Result};
use crate::fsb::Pcm;
use std::io::Cursor;
use symphonia_bundle_mp3::{MpaDecoder, MpaReader};
use symphonia_core::codecs::CodecParameters;
use symphonia_core::codecs::audio::{AudioDecoder, AudioDecoderOptions};
use symphonia_core::formats::{FormatOptions, FormatReader, TrackType};
use symphonia_core::io::{MediaSourceStream, MediaSourceStreamOptions};

fn err(e: impl std::fmt::Display) -> Error {
    Error::format(format!("MP3 decoder: {e}"))
}

/// Decodes the MP3 file `mp3` to 16-bit PCM.
///
/// At most `max_frames` frames per channel are produced (the rest of the data is ignored), so a
/// wrong length in a header cannot make the output grow without bound. Every MPEG frame gives
/// the same number of samples, with no delay trimmed: a stream of `n` frames gives
/// `n * 1152` samples per channel (Layer III, MPEG 1).
///
/// # Errors
/// [`Error::Format`] when the data holds no audio or a frame cannot be decoded.
pub fn decode(mp3: &[u8], max_frames: usize) -> Result<Pcm> {
    let source = Cursor::new(mp3.to_vec());
    let mss = MediaSourceStream::new(Box::new(source), MediaSourceStreamOptions::default());
    let mut reader = MpaReader::try_new(mss, FormatOptions::default()).map_err(err)?;
    let params = match reader
        .first_track(TrackType::Audio)
        .and_then(|t| t.codec_params.clone())
    {
        Some(CodecParameters::Audio(p)) => p,
        _ => return Err(Error::format("MP3 decoder: no audio track")),
    };
    let mut options = AudioDecoderOptions::default();
    options.gapless = false;
    let mut decoder = MpaDecoder::try_new(&params, &options).map_err(err)?;
    let mut samples: Vec<i16> = Vec::new();
    let mut shape: Option<(u32, u32)> = None;
    let mut chunk: Vec<i16> = Vec::new();
    while let Some(packet) = reader.next_packet().map_err(err)? {
        let buf = decoder.decode(&packet).map_err(err)?;
        let spec = buf.spec();
        let this = (spec.rate(), spec.channels().count() as u32);
        if *shape.get_or_insert(this) != this {
            return Err(Error::format(
                "MP3 decoder: the format changes inside the stream",
            ));
        }
        buf.copy_to_vec_interleaved::<i16>(&mut chunk);
        samples.extend_from_slice(&chunk);
        if let Some((_, ch)) = shape
            && samples.len() / (ch as usize).max(1) >= max_frames
        {
            break;
        }
    }
    let (rate, channels) = shape.ok_or_else(|| Error::format("MP3 decoder: no audio frames"))?;
    samples.truncate(max_frames.saturating_mul(channels as usize));
    Ok(Pcm {
        rate,
        channels,
        samples,
    })
}
