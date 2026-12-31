//! What the market knows and is doing, for whoever shows it.

use std::collections::{HashMap, VecDeque};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, mpsc};
use std::time::{Duration, Instant};

use bae_market::catalog::Remote;
use bae_market::{
    Address, Ask, Catalog, Installed, Level, Listing, Market, Origin, Problem, Release, Repository,
    Source, Staged, Update,
};
use bae_plugin::PluginRuntime;

/// A catalog that old is asked for again when the panel is shown.
const FRESH: Duration = Duration::from_secs(30 * 60);
/// The same while nobody answers: the net may be back.
pub const AGAIN: Duration = Duration::from_secs(60);
/// New versions are looked for by themselves this often.
const EVERY: Duration = Duration::from_secs(24 * 60 * 60);
/// Pictures are fetched this many at a time.
const PICTURES_AT_ONCE: usize = 4;

/// A picture of the catalog's.
#[derive(Clone)]
pub enum Picture {
    Coming,
    /// It, and a small one for lists: a large one drawn small shows patterns of its own.
    Ready(Arc<egui::ColorImage>, Arc<egui::ColorImage>),
    Failed,
}

/// Something being installed.
#[derive(Clone, Default)]
pub struct Job {
    stop: Arc<AtomicBool>,
    done: Arc<AtomicU64>,
    /// 0 while nobody knows it.
    size: Arc<AtomicU64>,
}

impl Job {
    /// How much of it is here, 0 to 1.
    pub fn progress(&self) -> f32 {
        match self.size.load(Ordering::Relaxed) {
            0 => 0.0,
            size => (self.done.load(Ordering::Relaxed) as f32 / size as f32).min(1.0),
        }
    }
}

/// What is to be installed.
enum What {
    Listed(Box<(Listing, Release)>),
    Newer(Box<Update>),
    /// Out of a repository that is not in the market.
    Repository(Address),
}

/// A plug-in with code, before it is installed: the user is asked.
pub struct Asked {
    pub staged: Staged,
    pub ask: Ask,
    origin: Origin,
    job: String,
    /// Where it says so when that fails ([`State::failed`]).
    shown: String,
}

/// Why what is shown is not of now.
#[derive(Clone)]
pub struct Offline {
    pub why: String,
    /// Nobody has a newer one, and that is all: nothing is wrong with what is shown.
    pub away: bool,
}

impl Offline {
    fn of(problem: &Problem) -> Self {
        use bae_update::Problem::NoConnection;
        Self {
            why: problem.sentence(),
            away: matches!(
                problem,
                Problem::Fetching(NoConnection(_)) | Problem::NoCatalog
            ),
        }
    }
}

#[derive(Default)]
pub struct State {
    pub catalog: Option<Arc<Catalog>>,
    /// The catalog is being asked for.
    pub looking: bool,
    /// Why the one shown is an old one, or none.
    pub offline: Option<Offline>,
    looked: Option<Instant>,
    pub installed: Arc<Vec<Installed>>,
    pub updates: Arc<Vec<Update>>,
    /// What there is in repositories, as of the last look.
    followed: Vec<Update>,
    /// Installed from a repository that is somebody else's now: whose, by id.
    pub moved: HashMap<String, (Repository, String)>,
    /// By id, or by the repository ([`Repository::key`]).
    pub jobs: HashMap<String, Job>,
    /// What went wrong the last time: by id, or by the address as it was given. (Another release of
    /// the same repository is another try.)
    pub failed: HashMap<String, String>,
    /// Something was said that concerns no single plug-in.
    pub notice: Option<String>,
    /// For the status bar: what was installed just now, and where it is.
    pub said: Option<String>,
    /// The first one is on the screen.
    pub asked: VecDeque<Asked>,
    /// A file was given: the panel is to show what comes of it.
    pub show_installed: bool,
}

