use rubato::{
    Resampler, SincFixedIn, SincInterpolationParameters, SincInterpolationType, WindowFunction,
};

const PCM_FRAME_SAMPLES: usize = 352 * 2;
type FramePcm = [i16; PCM_FRAME_SAMPLES];
const SAMPLE_RATE: u32 = 44100;

const RESAMPLE_CHUNK: usize = 512;

pub struct CapturePcmPipeline {
    resampler: Option<SincFixedIn<f32>>,
    in_l: Vec<f32>,
    in_r: Vec<f32>,
    pending: Vec<i16>,
}

impl CapturePcmPipeline {
    pub fn new(input_rate: u32) -> anyhow::Result<Self> {
        let resampler = if input_rate == SAMPLE_RATE {
            None
        } else {
            let params = SincInterpolationParameters {
                sinc_len: 256,
                f_cutoff: 0.95,
                interpolation: SincInterpolationType::Cubic,
                oversampling_factor: 256,
                window: WindowFunction::BlackmanHarris2,
            };
            let ratio = SAMPLE_RATE as f64 / input_rate as f64;
            Some(SincFixedIn::<f32>::new(
                ratio,
                2.0,
                params,
                RESAMPLE_CHUNK,
                2,
            )?)
        };
        Ok(Self {
            resampler,
            in_l: Vec::with_capacity(RESAMPLE_CHUNK * 2),
            in_r: Vec::with_capacity(RESAMPLE_CHUNK * 2),
            pending: Vec::with_capacity(PCM_FRAME_SAMPLES * 8),
        })
    }

    pub fn push_stereo(&mut self, l: f32, r: f32) -> anyhow::Result<()> {
        if self.resampler.is_none() {
            self.pending.push(f32_to_s16(l));
            self.pending.push(f32_to_s16(r));
            return Ok(());
        }
        self.in_l.push(l);
        self.in_r.push(r);
        if self.in_l.len() < RESAMPLE_CHUNK {
            return Ok(());
        }
        let resampler = self.resampler.as_mut().expect("resampler");
        let waves = [self.in_l.as_slice(), self.in_r.as_slice()];
        let out = resampler.process(&waves, None)?;
        self.in_l.clear();
        self.in_r.clear();
        for (&l, &r) in out[0].iter().zip(out[1].iter()) {
            self.pending.push(f32_to_s16(l));
            self.pending.push(f32_to_s16(r));
        }
        Ok(())
    }

    /// Drain a partial resampler chunk when WASAPI goes quiet (avoids stuck PCM in the 48 kHz path).
    pub fn flush_resampler_partial(&mut self) -> anyhow::Result<()> {
        let Some(resampler) = self.resampler.as_mut() else {
            return Ok(());
        };
        if self.in_l.is_empty() {
            return Ok(());
        }
        let waves = [self.in_l.as_slice(), self.in_r.as_slice()];
        let out = resampler.process_partial(Some(&waves), None)?;
        self.in_l.clear();
        self.in_r.clear();
        for (&l, &r) in out[0].iter().zip(out[1].iter()) {
            self.pending.push(f32_to_s16(l));
            self.pending.push(f32_to_s16(r));
        }
        Ok(())
    }

    pub fn pending_sample_count(&self) -> usize {
        self.pending.len() + self.in_l.len() + self.in_r.len()
    }

    /// True when PCM is still inside the pipeline (including an unfilled resampler chunk).
    pub fn has_audio_buffered(&self) -> bool {
        if !self.pending.is_empty() {
            return true;
        }
        if self.resampler.is_some() && (!self.in_l.is_empty() || !self.in_r.is_empty()) {
            return true;
        }
        false
    }

    pub fn drain_frames(&mut self) -> Vec<FramePcm> {
        let mut frames = Vec::new();
        while self.pending.len() >= PCM_FRAME_SAMPLES {
            let mut frame = [0i16; PCM_FRAME_SAMPLES];
            let chunk = self.pending.drain(0..PCM_FRAME_SAMPLES);
            for (dst, src) in frame.iter_mut().zip(chunk) {
                *dst = src;
            }
            frames.push(frame);
        }
        frames
    }
}

pub(crate) fn f32_to_s16(v: f32) -> i16 {
    (v.clamp(-1.0, 1.0) * i16::MAX as f32) as i16
}

#[cfg(test)]
mod tests {
    use super::*;

    const STEREO_PAIRS_PER_FRAME: usize = PCM_FRAME_SAMPLES / 2;

    #[test]
    fn f32_to_s16_clamps_and_quantizes() {
        assert_eq!(f32_to_s16(0.0), 0);
        assert_eq!(f32_to_s16(1.0), i16::MAX);
        assert_eq!(f32_to_s16(-1.0), i16::MIN + 1);
        assert_eq!(f32_to_s16(2.0), i16::MAX);
        assert_eq!(f32_to_s16(-2.0), i16::MIN + 1);
    }

    #[test]
    fn pipeline_44100_emits_one_frame_after_352_stereo_pairs() {
        let mut p = CapturePcmPipeline::new(SAMPLE_RATE).expect("pipeline");
        for _ in 0..STEREO_PAIRS_PER_FRAME - 1 {
            p.push_stereo(0.25, -0.25).expect("push");
        }
        assert!(p.drain_frames().is_empty());

        p.push_stereo(0.5, 0.5).expect("push");
        let frames = p.drain_frames();
        assert_eq!(frames.len(), 1);
        assert_eq!(frames[0].len(), PCM_FRAME_SAMPLES);
    }

    #[test]
    fn pipeline_44100_leaves_partial_frame_in_pending() {
        let mut p = CapturePcmPipeline::new(SAMPLE_RATE).expect("pipeline");
        let half = STEREO_PAIRS_PER_FRAME / 2;
        for i in 0..STEREO_PAIRS_PER_FRAME + half {
            let v = (i as f32) * 0.001;
            p.push_stereo(v, v).expect("push");
        }
        let frames = p.drain_frames();
        assert_eq!(frames.len(), 1);
        assert!(p.drain_frames().is_empty());
    }

    #[test]
    fn pipeline_48000_resample_produces_frames_near_target_rate() {
        let input_rate = 48_000u32;
        let mut p = CapturePcmPipeline::new(input_rate).expect("pipeline");

        let chunks = 10usize;
        for _ in 0..chunks {
            for _ in 0..RESAMPLE_CHUNK {
                p.push_stereo(0.1, -0.1).expect("push");
            }
        }

        let frames = p.drain_frames();
        let _out_stereo_pairs: usize = frames.iter().map(|f| f.len() / 2).sum();
        let expected_pairs = ((chunks * RESAMPLE_CHUNK) as f64 * SAMPLE_RATE as f64
            / input_rate as f64)
            .round() as usize;
        let frames_from_pairs = expected_pairs / STEREO_PAIRS_PER_FRAME;
        assert!(
            frames.len() >= frames_from_pairs.saturating_sub(1),
            "got {} frames, expected about {}",
            frames.len(),
            frames_from_pairs
        );
        assert!(
            frames.len() <= frames_from_pairs + 2,
            "got {} frames, expected about {}",
            frames.len(),
            frames_from_pairs
        );
    }
}
