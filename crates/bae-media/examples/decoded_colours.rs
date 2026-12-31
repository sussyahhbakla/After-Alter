//! Prints what this system's decoders make of movies, to compare systems:
//!
//! ```sh
//! cargo run --release -p bae-media --example decoded_colours -- <movie>… > this-system.txt
//! ```
//!
//! For each movie its description, then for the first, the middle and the last
//! frame the mean colour of each field of a 4 × 4 grid, in 255ths. The numbers
//! are what the render gets: full-range R'G'B' in the movie's own colour space.

use bae_media::{FrameRequest, MediaFormats, OpenOptions};

fn main() {
    let formats = MediaFormats::builtin();
    for path in std::env::args_os().skip(1).map(std::path::PathBuf::from) {
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        let mut source = match formats.open(&path, &OpenOptions::default()) {
            Ok(source) => source,
            Err(error) => {
                println!("{name}: cannot be opened: {error}");
                continue;
            }
        };
        let info = source.info().clone();
        let Some(video) = info.video else {
            println!("{name}: no picture");
            continue;
        };
        let rate = video.frame_rate.map_or(0.0, |r| r.as_f64());
        let count = video.frame_count.unwrap_or(1);
        println!(
            "{name}: {} {}×{} {rate:.3}/s {count} frames {} bits {:?} {:?} {:?} {:?}",
            video.codec,
            video.width,
            video.height,
            video.bit_depth,
            video.color.primaries,
            video.color.transfer,
            video.color.matrix,
            video.color.range,
        );
        let last = count.saturating_sub(1) as i64;
        for index in [0, last / 2, last] {
            let frame = match source.decode_cpu(&FrameRequest::new(index)) {
                Ok(frame) => frame,
                Err(error) => {
                    println!("{name} {index}: {error}");
                    continue;
                }
            };
            let mut fields = String::new();
            for row in 0..4 {
                for column in 0..4 {
                    let range = |i: u32, size: u32| i * size / 4..(i + 1) * size / 4;
                    let (mut sum, mut n) = ([0.0_f64; 4], 0.0);
                    for y in range(row, frame.height) {
                        for x in range(column, frame.width) {
                            let pixel = frame.pixel_f32(x, y);
                            for (s, v) in sum.iter_mut().zip(pixel) {
                                *s += f64::from(v);
                            }
                            n += 1.0;
                        }
                    }
                    let [r, g, b, a] = sum.map(|s| 255.0 * s / f64::max(n, 1.0));
                    fields += &format!(" {r:.2},{g:.2},{b:.2},{a:.2}");
                }
            }
            println!("{name} {index}:{fields}");
        }
    }
}