impl State {
    pub fn installed(&self, id: &str) -> Option<&Installed> {
        self.installed.iter().find(|i| i.id() == id)
    }

    pub fn update(&self, id: &str) -> Option<&Update> {
        self.updates.iter().find(|u| u.installed.id() == id)
    }

    /// What is installed out of `repository`.
    pub fn installed_from(&self, repository: &Repository) -> Option<&Installed> {
        (self.installed.iter()).find(|i| i.record.origin.repository() == Some(repository))
    }
}

pub struct Service {
    market: Market,
    runtime: Option<PluginRuntime>,
    dirs: Vec<bae_plugin::PluginDir>,
    state: Mutex<State>,
    pictures: Mutex<HashMap<String, Picture>>,
    wanted: Mutex<Option<mpsc::Sender<Remote>>>,
    /// Something plays or is rendered: no plug-in becomes another one now.
    busy: AtomicBool,
    /// The user has what draws the same installed without a click.
    automatic: AtomicBool,
    /// Written when new versions were looked for.
    looked: PathBuf,
    /// Draws the window again, and tells the rest of BAE when plug-ins came or went.
    changed: Box<dyn Fn(Changed) + Send + Sync>,
}

/// What is told.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Changed {
    /// Something to see is another.
    Shown,
    /// Plug-ins came or went: menus and lists of presets are to be made anew.
    PlugIns,
}

/// What a thread of the service does.
type Work = Box<dyn FnOnce(&Arc<Service>) + Send>;

impl Service {
    pub fn start(
        dirs: &bae_platform::AppDirs,
        source: Source,
        runtime: Option<PluginRuntime>,
        changed: impl Fn(Changed) + Send + Sync + 'static,
    ) -> Arc<Self> {
        Arc::new(Self {
            market: Market::new(dirs, source),
            runtime,
            dirs: bae_plugin::plugin_dirs(dirs),
            state: Mutex::default(),
            pictures: Mutex::default(),
            wanted: Mutex::default(),
            busy: AtomicBool::new(false),
            automatic: AtomicBool::new(false),
            looked: dirs.cache.join("market").join("looked"),
            changed: Box::new(changed),
        })
    }

