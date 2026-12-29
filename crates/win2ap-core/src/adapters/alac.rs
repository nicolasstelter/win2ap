use alac::{Decoder, StreamInfo};
use iopp_ap::alac::{AlacError, Decode};
use iopp_ap::wasapi::{FramePcm, PCM_FRAME_SAMPLES};

/// Apple ALAC SDP fmtp for 44100 Hz stereo 16-bit, 352 frames (RAOP default).
const DEFAULT_FMTP: &str = "352 0 16 40 10 14 2 255 0 0 44100";

pub struct AlacCodec {
    decoder: Decoder,
}

impl AlacCodec {
    pub fn new() -> Result<Self, String> {
        let info =
            StreamInfo::from_sdp_format_parameters(DEFAULT_FMTP).map_err(|e| e.to_string())?;
        Ok(Self {
            decoder: Decoder::new(info),
        })
    }
}

impl Decode for AlacCodec {
    fn decode(&mut self, payload: &[u8]) -> Result<FramePcm, AlacError> {
        let mut out = [0i16; PCM_FRAME_SAMPLES];
        let decoded = self
            .decoder
            .decode_packet(payload, &mut out)
            .map_err(|e| AlacError::adapter(e.to_string()))?;
        if decoded.len() != PCM_FRAME_SAMPLES {
            return Err(AlacError::BadLength);
        }
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decode_rejects_empty_payload() {
        let mut codec = AlacCodec::new().unwrap();
        assert!(codec.decode(&[]).is_err());
    }
}
