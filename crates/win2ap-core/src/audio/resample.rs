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
                interpolation: SincInterpolationType::Linear,
                oversampling_factor: 256,
                window: WindowFunction::BlackmanHarris2,
            };
            let ratio = SAMPLE_RATE as f64 / input_rate as f64;
            Some(SincFixedIn::<f32>::new(ratio, 2.0, params, RESAMPLE_CHUNK, 2)?)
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
        for i in 0..out[0].len() {
            self.pending.push(f32_to_s16(out[0][i]));
            self.pending.push(f32_to_s16(out[1][i]));
        }
        Ok(())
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