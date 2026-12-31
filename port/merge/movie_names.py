#!/usr/bin/env python3
"""After `media` is merged: a movie has its name only once it is complete.
crates/bae-media/src/{movie_file,export}.rs, crates/bae-render/src/export.rs"""
import sys
root = sys.argv[1]
class File:
    def __init__(self, path):
        self.path = f'{root}/{path}'
        self.s = open(self.path).read()
    def swap(self, a, b):
        assert self.s.count(a) == 1, (self.path, self.s.count(a), a)
        self.s = self.s.replace(a, b)
    def write(self):
        open(self.path, 'w').write(self.s)

f = File('crates/bae-media/src/movie_file.rs')
f.swap("""//! - a file that is there already is replaced by the finished movie only: it
//!   is written next to it first.
""", """//! - it has its name once it is complete, and is written next to that place
//!   first: a file that is there already is replaced by the finished movie
//!   only, and one that was cut off does not look like it. (On Linux another
//!   program closes the file, also when BAE is gone.)
""")
f.swap("""use std::sync::atomic::AtomicBool;

use crate::export""", """use std::sync::atomic::AtomicBool;

use parking_lot::Mutex;

use crate::export""")
f.swap("""/// The encoder `create` makes for the movie `settings`.
""", """/// Movies whose render failed: what they are called, and what they were to be. They go when BAE
/// makes the same one again and gets to its end.
static SHORT: Mutex<Vec<[PathBuf; 2]>> = Mutex::new(Vec::new());

/// The encoder `create` makes for the movie `settings`.
""")
f.swap("""        written.path = name_beside(path);
    }
    match create(&written) {""", """    }
    // (What is no file, `/dev/null` say, is written to as it is.)
    if path.is_file() || !path.exists() {
        written.path = name_beside(path);
    }
    match create(&written) {""")
f.swap("""    let extension = path.extension().unwrap_or_default().to_string_lossy();
    (1..)
""", """    let extension = path.extension().unwrap_or_default().to_string_lossy();
    // (File systems take 255 bytes.)
    let room = 255_usize.saturating_sub(" (rendering 999).".len() + extension.len());
    let stem = &stem[..stem.floor_char_boundary(room)];
    (1..)
""")
f.swap("""    fn finish(self: Box<Self>) -> Result<EncodeOutput, MediaError> {
        let Self {
            settings,
            written,
            inner,
        } = *self;
""", """    fn finish(self: Box<Self>) -> Result<EncodeOutput, MediaError> {
        self.close(true)
    }

    fn finish_short(self: Box<Self>) -> Result<EncodeOutput, MediaError> {
        self.close(false)
    }

    fn abort(self: Box<Self>) {
        self.inner.abort();
    }
}

impl MovieFile {
    fn close(self, complete: bool) -> Result<EncodeOutput, MediaError> {
        let Self {
            settings,
            written,
            inner,
        } = self;
""")
f.swap("""        if written != path {
            if let Err(error) = std::fs::rename(&written, &path) {""", """        if written != path && !complete {
            SHORT.lock().push([written, path]);
        } else if written != path {
            if let Err(error) = std::fs::rename(&written, &path) {""")