    pub fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap()
    }

    fn told(&self) {
        (self.changed)(Changed::Shown);
    }

    fn thread(self: &Arc<Self>, name: &str, work: impl FnOnce(&Arc<Self>) + Send + 'static) {
        self.begin_thread(name, Box::new(work));
    }

    /// (A thread begins the same for all of them: once in the program.)
    fn begin_thread(self: &Arc<Self>, name: &str, work: Work) {
        let me = self.clone();
        let thread = std::thread::Builder::new().name(name.into());
        if let Err(error) = thread.spawn(move || work(&me)) {
            tracing::warn!("{name}: {error}");
        }
    }

    /// The panel is shown: asks for the catalog when there is none or an old one.
    pub fn shown(self: &Arc<Self>) {
        let state = self.state();
        let wait = if state.offline.is_some() {
            AGAIN
        } else {
            FRESH
        };
        let fresh = state.looked.is_some_and(|t| t.elapsed() < wait);
        drop(state);
        if !fresh {
            self.look();
        }
    }

    /// Asks for the catalog now.
    pub fn look(self: &Arc<Self>) {
        let mut state = self.state();
        if std::mem::replace(&mut state.looking, true) {
            return;
        }
        state.looked = Some(Instant::now());
        drop(state);
        self.thread("bae-market-look", |me| {
            let problem = me.refresh();
            me.state().offline = problem.as_ref().map(Offline::of);
            me.told();
        });
    }

    /// The catalog and the repositories, as they are now. What went wrong is only told: what was
    /// known before is still there.
    fn refresh(&self) -> Option<Problem> {
        // The one of the last time is there at once.
        if self.state().catalog.is_none() {
            self.read_with(self.market.known().map(Arc::new));
            self.told();
        }
        let problem = match self.market.look() {
            Ok(catalog) => {
                self.withdraw(&catalog);
                self.state().catalog = Some(Arc::new(catalog));
                None
            }
            Err(problem) => Some(problem),
        };
        self.state().looking = false;
        self.read_installed();
        self.told();
        self.follow();
        problem
    }

    /// The user wants to know now.
    pub fn check_now(self: &Arc<Self>) {
        if std::mem::replace(&mut self.state().looking, true) {
            return;
        }
        self.thread("bae-market-look", |me| {
            let problem = me.refresh();
            me.state().offline = problem.as_ref().map(Offline::of);
            me.told();
            if me.automatic.load(Ordering::Relaxed) {
                me.bring_up_to_date();
            }
        });
    }

    /// `busy`: something goes on that must not have a plug-in become another one. `automatic`:
    /// new versions that come by themselves ([`Update::comes_by_itself`]) are installed.
    pub fn set(&self, busy: bool, automatic: bool) {
        self.busy.store(busy, Ordering::Relaxed);
        self.automatic.store(automatic, Ordering::Relaxed);
    }

    /// Looks for new versions of what is installed, once a day however often it is called. Nobody
    /// hears of it when nobody answers.
    pub fn keep_up(self: &Arc<Self>) {
        self.thread("bae-market-keep-up", move |me| {
            let at = std::fs::metadata(&me.looked).and_then(|m| m.modified());
            let lately = at.is_ok_and(|at| at.elapsed().is_ok_and(|e| e < EVERY));
            // (Who has none is not asked about, and asks nobody.)
            if lately || me.market.store.all().is_empty() {
                return;
            }
            if std::mem::replace(&mut me.state().looking, true) {
                return;
            }
            // (Then it is asked for again before a day is over. What repositories said counts.)
            if let Some(problem) = me.refresh() {
                tracing::info!("new versions of plug-ins: {}", problem.sentence());
            } else if let Err(error) = std::fs::write(&me.looked, "") {
                tracing::info!("{}: {error}", me.looked.display());
            }
            if me.automatic.load(Ordering::Relaxed) {
                me.bring_up_to_date();
            }
        });
    }

    fn bring_up_to_date(&self) {
        let updates = self.state().updates.clone();
        let mut ready = Vec::new();
        for update in updates.iter() {
            let id = update.installed.id();
            let taken = self.state().jobs.contains_key(id);
            if taken || !update.installed.enabled || !update.comes_by_itself() {
                continue;
            }
            match self.fetch(&What::Newer(Box::new(update.clone())), &Job::default()) {
                // (Nobody said before that it carries code: it waits for the user.)
                Ok((staged, _)) if staged.ask().is_some() => {}
                Ok((staged, origin)) => ready.push((&update.installed.record, staged, origin)),
                Err(problem) => tracing::info!("{id}: {}", problem.sentence()),
            }
        }
        if ready.is_empty() {
            return;
        }
        while self.busy.load(Ordering::Relaxed) {
            std::thread::sleep(Duration::from_secs(1));
            if !self.automatic.load(Ordering::Relaxed) {
                return;
            }
        }
        for (was, staged, origin) in ready {
            let (id, version) = (staged.id().to_owned(), staged.package.version().clone());
            // (Meanwhile the user may have done something with it.)
            let now = self.market.store.get(&id);
            if !now.is_ok_and(|now| now.enabled && now.record == *was) {
                continue;
            }
            match self.market.store.install_as(staged, origin, None, true) {
                Ok(_) => tracing::info!("{id} is {version} now"),
                Err(problem) => tracing::info!("{id}: {}", problem.sentence()),
            }
        }
        self.load_again();
    }

    /// Asks the repositories that something was installed from.
    fn follow(&self) {
        let catalog = self.state().catalog.clone();
        let (mut followed, mut moved) = (Vec::new(), HashMap::new());
        for (installed, update) in self.market.follow(catalog.as_deref()) {
            match update {
                Ok(update) => followed.push(update),
                Err(problem) => {
                    let said = problem.sentence();
                    tracing::info!("{}: {said}", installed.id());
                    if let Problem::Moved(_, to) = problem {
                        moved.insert(installed.id().to_owned(), (to, said));
                    }
                }
            }
        }
        let mut state = self.state();
        (state.followed, state.moved) = (followed, moved);
        drop(state);
        self.read_installed();
        self.told();
    }

    fn withdraw(&self, catalog: &Catalog) {
        let stopped = self.market.withdraw(catalog).unwrap_or_else(|problem| {
            tracing::warn!("withdrawn plug-ins: {}", problem.sentence());
            Vec::new()
        });
        if stopped.is_empty() {
            return;
        }
        let said = stopped.iter().map(|(plugin, why)| {
            bae_ui::tr("{name} was withdrawn and is not loaded any more: {why}")
                .replace("{name}", crate::panel::name_of(plugin))
                .replace("{why}", why.why.get())
        });
        self.state().notice = Some(said.collect::<Vec<_>>().join("\n"));
        self.load_again();
    }

    /// Something else changed what is loaded.
    pub fn read_again(self: &Arc<Self>) {
        self.thread("bae-market-again", |me| me.load_again());
    }

    /// What is installed, read from the disk.
    fn read_installed(&self) {
        self.read_with(None);
    }

    /// The same with the `first` catalog there is. Both are there at once: what is installed is
    /// never offered to be installed, not for a moment.
    fn read_with(&self, first: Option<Arc<Catalog>>) {
        let installed = Arc::new(self.market.store.all());
        let known = self.state().catalog.clone();
        let catalog = known.or_else(|| first.clone());
        let updates = catalog.as_ref().map(|c| self.market.updates(c));
        let mut updates = updates.unwrap_or_default();
        let mut state = self.state();
        if state.catalog.is_none() {
            state.catalog = first;
        }
        // (What was updated or removed since is no news.)
        let still = |update: &&Update| {
            let now = installed.iter().find(|i| i.id() == update.installed.id());
            now.is_some_and(|i| i.record == update.installed.record)
        };
        updates.extend(state.followed.iter().filter(still).cloned());
        state.moved.retain(|id, (to, _)| {
            let now = installed.iter().find(|i| i.id() == id);
            let from = now.and_then(|i| i.record.origin.repository());
            from.is_some_and(|from| from != to)
        });
        state.installed = installed;
        state.updates = Arc::new(updates);
    }

    /// The running BAE loads what is new and forgets what is gone.
    fn load_again(&self) {
        if let Some(runtime) = &self.runtime {
            let (found, gone) = runtime.search_again(&self.dirs);
            tracing::info!("plug-ins: {found} effects new, {gone} gone");
        }
        self.read_installed();
        (self.changed)(Changed::PlugIns);
    }

    /// Fetches the newest version of a plug-in and installs it. With code in it, the user is
    /// asked in between.
    pub fn install(self: &Arc<Self>, id: &str) {
        let state = self.state();
        let listing = (state.catalog.as_ref()).and_then(|c| c.get(id));
        let what = match (state.update(id), listing) {
            (Some(update), _) => What::Newer(Box::new(update.clone())),
            (None, Some(listing)) => {
                let Some(release) = listing.newest().cloned() else {
                    return;
                };
                What::Listed(Box::new((listing.clone(), release)))
            }
            (None, None) => return,
        };
        drop(state);
        self.begin(id.to_owned(), what);
    }

    /// The same out of a repository on GitHub.
    pub fn install_from(self: &Arc<Self>, address: &Address) {
        let key = address.repository.key();
        self.begin(key, What::Repository(address.clone()));
    }

    fn begin(self: &Arc<Self>, key: String, what: What) {
        let mut state = self.state();
        if state.jobs.contains_key(&key) {
            return;
        }
        let shown = match &what {
            What::Repository(address) => address.to_string(),
            What::Listed(_) | What::Newer(_) => key.clone(),
        };
        state.failed.remove(&shown);
        let job = Job::default();
        state.jobs.insert(key.clone(), job.clone());
        drop(state);
        self.thread("bae-market-install", move |me| {
            let result = me
                .fetch(&what, &job)
                .and_then(|(staged, origin)| me.put(staged, origin, &key, &shown));
            me.finish(&key, &shown, result);
        });
    }

    fn fetch(&self, what: &What, job: &Job) -> Result<(Staged, Origin), Problem> {
        let at = |bytes| {
            if job.done.swap(bytes, Ordering::Relaxed) != bytes {
                self.told();
            }
        };
        let is = |size: u64| job.size.store(size, Ordering::Relaxed);
        let catalog = self.state().catalog.clone();
        let staged = match what {
            What::Listed(from) => {
                let (listing, release) = &**from;
                is(release.package.size);
                let staged = self.market.fetch(listing, release, &job.stop, &at)?;
                (staged, self.market.origin())
            }
            What::Newer(update) => {
                is(update.size().unwrap_or(0));
                (self.market).fetch_update(update, catalog.as_deref(), &job.stop, &at)?
            }
            What::Repository(address) => {
                let found = self.market.find(address)?;
                is(found.size().unwrap_or(0));
                let catalog = catalog.as_deref();
                let staged = (self.market).fetch_found(&found, catalog, &job.stop, &at)?;
                (staged, found.origin())
            }
        };
        // (All of it is here. Where nobody said how much that is, it is what came.)
        if job.size.load(Ordering::Relaxed) == 0 {
            is(job.done.load(Ordering::Relaxed).max(1));
        }
        at(job.size.load(Ordering::Relaxed));
        Ok(staged)
    }

    /// Installs a `.baeplugin` or a folder the user gave.
    pub fn install_file(self: &Arc<Self>, path: PathBuf) {
        self.thread("bae-market-file", move |me| {
            let staged = me.market.store.stage(&path);
            let result = staged.and_then(|s| {
                let id = s.id().to_owned();
                me.put(s, Origin::File, &id, &id)
            });
            if let Err(problem) = result {
                let name = path.file_name().unwrap_or_default().to_string_lossy();
                me.state().notice = Some(format!("{name}: {}", problem.sentence()));
            }
            me.told();
        });
    }

    /// Installs it, or has the user asked. `false`: they are being asked.
    fn put(&self, staged: Staged, origin: Origin, job: &str, shown: &str) -> Result<bool, Problem> {
        staged.fits()?;
        // (The very same again wants no other answer.)
        let before = self.market.store.get(staged.id()).ok();
        let approved = before.and_then(|b| b.record.approval);
        if let Some(ask) = staged.ask()
            && approved.as_deref() != Some(ask.approval.as_str())
        {
            self.state().asked.push_back(Asked {
                staged,
                ask,
                origin,
                job: job.to_owned(),
                shown: shown.to_owned(),
            });
            return Ok(false);
        }
        self.put_approved(staged, origin, approved.as_deref())?;
        Ok(true)
    }

    fn put_approved(
        &self,
        staged: Staged,
        origin: Origin,
        approval: Option<&str>,
    ) -> Result<(), Problem> {
        let id = staged.id().to_owned();
        let done = self.market.store.install(staged, origin, approval)?;
        self.load_again();
        if done == bae_market::Done::Installed {
            let mut state = self.state();
            state.said = state.installed(&id).map(crate::place::said);
        }
        Ok(())
    }

    /// The end of the job `id`. What went wrong is told at `shown`.
    fn finish(&self, id: &str, shown: &str, result: Result<bool, Problem>) {
        let mut state = self.state();
        if !matches!(result, Ok(false)) {
            state.jobs.remove(id);
        }
        match result {
            Ok(_)
            | Err(Problem::Fetching(bae_update::Problem::Stopped))
            | Err(Problem::GitHub(bae_update::Problem::Stopped)) => {}
            Err(problem) => {
                tracing::warn!("{id} is not installed: {problem:?}");
                state.failed.insert(shown.to_owned(), problem.sentence());
            }
        }
        drop(state);
        self.told();
    }

    /// The user's answer to [`State::asked`].
    pub fn answer(self: &Arc<Self>, yes: bool) {
        let Some(asked) = self.state().asked.pop_front() else {
            return;
        };
        if !yes {
            self.finish(&asked.job, &asked.shown, Ok(true));
            return;
        }
        self.thread("bae-market-install", move |me| {
            let approval = asked.ask.approval.clone();
            let done = me.put_approved(asked.staged, asked.origin, Some(&approval));
            me.finish(&asked.job, &asked.shown, done.map(|()| true));
        });
    }

    pub fn stop(&self, id: &str) {
        if let Some(job) = self.state().jobs.get(id) {
            job.stop.store(true, Ordering::Relaxed);
        }
    }

    /// All that draw what they did before: another is updated where it says so.
    pub fn update_all(self: &Arc<Self>) {
        let updates = self.state().updates.clone();
        for update in updates.iter().filter(|u| !u.is_major()) {
            self.install(update.installed.id());
        }
    }

    /// Puts the version before this one back.
    pub fn go_back(self: &Arc<Self>, id: &str) {
        let id = id.to_owned();
        self.thread("bae-market-back", move |me| {
            let result = me.market.store.go_back(&id).map(|_| true);
            me.load_again();
            me.finish(&id, &id, result);
        });
    }

    pub fn remove(self: &Arc<Self>, id: &str) {
        let id = id.to_owned();
        self.thread("bae-market-remove", move |me| {
            let result = me.market.store.remove(&id).map(|_| true);
            me.load_again();
            me.finish(&id, &id, result);
        });
    }

    pub fn enable(self: &Arc<Self>, id: &str, enabled: bool) {
        let id = id.to_owned();
        self.thread("bae-market-enable", move |me| {
            let result = me.market.store.enable(&id, enabled);
            me.load_again();
            me.finish(&id, &id, result.map(|_| true));
        });
    }

    /// A picture of the catalog's, fetched when it is asked for the first time.
    pub fn picture(self: &Arc<Self>, picture: &Remote) -> Picture {
        let mut pictures = self.pictures.lock().unwrap();
        if let Some(there) = pictures.get(&picture.sha256) {
            return there.clone();
        }
        pictures.insert(picture.sha256.clone(), Picture::Coming);
        drop(pictures);
        let mut wanted = self.wanted.lock().unwrap();
        let sender = wanted.get_or_insert_with(|| self.fetch_pictures());
        let _ = sender.send(picture.clone());
        Picture::Coming
    }

    fn fetch_pictures(self: &Arc<Self>) -> mpsc::Sender<Remote> {
        let (sender, wanted) = mpsc::channel::<Remote>();
        let wanted = Arc::new(Mutex::new(wanted));
        for _ in 0..PICTURES_AT_ONCE {
            let wanted = wanted.clone();
            // (It holds no service: it ends with it.)
            let me = Arc::downgrade(self);
            let work = move || {
                loop {
                    let next = wanted.lock().unwrap().recv();
                    let (Ok(picture), Some(me)) = (next, me.upgrade()) else {
                        return;
                    };
                    let image = me.load_picture(&picture);
                    let image = image.map_or(Picture::Failed, |i| {
                        let small = Arc::new(smaller(&i, SMALL));
                        Picture::Ready(Arc::new(i), small)
                    });
                    me.pictures.lock().unwrap().insert(picture.sha256, image);
                    me.told();
                }
            };
            let thread = std::thread::Builder::new().name("bae-market-pictures".into());
            if let Err(error) = thread.spawn(work) {
                tracing::warn!("pictures of the market: {error}");
            }
        }
        sender
    }

    fn load_picture(&self, picture: &Remote) -> Option<egui::ColorImage> {
        let never = AtomicBool::new(false);
        let path = self.market.picture(picture, &never);
        let path = path.inspect_err(|e| tracing::info!("{}: {}", picture.url, e.sentence()));
        let bytes = std::fs::read(path.ok()?).ok()?;
        let (width, height, rgba) = match bae_media::still::rgba8(&bytes) {
            Some(decoded) => decoded.ok()?,
            None => read_png(&bytes)?,
        };
        let size = [width as usize, height as usize];
        Some(egui::ColorImage::from_rgba_unmultiplied(size, &rgba))
    }
}

