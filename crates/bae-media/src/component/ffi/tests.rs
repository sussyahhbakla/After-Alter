use super::*;
use std::fmt::Write as _;
use std::io::Write as _;
use std::path::PathBuf;
use std::process::{Command, Stdio};

/// Libraries with the names of FFmpeg's, `majors` of them and nothing behind their functions, in
/// `folder`/lib. `release` tells them apart.
fn stand_ins(folder: &Path, majors: [u32; 4], release: &str) {
    let lib = folder.join("lib");
    std::fs::create_dir_all(&lib).unwrap();
    let mut before: Vec<PathBuf> = Vec::new();
    for ((name, version, functions), major) in LIBRARIES.into_iter().zip(majors) {
        let mut code = format!("unsigned {version}(void) {{ return {major} << 16; }}\n");
        if name == "avutil" {
            let release = format!("{{ return \"{release}\"; }}");
            writeln!(code, "const char *av_version_info(void) {release}").unwrap();
        }
        for function in functions {
            writeln!(code, "void *{function}(void) {{ return 0; }}").unwrap();
        }
        let (source, file) = (folder.join("a.c"), format!("lib{name}.so.{major}"));
        std::fs::write(&source, code).unwrap();
        let made = Command::new("cc")
            .args(["-shared", "-fPIC", "-Wl,--no-as-needed"])
            .arg(format!("-Wl,-soname,{file}"))
            .args([&source, Path::new("-o"), &lib.join(&file)])
            .args(&before)
            .status();
        assert!(made.unwrap().success());
        before.push(lib.join(file));
    }
}

/// Runs in a process of its own, under another name: what it loads has the names of the real
/// libraries, and it looks for them beside the program.
#[test]
fn the_first_whole_set_is_taken_and_none_is_mixed() {
    /// The library that is loaded before, if any.
    const HELD: &str = "BAE_TEST_FFMPEG_HELD";
    const SEVEN: [u32; 4] = [59, 5, 61, 61];
    const EIGHT: [u32; 4] = [60, 6, 62, 62];
    const NINE: [u32; 4] = [61, 7, 63, 63];
    if let Some(held) = std::env::var_os(HELD) {
        // SAFETY: made below, or nothing.
        let _held = unsafe { Library::new(held) };
        match find() {
            Ok(api) => println!("found {}", api.description()),
            Err(problem) => println!("none: {problem}"),
        }
        return;
    }
    let test = std::env::current_exe().unwrap();
    let dir = tempfile::tempdir_in(test.parent().unwrap()).unwrap();
    let (named, home) = (dir.path().join("named"), dir.path().join("home"));
    let (program, shipped) = (dir.path().join("bae"), dir.path().join("ffmpeg"));
    let own = home.join("data/Decoders/ffmpeg");
    std::fs::hard_link(&test, &program).unwrap();
    let look = |ffmpeg: &Path, held: &Path| {
        let name = "component::ffi::tests::the_first_whole_set_is_taken_and_none_is_mixed";
        let out = Command::new(&program)
            .args([name, "--exact", "--nocapture"])
            .env("BAE_FFMPEG", ffmpeg)
            .env("BAE_HOME", &home)
            .env(HELD, held)
            .output()
            .unwrap();
        assert!(out.status.success());
        String::from_utf8_lossy(&out.stdout).into_owned()
    };
    let nothing = dir.path();

    // One BAE does not know, one that is not whole, and the one beside the program.
    stand_ins(&named, SEVEN, "a 7");
    stand_ins(&own, EIGHT, "an 8 of the user");
    std::fs::remove_file(own.join("lib/libavformat.so.62")).unwrap();
    stand_ins(&shipped, NINE, "a 9 that came along");
    let said = look(&named, nothing);
    assert!(said.contains("found FFmpeg a 9 that came along"), "{said}");
    assert!(said.contains("/ffmpeg/lib/libavcodec.so.63"), "{said}");

    // The user's before it, and before that the one that is named: by its folder or its program.
    stand_ins(&own, EIGHT, "an 8 of the user");
    let said = look(&named, nothing);
    assert!(said.contains("found FFmpeg an 8 of the user"), "{said}");
    stand_ins(&named, NINE, "a 9 of that name");
    for name in ["", "bin/ffmpeg", "ffmpeg"] {
        let said = look(&named.join(name), nothing);
        assert!(said.contains("found FFmpeg a 9 of that name"), "{said}");
    }

    // The others of a set would work with the library that is loaded already, not with theirs.
    let held = own.join("lib/libavutil.so.60");
    std::fs::remove_dir_all(&named).unwrap();
    stand_ins(&named, EIGHT, "an 8 of that name");
    let said = look(&named, &held);
    assert!(said.contains("found FFmpeg an 8 of the user"), "{said}");
    std::fs::remove_file(own.join("lib/libavformat.so.62")).unwrap();
    let said = look(&named, &held);
    assert!(said.contains("found FFmpeg a 9 that came along"), "{said}");
}