f.swap("""                if *file == written {
                    file.clone_from(&path);
                }
            }
        }
        Ok(output)
    }

    fn abort(self: Box<Self>) {
        self.inner.abort();
    }
}
""", """                if *file == written {
                    file.clone_from(&path);
                }
            }
            SHORT.lock().retain(|[short, of]| {
                let made_again = *of == path;
                if made_again {
                    let _ = std::fs::remove_file(short);
                }
                !made_again
            });
        }
        Ok(output)
    }
}
""")
f.swap("""    #[test]
    fn an_older_movie_stays_until_the_new_one_is_complete() {""", """    /// Whoever closed BAE in the middle of it, or whose render failed, finds one that says so, and
    /// the older one untouched. It goes when the movie is made again.
    #[test]
    fn a_movie_has_its_name_once_it_is_complete() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("shot.mov");
        std::mem::forget(start(&path, false));
        assert_eq!(names(dir.path()), ["shot (rendering).mov"]);
        let output = start(&path, false).finish().unwrap();
        assert_eq!(output.files, std::slice::from_ref(&path));
        assert_eq!(names(dir.path()), ["shot (rendering).mov", "shot.mov"]);
        start(&dir.path().join("other.mov"), false).abort();
        assert_eq!(names(dir.path()), ["shot (rendering).mov", "shot.mov"]);

        std::fs::write(&path, "older").unwrap();
        start(&path, false).finish_short().unwrap();
        let short = ["shot (rendering 2).mov", "shot (rendering).mov", "shot.mov"];
        assert_eq!(names(dir.path()), short);
        assert_eq!(std::fs::read(&path).unwrap(), b"older");
        start(&path, false).finish().unwrap();
        assert_eq!(names(dir.path()), ["shot (rendering).mov", "shot.mov"]);
        assert_ne!(std::fs::read(&path).unwrap(), b"older");

        let long = "\\u{4e2d}".repeat(83) + ".mov";
        start(&dir.path().join(&long), false).finish().unwrap();
        assert!(names(dir.path()).contains(&long));
    }

    #[test]
    fn an_older_movie_stays_until_the_new_one_is_complete() {""")
f.swap("""        for (old, written) in [(false, "shot.mov"), (true, "shot (rendering).mov")] {""",
     """        for (old, written) in [
            (false, "shot (rendering).mov"),
            (true, "shot (rendering 2).mov"),
        ] {""")
f.write()

f = File('crates/bae-media/src/export.rs')
f.swap("""    /// `stop` is set when the user stops the render""", """    /// [`Self::finish`] after the render failed: the frames there are stay, but the file does not
    /// pass for the whole movie.
    fn finish_short(self: Box<Self>) -> Result<EncodeOutput, MediaError> {
        self.finish()
    }

    /// `stop` is set when the user stops the render""")
f.write()

f = File('crates/bae-render/src/export.rs')
f.swap("""        let (sender, receiver) = std::sync::mpsc::sync_channel::<MappedFrame>(Self::QUEUE);
        let handle = std::thread::Builder::new()
            .name("bae-render.encode".into())
            .spawn(move || {
""", """        let (sender, receiver) = std::sync::mpsc::sync_channel::<MappedFrame>(Self::QUEUE);
        let failed = Arc::new(AtomicBool::new(false));
        let ends_short = failed.clone();
        let handle = std::thread::Builder::new()
            .name("bae-render.encode".into())
            .spawn(move || {
""")
f.swap("""                        // Wait for the frames before this one; keep them.
                        let _ = encoder.finish();
                        return Err(error);
                    }
                }
                let output = merged(written, encoder.finish().map_err(media_error)?);
""", """                        // Wait for the frames before this one; keep them.
                        let _ = encoder.finish_short();
                        return Err(error);
                    }
                }
                let done = if ends_short.load(Ordering::Acquire) {
                    encoder.finish_short()
                } else {
                    encoder.finish()
                };
                let output = merged(written, done.map_err(media_error)?);
""")
f.swap("""        Ok(Self {
            sender: Some(sender),
            handle: Some(handle),
        })
    }

    /// Queues a frame (blocks while the encoder is behind).""", """        Ok(Self {
            sender: Some(sender),
            handle: Some(handle),
            failed,
        })
    }

    /// Queues a frame (blocks while the encoder is behind).""")
f.swap("""    pub(crate) fn close(mut self) {
        self.sender = None;
        let _ = self.join();
    }
""", """    pub(crate) fn close(self) {
        drop(self);
    }
""")
f.swap("""        if self.handle.is_some() {
            self.sender = None;
            let _ = self.join();
        }
""", """        if self.handle.is_some() {
            self.failed.store(true, Ordering::Release);
            self.sender = None;
            let _ = self.join();
        }
""")
f.swap("""    handle: Option<std::thread::JoinHandle<Result<EncoderOutput, RenderError>>>,
}
""", """    handle: Option<std::thread::JoinHandle<Result<EncoderOutput, RenderError>>>,
    /// The render ended before the last frame.
    failed: Arc<AtomicBool>,
}
""")
f.swap("""use std::sync::atomic::AtomicBool;
""", """use std::sync::atomic::{AtomicBool, Ordering};
""")
f.write()
print('done')