/// How wide the small pictures are, in pixels.
pub const SMALL: usize = 168;

/// `image` about `width` pixels wide, each the mean of those it stands for.
fn smaller(image: &egui::ColorImage, width: usize) -> egui::ColorImage {
    let [w, h] = image.size;
    let by = (w as f32 / width as f32).max(1.0);
    let size = [w, h].map(|n| ((n as f32 / by).round() as usize).max(1));
    let part = |i: usize, n: usize, of: usize| {
        let (from, to) = (i * of / n, ((i + 1) * of).div_ceil(n));
        from..to.max(from + 1).min(of)
    };
    let mut pixels = Vec::with_capacity(size[0] * size[1]);
    for y in 0..size[1] {
        for x in 0..size[0] {
            let (mut sum, mut n) = ([0u32; 4], 0);
            for row in part(y, size[1], h) {
                for pixel in &image.pixels[row * w..][part(x, size[0], w)] {
                    for (sum, v) in sum.iter_mut().zip(pixel.to_array()) {
                        *sum += u32::from(v);
                    }
                    n += 1;
                }
            }
            let [r, g, b, a] = sum.map(|s| (s / n) as u8);
            pixels.push(egui::Color32::from_rgba_premultiplied(r, g, b, a));
        }
    }
    egui::ColorImage::new(size, pixels)
}