/// Compares everything above with FFmpeg's own headers: run it before a version is added to
/// [`MAJORS`], with `BAE_FFMPEG_INCLUDE=<folder>:<folder>…` (of an installation, or its source).
#[test]
#[ignore = "needs the headers of FFmpeg: BAE_FFMPEG_INCLUDE"]
fn the_structures_are_those_of_the_headers() {
    fn size<S, F>(_: fn(&S) -> &F) -> usize {
        size_of::<F>()
    }
    let mut code = String::from(
        "#include <stddef.h>\n#include <errno.h>\n\
         #define CUDA_VERSION 1\n\
         typedef void *CUcontext, *CUstream, *CUdeviceptr, *CUarray;\n\
         typedef struct { int unused; } CUDA_ARRAY3D_DESCRIPTOR;\n\
         #include <libavformat/avformat.h>\n#include <libavcodec/avcodec.h>\n\
         #include <libavutil/pixdesc.h>\n#include <libavutil/hwcontext.h>\n\
         #include <libavutil/hwcontext_cuda.h>\n#include <libswresample/swresample.h>\n",
    );
    let mut same = |of: String, value: i128| {
        writeln!(
            code,
            "_Static_assert({of} == {value}, \"{of} is not {value}\");"
        )
        .unwrap();
    };
    macro_rules! fields {
        ($($rust:ident = $c:ident { $($field:ident = $name:ident),* })*) => {$($(
            let (c, name) = (stringify!($c), stringify!($name));
            same(format!("offsetof({c}, {name})"), std::mem::offset_of!($rust, $field) as i128);
            same(format!("sizeof((({c} *)0)->{name})"), size(|s: &$rust| &s.$field) as i128);
        )*)*};
    }
    fields! {
        Rational = AVRational { num = num, den = den }
        Interrupt = AVIOInterruptCB { callback = callback, opaque = opaque }
        Input = AVInputFormat { name = name }
        Format = AVFormatContext {
            input = iformat, count = nb_streams, streams = streams, duration = duration,
            interrupt = interrupt_callback
        }
        Stream = AVStream {
            index = index, params = codecpar, time_base = time_base, start = start_time,
            duration = duration, frames = nb_frames, rate = avg_frame_rate, guessed = r_frame_rate
        }
        ChannelLayout = AVChannelLayout { order = order, channels = nb_channels }
        Params = AVCodecParameters {
            kind = codec_type, id = codec_id, format = format, raw_bits = bits_per_raw_sample,
            profile = profile, width = width, height = height, aspect = sample_aspect_ratio, range = color_range,
            primaries = color_primaries, transfer = color_trc, matrix = color_space,
            layout = ch_layout, sample_rate = sample_rate
        }
        Frame = AVFrame {
            data = data, stride = linesize, extended = extended_data, width = width,
            height = height, samples = nb_samples, format = format, pts = pts,
            sample_rate = sample_rate, timestamp = best_effort_timestamp,
            hw_frames = hw_frames_ctx, layout = ch_layout
        }
        HardwareFrames = AVHWFramesContext {
            device = device_ctx, initial_pool_size = initial_pool_size,
            software_format = sw_format, width = width, height = height
        }
        HardwareDevice = AVHWDeviceContext { cuda = hwctx }
        CudaDevice = AVCUDADeviceContext { context = cuda_ctx, stream = stream }
        Buffer = AVBufferRef { data = data, size = size }
        Packet = AVPacket { pts = pts, stream = stream_index, flags = flags, pos = pos }
        Codec = AVCodecContext {
            opaque = opaque, time_base = pkt_timebase, get_format = get_format,
            device = hw_device_ctx, threads = thread_count
        }
        Plane = AVComponentDescriptor {
            index = plane, step = step, offset = offset, shift = shift, bits = depth
        }
        Pixel = AVPixFmtDescriptor {
            name = name, count = nb_components, horizontal = log2_chroma_w,
            vertical = log2_chroma_h, flags = flags, planes = comp
        }
    }
    same(
        "sizeof(AVChannelLayout)".into(),
        size_of::<ChannelLayout>() as i128,
    );
    same(
        "sizeof(AVComponentDescriptor)".into(),
        size_of::<Plane>() as i128,
    );
    for (name, value) in [
        ("AVERROR_EOF", i128::from(EOF)),
        ("AVERROR_EXIT", EXIT.into()),
        ("AVERROR(EAGAIN)", EAGAIN.into()),
        ("AV_NOPTS_VALUE", NOPTS.into()),
        ("AV_PIX_FMT_CUDA", CUDA.into()),
        ("AV_PIX_FMT_VIDEOTOOLBOX", VIDEOTOOLBOX.into()),
        (
            "AV_HWDEVICE_TYPE_VIDEOTOOLBOX",
            HWDEVICE_VIDEOTOOLBOX.into(),
        ),
        // Those that are written as numbers where they are used.
        ("AV_HWDEVICE_TYPE_CUDA", 2),
        ("AV_PIX_FMT_NONE", -1),
        ("AVMEDIA_TYPE_VIDEO", 0),
        ("AVMEDIA_TYPE_AUDIO", 1),
        ("AV_SAMPLE_FMT_FLT", 3),
        ("AVSEEK_FLAG_BACKWARD", 1),
        ("AVSEEK_FLAG_BYTE", 2),
        ("AV_PKT_FLAG_KEY", 1),
        ("AV_PROFILE_AAC_HE", 4),
        ("AV_PROFILE_AAC_HE_V2", 28),
        ("AVCOL_RANGE_JPEG", 2),
        ("AV_PIX_FMT_FLAG_BE", 1),
        ("AV_PIX_FMT_FLAG_PAL", 2),
        ("AV_PIX_FMT_FLAG_BITSTREAM", 4),
        ("AV_PIX_FMT_FLAG_HWACCEL", 8),
        ("AV_PIX_FMT_FLAG_RGB", 32),
        ("AV_PIX_FMT_FLAG_ALPHA", 128),
        ("AV_PIX_FMT_FLAG_FLOAT", 512),
    ] {
        same(name.into(), value);
    }
    // Declared once more, as they are called: that has to be the same.
    code += "
        AVBufferRef *av_frame_get_plane_buffer(const AVFrame *, int);
        AVBufferRef *av_buffer_ref(const AVBufferRef *);
        void av_buffer_unref(AVBufferRef **);
        AVFrame *av_frame_alloc(void);
        void av_frame_free(AVFrame **);
        AVFrame *av_frame_clone(const AVFrame *);
        const AVPixFmtDescriptor *av_pix_fmt_desc_get(enum AVPixelFormat);
        int av_dict_set(AVDictionary **, const char *, const char *, int);
        void av_dict_free(AVDictionary **);
        int av_hwdevice_ctx_create(AVBufferRef **, enum AVHWDeviceType, const char *,
            AVDictionary *, int);
        int av_hwframe_transfer_data(AVFrame *, const AVFrame *, int);
        int av_strerror(int, char *, size_t);
        const char *av_version_info(void);
        int swr_alloc_set_opts2(struct SwrContext **, const AVChannelLayout *,
            enum AVSampleFormat, int, const AVChannelLayout *, enum AVSampleFormat, int, int,
            void *);
        int swr_init(struct SwrContext *);
        int swr_convert(struct SwrContext *, uint8_t *const *, int, const uint8_t *const *, int);
        void swr_free(struct SwrContext **);
        int avcodec_get_hw_frames_parameters(AVCodecContext *, AVBufferRef *,
            enum AVPixelFormat, AVBufferRef **);
        const char *avcodec_get_name(enum AVCodecID);
        const AVCodec *avcodec_find_decoder(enum AVCodecID);
        const AVCodec *avcodec_find_decoder_by_name(const char *);
        AVCodecContext *avcodec_alloc_context3(const AVCodec *);
        int avcodec_parameters_to_context(AVCodecContext *, const struct AVCodecParameters *);
        int avcodec_open2(AVCodecContext *, const AVCodec *, AVDictionary **);
        void avcodec_free_context(AVCodecContext **);
        int avcodec_send_packet(AVCodecContext *, const AVPacket *);
        int avcodec_receive_frame(AVCodecContext *, AVFrame *);
        void avcodec_flush_buffers(AVCodecContext *);
        AVPacket *av_packet_alloc(void);
        void av_packet_unref(AVPacket *);
        void av_packet_free(AVPacket **);
        AVFormatContext *avformat_alloc_context(void);
        int avformat_open_input(AVFormatContext **, const char *, const AVInputFormat *,
            AVDictionary **);
        int avformat_find_stream_info(AVFormatContext *, AVDictionary **);
        int av_find_best_stream(AVFormatContext *, enum AVMediaType, int, int,
            const struct AVCodec **, int);
        void avformat_close_input(AVFormatContext **);
        int av_read_frame(AVFormatContext *, AVPacket *);
        int av_seek_frame(AVFormatContext *, int, int64_t, int);
    ";
    for name in LIBRARIES.iter().flat_map(|l| l.2) {
        assert!(code.contains(&format!("{name}(")), "{name} is not compared");
    }

    // (A source folder has no avconfig.h: that is made when it is built.)
    let config = tempfile::tempdir().unwrap();
    std::fs::create_dir(config.path().join("libavutil")).unwrap();
    let numbers = "#define AV_HAVE_BIGENDIAN 0\n#define AV_HAVE_FAST_UNALIGNED 1\n";
    std::fs::write(config.path().join("libavutil/avconfig.h"), numbers).unwrap();
    let folders = std::env::var_os("BAE_FFMPEG_INCLUDE").expect("BAE_FFMPEG_INCLUDE is not set");
    for folder in std::env::split_paths(&folders) {
        let mut compiler = Command::new("cc")
            .args(["-x", "c", "-fsyntax-only", "-w", "-I"])
            .arg(&folder)
            .arg("-idirafter")
            .arg(config.path())
            .arg("-")
            .stdin(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        compiler
            .stdin
            .take()
            .unwrap()
            .write_all(code.as_bytes())
            .unwrap();
        let out = compiler.wait_with_output().unwrap();
        let said = String::from_utf8_lossy(&out.stderr);
        assert!(out.status.success(), "{}: {said}", folder.display());
    }
}
