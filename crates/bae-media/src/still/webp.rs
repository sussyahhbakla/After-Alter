//! An animated WebP is one pass of the animation. Seek backwards by restarting
//! the decoder, which composites partial frames and applies disposal for us.
use super::*;
use image_webp::WebPDecoder;
use std::io::SeekFrom;

struct Animation {
    info: MediaInfo,
    decoder: WebPDecoder<Input>,
    step: u32,
    start: u64,
    end: u64,
    data: Vec<u8>,
}

pub(super) fn open(
    path: &Path,
    decoder: WebPDecoder<Input>,
    mut video: VideoInfo,
) -> Result<Box<dyn MediaSource>, MediaError> {
    // Find the coarsest exact frame clock from ANMF durations. Read only the
    // chunk headers. Numbered input files still support explicit sequences.
    let timing = || -> std::io::Result<(u32, u64)> {
        let mut file = BufReader::new(File::open(path)?);
        file.seek(SeekFrom::Start(12))?;
        let (mut step, mut total, mut count) = (0u32, 0u64, 0);
        while count < decoder.num_frames() {
            let mut chunk = [0; 8];
            file.read_exact(&mut chunk)?;
            let n = u32::from_le_bytes(chunk[4..].try_into().unwrap());
            let next = file.stream_position()? + u64::from(n) + u64::from(n & 1);
            if &chunk[..4] == b"ANMF" && n >= 16 {
                let mut header = [0; 16];
                file.read_exact(&mut header)?;
                let mut d = delay(u32::from_le_bytes(header[12..].try_into().unwrap()) & 0xffffff);
                total += u64::from(d);
                while d != 0 {
                    (step, d) = (d, step % d);
                }
                count += 1;
            }
            file.seek(SeekFrom::Start(next))?;
        }
        Ok((step, total))
    };
    let (step, total) = timing().map_err(|e| MediaError::decode(path, e))?;
    video.frame_rate = Some(crate::FrameRate::new(1000, step));
    video.frame_count = Some(total / u64::from(step));
    let mut info = StillSource::new(path, "webp", StillCodec::WebP, video).info;
    info.kind = MediaKind::Movie;
    Ok(Box::new(Animation {
        info,
        decoder,
        step,
        start: 0,
        end: 0,
        data: Vec::new(),
    }))
}

fn delay(ms: u32) -> u32 {
    if ms == 0 { 100 } else { ms }
}

impl MediaSource for Animation {
    fn info(&self) -> &MediaInfo {
        &self.info
    }
    fn decode_cpu(&mut self, request: &FrameRequest) -> Result<CpuFrame, MediaError> {
        crate::source::check_index(&self.info, request.index)?;
        let at = request.index as u64;
        let err = |e| MediaError::decode(&self.info.path, e);
        if at < self.start {
            self.decoder = WebPDecoder::new(Input::open(&self.info.path)?).map_err(err)?;
            self.end = 0;
        }
        if self.end == 0 {
            // Without a clear color the decoder ignores ANMF disposal.
            self.decoder.set_background_color([0; 4]).map_err(err)?;
        }
        let video = self.info.video.as_ref().unwrap();
        self.data
            .resize(self.decoder.output_buffer_size().unwrap(), 0);
        while at >= self.end {
            let ms = self.decoder.read_frame(&mut self.data).map_err(err)?;
            self.start = self.end;
            self.end += u64::from(delay(ms) / self.step);
        }
        let data = if self.decoder.has_alpha() {
            self.data.clone()
        } else {
            self.data
                .as_chunks::<3>()
                .0
                .iter()
                .flat_map(|&[r, g, b]| [r, g, b, 255])
                .collect()
        };
        Ok(CpuFrame {
            width: video.width,
            height: video.height,
            format: PixelFormat::Rgba8,
            data,
            alpha: video.alpha,
            color: video.color.clone(),
            pixel_aspect: video.pixel_aspect,
        })
    }
}