/// Width, height and RGBA, 8 bits each.
fn read_png(bytes: &[u8]) -> Option<(u32, u32, Vec<u8>)> {
    let mut decoder = png::Decoder::new(std::io::Cursor::new(bytes));
    decoder.set_transformations(
        png::Transformations::normalize_to_color8() | png::Transformations::ALPHA,
    );
    let mut reader = decoder.read_info().ok()?;
    let mut data = vec![0; reader.output_buffer_size()?];
    let info = reader.next_frame(&mut data).ok()?;
    data.truncate(info.buffer_size());
    let rgba = match info.color_type {
        png::ColorType::Rgba => data,
        png::ColorType::GrayscaleAlpha => (data.as_chunks::<2>().0.iter())
            .flat_map(|[v, a]| [*v, *v, *v, *a])
            .collect(),
        _ => return None,
    };
    Some((info.width, info.height, rgba))
}

/// Whether something of this level is asked about first.
pub(crate) fn has_code(level: Level) -> bool {
    level != Level::Content
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_small_picture_is_the_mean_of_the_large_one() {
        let (black, white) = (egui::Color32::BLACK, egui::Color32::WHITE);
        let checked = (0..64 * 32).map(|i| {
            if (i % 64 + i / 64) % 2 == 0 {
                black
            } else {
                white
            }
        });
        let image = egui::ColorImage::new([64, 32], checked.collect());
        let small = smaller(&image, 16);
        assert_eq!(small.size, [16, 8]);
        assert!(
            small
                .pixels
                .iter()
                .all(|p| *p == egui::Color32::from_gray(127))
        );
        assert_eq!(smaller(&small, 100).size, [16, 8]);
    }
}
