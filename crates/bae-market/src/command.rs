//! `bae plugin`: with what the host has (`check`, `list`), finding, installing, updating,
//! removing and packing.
//!
//! With `--json` every answer is one object with a `status`. It ends with 0 when it did what it
//! was asked, 2 when the package is at fault, 3 when somebody has to approve, 1 otherwise.

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use bae_app::{AppBuilder, AppModule, Registry};
use bae_i18n::tr;
use bae_platform::AppDirs;
use bae_platform::cli::{CliSubcommand, SubcommandContext};
use bae_plugin::PluginManifest;
use bae_plugin::locale::{Locale, ZH};
use clap::builder::PossibleValuesParser;
use clap::{Arg, ArgAction, ArgMatches, Command, value_parser};
use serde_json::{Map, Value};

use crate::catalog::{Catalog, Listing, Shelf};
use crate::github::Address;
use crate::{Ask, Done, Installed, Level, Market, Origin, Problem, Source, Staged, Store};

/// Somebody has to approve first.
const APPROVE: u8 = 3;
const PACKAGE: u8 = 2;

/// Puts `install`, `remove` and the others beside what `bae plugin` has already. After
/// `bae_plugin::PluginModule`.
#[derive(Debug, Default)]
pub struct MarketModule;

impl AppModule for MarketModule {
    fn name(&self) -> &str {
        "bae-market"
    }

    fn build(&self, app: &mut AppBuilder) {
        crate::register_words();
        let plugin = CliSubcommand::new("plugin", "Install, remove, check and list plugins")
            .with_args(|cmd| arguments(bae_plugin::module::args(cmd)))
            .uses_plugins_for(bae_plugin::module::needs_plugins)
            .with_run(run);
        let registry: std::sync::Arc<Registry<CliSubcommand>> = app.registry();
        let owner = app.current_owner();
        if let Err(error) = registry.replace(owner, "plugin", std::sync::Arc::new(plugin)) {
            tracing::warn!("plugin subcommand not registered: {error}");
        }
    }
}

/// What an argument of a command is.
enum Takes {
    /// The package.
    Package,
    /// One plug-in or more, by their ids.
    Ids,
    /// Words of this kind, or none.
    Any(&'static str),
    /// `--name`.
    Flag,
    /// `--name VALUE`.
    Text(&'static str),
    /// The same with a file or a folder.
    Path(&'static str),
}

type Argument = (&'static str, Takes, &'static str);

const IDS: Argument = (
    "id",
    Takes::Ids,
    "Plugin ids, as `bae plugin list` has them",
);

/// The commands: what each is for, and its arguments. (`--json` they all have.)
const COMMANDS: &[(&str, &str, &[Argument])] = &[
    (
        "install",
        "Install a plugin from the market, a file, a folder or a repository on GitHub",
        &[
            (
                "package",
                Takes::Package,
                "An id in the market, a .baeplugin file, a folder with bae-plugin.toml, or \
                 owner/repository[@version] on GitHub (the address of its page, too)",
            ),
            (
                "approve",
                Takes::Text("APPROVAL"),
                "Approve what the plugin asks for: the code the first try printed",
            ),
        ],
    ),
    (
        "search",
        "Find plugins in the market",
        &[
            (
                "words",
                Takes::Any("WORDS"),
                "What it is about; everything there is without any",
            ),
            ("category", Takes::Text("CATEGORY"), ""),
        ],
    ),
    (
        "update",
        "Update plugins, each from where it was installed from",
        &[
            (
                "id",
                Takes::Any("ID"),
                "Only these; all of them without any",
            ),
            ("check", Takes::Flag, "Only say what there is"),
        ],
    ),
    (
        "remove",
        "Remove installed plugins (projects keep what they have of them)",
        &[IDS],
    ),
    (
        "rollback",
        "Go back to the version an update took the place of",
        &[IDS],
    ),
    ("enable", "Load plugins again that were disabled", &[IDS]),
    (
        "disable",
        "Keep plugins installed without loading them",
        &[IDS],
    ),
    (
        "info",
        "Show what a package contains and what it asks for",
        &[(
            "package",
            Takes::Package,
            "As for `install`, or the id of an installed plugin",
        )],
    ),
    (
        "release-entry",
        "List a .baeplugin file in the folder of the plugin market",
        &[
            (
                "package",
                Takes::Package,
                "The .baeplugin file, as it can be downloaded",
            ),
            (
                "market",
                Takes::Path("DIR"),
                "The folder `market` of BAE's repository",
            ),
            (
                "url",
                Takes::Text("URL"),
                "Where it can be downloaded; without it, it is copied into the folder",
            ),
            (
                "no-follow",
                Takes::Flag,
                "Do not have the market take later releases of that repository by itself",
            ),
            (
                "shelf",
                Takes::Text("KIND/CATEGORY,..."),
                "Where it is listed, up to 4, the main place first (docs/plugins/market-kinds.md)",
            ),
        ],
    ),
    (
        "pack",
        "Check a plugin folder and write it as one .baeplugin file",
        &[
            ("package", Takes::Package, "The folder with bae-plugin.toml"),
            (
                "out",
                Takes::Path("PATH"),
                "The file, or the folder it goes into (default: this one)",
            ),
        ],
    ),
];

fn arguments(mut cmd: Command) -> Command {
    for (name, about, arguments) in COMMANDS {
        let mut one = Command::new(*name).about(*about);
        if *name == "remove" {
            one = one.visible_alias("uninstall");
        }
        let json = ("json", Takes::Flag, "Print machine-readable JSON");
        for (id, takes, help) in arguments.iter().chain([&json]) {
            let arg = Arg::new(*id).help(*help);
            one = one.arg(match takes {
                Takes::Package => {
                    (arg.value_name("PACKAGE").required(true)).value_parser(value_parser!(PathBuf))
                }
                Takes::Ids => arg.value_name("ID").required(true).num_args(1..),
                Takes::Any(what) => arg.value_name(*what).num_args(0..),
                Takes::Flag => arg.long(*id).action(ArgAction::SetTrue),
                Takes::Text(what) => arg.long(*id).value_name(*what),
                Takes::Path(what) => {
                    (arg.long(*id).value_name(*what)).value_parser(value_parser!(PathBuf))
                }
            });
        }
        cmd = cmd.subcommand(match *name {
            "search" => one.mut_arg("category", |arg| {
                arg.value_parser(PossibleValuesParser::new(
                    bae_plugin::manifest::MARKET_CATEGORIES,
                ))
            }),
            "release-entry" => one.mut_arg("market", |arg| arg.default_value("market")),
            "pack" => one.mut_arg("out", |arg| arg.short('o')),
            _ => one,
        });
    }
    cmd
}

/// An object for programs, field by field. (`json!` makes a good deal more of each.)
struct Fields(Map<String, Value>);

impl Fields {
    fn new(status: &str) -> Self {
        Self(Map::new()).with("status", status)
    }

    fn with(mut self, name: &str, value: impl Into<Value>) -> Self {
        self.set(name, value.into());
        self
    }

    fn set(&mut self, name: &str, value: Value) {
        self.0.insert(name.to_owned(), value);
    }
}

impl From<Fields> for Value {
    fn from(fields: Fields) -> Self {
        Self::Object(fields.0)
    }
}

fn as_json(what: &impl serde::Serialize) -> Value {
    serde_json::to_value(what).unwrap_or_default()
}

/// `text` in the user's language, with what belongs into its braces.
fn said(text: &'static str, with: &[(&str, &str)]) -> String {
    let mut said = tr(text).to_owned();
    for (name, value) in with {
        said = said.replace(name, value);
    }
    said
}

/// What a command has to say: to people, and to programs.
struct Answer {
    text: String,
    json: Value,
    code: ExitCode,
}

impl Answer {
    fn new(text: String, json: impl Into<Value>) -> Self {
        Self {
            text,
            json: json.into(),
            code: ExitCode::SUCCESS,
        }
    }
}

fn run(ctx: &mut SubcommandContext<'_>) -> anyhow::Result<ExitCode> {
    let Some((name, matches)) = ctx.matches.subcommand() else {
        return Ok(ExitCode::from(PACKAGE));
    };
    if ["check", "list", "runner"].contains(&name) {
        return bae_plugin::module::run(ctx);
    }
    let dirs = ctx.app.resource::<AppDirs>();
    let dirs = dirs.ok_or_else(|| anyhow::anyhow!("no folders to install into"))?;
    let market = Market::new(dirs, Source::bae());
    let store = &market.store;
    let done = match name {
        "install" => install(&market, matches),
        "search" => search(&market, matches),
        "update" => update(&market, matches),
        "remove" => each(matches, &|id| remove(store, id)),
        "rollback" => each(matches, &|id| rollback(store, id)),
        "enable" => each(matches, &|id| enable(store, dirs, id, true)),
        "disable" => each(matches, &|id| enable(store, dirs, id, false)),
        "info" => info(&market, matches),
        "pack" => pack(store, matches),
        "release-entry" => release_entry(store, matches),
        other => anyhow::bail!("unknown subcommand {other}"),
    };
    let answer = done.unwrap_or_else(|problem| failed(&problem));
    if matches.get_flag("json") {
        println!("{}", serde_json::to_string_pretty(&answer.json)?);
    } else if answer.code == ExitCode::SUCCESS {
        println!("{}", answer.text);
    } else {
        eprintln!("{}", answer.text);
    }
    Ok(answer.code)
}

fn error(problem: &Problem) -> Fields {
    (Fields::new("error").with("code", problem.code())).with("message", problem.sentence())
}

fn failed(problem: &Problem) -> Answer {
    let mut json = error(problem);
    let mut text = problem.sentence();
    if let Problem::Invalid(all) | Problem::Loops(all) = problem {
        let all: Vec<String> = all.iter().map(ToString::to_string).collect();
        for more in &all[1.min(all.len())..] {
            text += &format!("\n  {more}");
        }
        json.set("problems", all.into());
    }
    Answer {
        text,
        json: json.into(),
        code: ExitCode::from(if problem.of_the_package() { PACKAGE } else { 1 }),
    }
}

fn path(matches: &ArgMatches) -> &Path {
    matches.get_one::<PathBuf>("package").expect("required")
}

/// The id, if it is none of a file's or folder's.
fn as_id(path: &Path) -> Option<&str> {
    let id = path.to_str().filter(|_| !path.exists())?;
    bae_plugin::id::check_plugin_id(id).ok().map(|()| id)
}

/// The catalog as it is now, or as it was if nobody answers.
fn catalog(market: &Market) -> Result<Catalog, Problem> {
    let catalog = match market.look() {
        Err(problem @ (Problem::Fetching(_) | Problem::NoCatalog)) => match market.known() {
            Some(known) => {
                eprintln!("{} {}", problem.sentence(), old(&known));
                known
            }
            None => return Err(problem),
        },
        done => done?,
    };
    for (stopped, why) in market.withdraw(&catalog)? {
        let name = name(&stopped.manifest, &stopped.locale);
        let with = [("{name}", name.as_str()), ("{why}", why.why.get())];
        let text = "{name} was withdrawn and is not loaded any more: {why}";
        eprintln!("{}", said(text, &with));
    }
    Ok(catalog)
}

fn old(catalog: &Catalog) -> String {
    said(
        "This is the list of {date}.",
        &[("{date}", &catalog.published)],
    )
}

/// The catalog, if there is one: a repository can be installed from without it.
fn any_catalog(market: &Market) -> Option<Catalog> {
    catalog(market)
        .inspect_err(|problem| eprintln!("{}", problem.sentence()))
        .ok()
}

/// Nobody ends it but the user, with the whole program.
fn never() -> std::sync::atomic::AtomicBool {
    std::sync::atomic::AtomicBool::new(false)
}

/// Fetches the newest version of `listing`.
fn fetch(market: &Market, listing: &Listing) -> Result<Staged, Problem> {
    let release = (listing.newest()).ok_or_else(|| Problem::NotInCatalog(listing.id.clone()))?;
    market.fetch(listing, release, &never(), &|_| {})
}

/// What `from` names, unpacked, where it is from, and how to name exactly that again: an id in
/// the market, a file or a folder, a repository.
fn stage(market: &Market, from: &Path) -> Result<(Staged, Origin, String), Problem> {
    if let Some(id) = as_id(from) {
        let catalog = catalog(market)?;
        let listing = catalog.get(id);
        let listing = listing.ok_or_else(|| Problem::NotInCatalog(id.to_owned()))?;
        return Ok((fetch(market, listing)?, market.origin(), id.to_owned()));
    }
    let address = match from.to_str().filter(|_| !from.exists()) {
        Some(text) => Address::parse(text)?,
        None => None,
    };
    let Some(address) = address else {
        return Ok((market.store.stage(from)?, Origin::File, quoted(from)));
    };
    let found = market.find(&address)?;
    let catalog = any_catalog(market);
    let staged = market.fetch_found(&found, catalog.as_ref(), &never(), &|_| {})?;
    Ok((staged, found.origin(), found.address().to_string()))
}

/// The plug-in `from` names, if it comes with BAE and nobody has a newer one: there is nothing to
/// install, it is only loaded again.
fn comes_along(market: &Market, from: &Path) -> Result<Option<Answer>, Problem> {
    let there = as_id(from).and_then(|id| market.store.get(id).ok());
    let Some(there) = there.filter(|there| there.built_in) else {
        return Ok(None);
    };
    let catalog = any_catalog(market);
    let newest = catalog.as_ref().and_then(|c| c.get(there.id())?.newest());
    let version = &there.record.version;
    if newest.is_some_and(|newest| newest.version > *version) {
        return Ok(None);
    }
    market.store.enable(there.id(), true)?;
    let (name, version) = (name(&there.manifest, &there.locale), version.to_string());
    let with = [("{name}", name.as_str()), ("{version}", &version)];
    let json = Fields::new("unchanged").with("id", there.id());
    Ok(Some(Answer::new(
        said("{name} {version} comes with BAE.", &with),
        json.with("version", version.as_str()),
    )))
}

fn install(market: &Market, matches: &ArgMatches) -> Result<Answer, Problem> {
    if let Some(answer) = comes_along(market, path(matches))? {
        return Ok(answer);
    }
    let (staged, origin, again) = stage(market, path(matches))?;
    let approval = matches.get_one::<String>("approve").map(String::as_str);
    let (text, json) = match put(market, staged, origin, approval)? {
        Put::Done { text, json } => (format!("{text}\n{}", tr(LATER)), json),
        Put::Ask { about, ask } => {
            let again = format!("bae plugin install {again} --approve {}", ask.approval);
            return Ok(approve(&about, &ask, &again));
        }
    };
    Ok(Answer::new(text, json))
}

/// Whose it is, when nobody looked at it: `From owner/name on GitHub. We did not check it.`
fn unchecked(staged: &Staged) -> Option<String> {
    let from = staged.repository()?.to_string();
    let text = "It is {repository}'s, from GitHub. Nobody at BAE has looked at it.";
    let mut text = said(text, &[("{repository}", &from)]);
    if !staged.manifest().effects.is_empty() {
        text += &format!("\n{}", tr(crate::github::MAY_HANG));
    }
    Some(text)
}

enum Put {
    Done { text: String, json: Value },
    Ask { about: String, ask: Box<Ask> },
}

fn put(
    market: &Market,
    staged: Staged,
    origin: Origin,
    approval: Option<&str>,
) -> Result<Put, Problem> {
    let (id, version) = (staged.id().to_owned(), staged.package.version().to_string());
    let name = name(staged.manifest(), &staged.package.locale);
    let mut about = summary(staged.manifest(), &staged.package.locale);
    let unchecked = unchecked(&staged);
    if let Some(whose) = &unchecked {
        about += &format!("\n{whose}");
    }
    let from = as_json(&origin);
    let done = match market.store.install(staged, origin, approval) {
        Err(Problem::Approval(ask)) => return Ok(Put::Ask { about, ask }),
        done => done?,
    };
    let before = match &done {
        Done::Instead(before) => Some(before.to_string()),
        Done::Installed | Done::AlreadyThere => None,
    };
    let (status, text) = match done {
        Done::Installed => ("installed", "{name} {version} is installed."),
        Done::AlreadyThere => ("unchanged", "{name} {version} was installed already."),
        Done::Instead(_) => ("updated", "{name} is {version} now, it was {before}."),
    };
    let mut text = said(
        text,
        &[
            ("{name}", &name),
            ("{version}", &version),
            ("{before}", before.as_deref().unwrap_or_default()),
        ],
    );
    if let Some(whose) = unchecked {
        text += &format!("\n{whose}");
    }
    let json = Fields::new(status).with("id", id).with("version", version);
    let json = json.with("before", before).with("origin", from);
    Ok(Put::Done {
        text,
        json: json.into(),
    })
}

fn search(market: &Market, matches: &ArgMatches) -> Result<Answer, Problem> {
    let catalog = catalog(market)?;
    let words: Vec<&str> = (matches.get_many::<String>("words").into_iter().flatten())
        .map(String::as_str)
        .collect();
    let category = matches.get_one::<String>("category").map(String::as_str);
    let found = catalog.search(&words.join(" "), category);
    let (mut text, mut json) = (Vec::new(), Vec::<Value>::new());
    for listing in &found {
        let newest = listing.newest().expect("only those are found");
        let installed = market.store.get(&listing.id).ok();
        let here = installed.as_ref().map(|i| i.record.version.to_string());
        let version = newest.version.to_string();
        let have = match &here {
            Some(here) => said(" (installed: {version})", &[("{version}", here)]),
            None => String::new(),
        };
        let (id, name, summary) = (&listing.id, listing.name.get(), listing.summary.get());
        text.push(format!("{id}  {name} {version}{have}\n    {summary}"));
        let one = Fields(Map::new())
            .with("id", id.as_str())
            .with("kind", as_json(&listing.kind))
            .with("name", as_json(&listing.name))
            .with("summary", as_json(&listing.summary))
            .with("author", listing.author.name.as_str())
            .with("license", listing.license.as_str())
            .with("category", listing.category.as_str())
            .with("version", version)
            .with("level", as_json(&newest.level))
            .with("permissions", newest.permissions.clone())
            .with("size", newest.package.size)
            .with("installed", here);
        json.push(one.into());
    }
    if text.is_empty() {
        text.push(tr("Nothing was found.").to_owned());
    }
    Ok(Answer::new(
        text.join("\n"),
        (Fields::new("found").with("catalog", catalog.published.as_str())).with("plugins", json),
    ))
}

fn update(market: &Market, matches: &ArgMatches) -> Result<Answer, Problem> {
    let ids: Vec<&String> = (matches.get_many("id").into_iter().flatten()).collect();
    for id in &ids {
        market.store.get(id)?;
    }
    let wanted = |id: &str| ids.is_empty() || ids.iter().any(|i| *i == id);
    // (Whoever has only what came from repositories needs no catalog.)
    let catalog = match catalog(market) {
        Err(problem)
            if market
                .store
                .all()
                .iter()
                .any(|i| i.record.origin == market.origin()) =>
        {
            return Err(problem);
        }
        catalog => catalog.ok(),
    };
    let (mut text, mut json) = (Vec::new(), Vec::new());
    let mut code = ExitCode::SUCCESS;
    let failed = |text: &mut Vec<String>, json: &mut Vec<Value>, id: &str, problem: &Problem| {
        text.push(format!("{id}: {}", problem.sentence()));
        json.push(error(problem).with("id", id).into());
        ExitCode::from(1)
    };
    let mut updates = catalog
        .as_ref()
        .map_or_else(Vec::new, |c| market.updates(c));
    // One that cannot be asked holds up nobody else.
    for (installed, update) in market.follow(catalog.as_ref()) {
        match update {
            Ok(update) => updates.push(update),
            Err(problem) if wanted(installed.id()) => {
                code = failed(&mut text, &mut json, installed.id(), &problem);
            }
            Err(_) => {}
        }
    }
    for update in updates {
        let id = update.installed.id();
        if !wanted(id) {
            continue;
        }
        // (What may draw otherwise is for whoever asks for it by its name.)
        let waits = update.is_major() && ids.is_empty();
        if matches.get_flag("check") || waits {
            let name = name(&update.installed.manifest, &update.installed.locale);
            let version = update.version.to_string();
            let before = update.installed.record.version.to_string();
            let line = match update.is_major() {
                true => {
                    "{name}: {version} is there, installed is {before}. Pictures may look different with it. To have it: bae plugin update {id}"
                }
                false => "{name}: {version} is there, installed is {before}.",
            };
            let with = [
                ("{name}", name.as_str()),
                ("{id}", id),
                ("{version}", &version),
                ("{before}", &before),
            ];
            text.push(said(line, &with));
            let one = Fields::new("available").with("major", update.is_major());
            let one = one.with("id", id).with("version", version);
            let one = one.with("before", before);
            json.push(one.with("changes", as_json(&update.changes)).into());
            continue;
        }
        let approval = update.installed.record.approval.as_deref();
        let fetched = market.fetch_update(&update, catalog.as_ref(), &never(), &|_| {});
        let done = fetched.and_then(|(staged, origin)| put(market, staged, origin, approval));
        let done = match done {
            Ok(done) => done,
            Err(problem) => {
                code = failed(&mut text, &mut json, id, &problem);
                continue;
            }
        };
        match done {
            Put::Done {
                text: line,
                json: one,
            } => {
                text.push(line);
                json.push(one);
            }
            // (The old one is used until then.)
            Put::Ask { about, ask } => {
                let from = match &update.from {
                    crate::UpdateFrom::Market(_) => id.to_owned(),
                    crate::UpdateFrom::GitHub(found) => found.address().to_string(),
                };
                let again = format!("bae plugin install {from} --approve {}", ask.approval);
                let asked = approve(&about, &ask, &again);
                text.push(asked.text);
                let mut one = asked.json;
                one["id"] = id.into();
                json.push(one);
                code = asked.code;
            }
        }
    }
    if text.is_empty() {
        text.push(tr("Everything is up to date.").to_owned());
    }
    Ok(Answer {
        text: text.join("\n"),
        json: Fields::new("done").with("plugins", json).into(),
        code,
    })
}

const LATER: &str = "BAE loads it when it starts. One that is open finds it with Preferences > Plug-in & Script Folders > Search Again.";

fn quoted(path: &Path) -> String {
    let path = shown(path);
    match path.contains(' ') {
        true => format!("\"{path}\""),
        false => path,
    }
}

/// What it asks for, and how to say yes.
fn approve(about: &str, ask: &Ask, again: &str) -> Answer {
    let mut text = format!("{about}\n{}\n", tr(asks(ask.level)));
    for grant in &ask.grants {
        let mark = if grant.serious { '!' } else { '-' };
        text += &format!("  {mark} {}\n", grant.sentence());
    }
    text += &format!("{}\n  {again}", tr("To install it, approve that:"));
    Answer {
        text,
        json: Fields::new("approval_required")
            .with("level", as_json(&ask.level))
            .with("asks", grants(ask))
            .with("approval", ask.approval.as_str())
            .into(),
        code: ExitCode::from(APPROVE),
    }
}

/// How what it asks for begins.
fn asks(level: Level) -> &'static str {
    match level {
        Level::Native => {
            "It is a program of its own and can do everything you can. It says that it will:"
        }
        _ => "It carries a script, which could:",
    }
}

fn grants(ask: &Ask) -> Value {
    let one = |grant: &crate::Grant| {
        let one = Fields(Map::new()).with("key", grant.key.as_str());
        let one = one.with("text", grant.sentence());
        Value::from(one.with("serious", grant.serious))
    };
    ask.grants.iter().map(one).collect()
}

/// What was done with one plug-in, for people and for programs.
type Line = (String, Fields);

/// Does `what` with every id. The first problem is the answer; what was done before stays so.
fn each(
    matches: &ArgMatches,
    what: &dyn Fn(&str) -> Result<Line, Problem>,
) -> Result<Answer, Problem> {
    let ids = matches.get_many::<String>("id").into_iter().flatten();
    let (mut text, mut json) = (Vec::new(), Vec::<Value>::new());
    for id in ids {
        let (line, fields) = what(id)?;
        text.push(line);
        json.push(fields.with("id", id.as_str()).into());
    }
    let json = Fields::new("done").with("plugins", json);
    Ok(Answer::new(text.join("\n"), json))
}

fn remove(store: &Store, id: &str) -> Result<Line, Problem> {
    let gone = store.remove(id)?;
    let text = match gone.built_in {
        true => "{name} comes with BAE. It stays there and is not loaded any more.",
        false => "{name} is removed. Projects that use it keep what they have of it.",
    };
    let name = name(&gone.manifest, &gone.locale);
    let json = Fields(Map::new()).with("version", gone.record.version.to_string());
    Ok((said(text, &[("{name}", &name)]), json))
}

fn rollback(store: &Store, id: &str) -> Result<Line, Problem> {
    let there = store.go_back(id)?;
    let (now, before) = (&there.record.version, there.record.before.as_ref());
    let now = now.to_string();
    let before = before.map(|b| b.version.to_string()).unwrap_or_default();
    let text = match &there.record.unwanted {
        Some(_) => "{name} is {version} again. {before} does not come by itself any more.",
        None => "{name} is {version} again.",
    };
    let name = name(&there.manifest, &there.locale);
    let with = [
        ("{name}", name.as_str()),
        ("{version}", &now),
        ("{before}", &before),
    ];
    let json = Fields(Map::new()).with("version", now.as_str());
    Ok((said(text, &with), json.with("before", before.as_str())))
}

fn enable(store: &Store, dirs: &AppDirs, id: &str, on: bool) -> Result<Line, Problem> {
    let there = bae_plugin::PluginHost::scan(&bae_plugin::plugin_dirs(dirs)).candidates;
    if !there.iter().any(|c| c.manifest.plugin.id == id) {
        return Err(Problem::NotInstalled(id.to_owned()));
    }
    let changed = store.enable(id, on)?;
    let text = match on {
        true => "{id} is loaded again from the next start on.",
        false => "{id} stays installed and is not loaded from the next start on.",
    };
    let json = Fields(Map::new()).with("enabled", on);
    Ok((said(text, &[("{id}", id)]), json.with("changed", changed)))
}

fn pack(store: &Store, matches: &ArgMatches) -> Result<Answer, Problem> {
    let staged = store.stage(path(matches))?;
    let out = matches.get_one::<PathBuf>("out").cloned();
    let packed = crate::pack(&staged, &out.unwrap_or_else(|| PathBuf::from(".")))?;
    let (file, note) = (shown(&packed.file), shown(&packed.note));
    let (size, sha256) = (packed.size, packed.sha256);
    let hint =
        tr("Put both files into the release: people install from the repository by the small one.");
    let text = format!("{file}\n  size   {size}\n  sha256 {sha256}\n{note}\n{hint}");
    let json = Fields::new("packed").with("id", staged.id());
    let json = json.with("version", staged.package.version().to_string());
    let json = json.with("file", file).with("note", note);
    Ok(Answer::new(
        text,
        json.with("size", size).with("sha256", sha256),
    ))
}

fn shown(path: &Path) -> String {
    path.display().to_string()
}

fn release_entry(store: &Store, matches: &ArgMatches) -> Result<Answer, Problem> {
    let package = path(matches);
    let staged = store.stage(package)?;
    let market = matches.get_one::<PathBuf>("market").expect("has a default");
    let url = matches.get_one::<String>("url").map(String::as_str);
    let follow = !matches.get_flag("no-follow");
    let shelves = matches.get_one::<String>("shelf");
    let shelves = shelves.into_iter().flat_map(|all| all.split(','));
    let shelves: Vec<Shelf> = shelves
        .map(|shelf| match shelf.trim().split_once('/') {
            Some((kind, category)) => Shelf::new(kind, Some(category)),
            None => Shelf::new(shelf.trim(), None),
        })
        .collect();
    let entry = crate::enter(
        &staged,
        package,
        url,
        follow,
        &shelves,
        market,
        &bae_platform::today(),
    )?;
    let (version, file) = (staged.package.version().to_string(), shown(&entry.file));
    let with = [
        ("{name}", entry.listing.name.get()),
        ("{version}", &version),
        ("{file}", &file),
    ];
    let text = said("{name} {version} is listed in {file}", &with);
    // (As it was written.)
    let listing: Value = bae_model::read_json(&std::fs::read(&entry.file)?).unwrap_or_default();
    Ok(Answer::new(
        text,
        Fields::new("listed")
            .with("file", file)
            .with("entry", listing),
    ))
}

/// The name in the user's language.
fn name(manifest: &PluginManifest, locale: &Locale) -> String {
    let theirs = locale.get(&["plugin", "name"]);
    theirs.unwrap_or(&manifest.plugin.name).to_owned()
}

/// `Vignette 1.0.0, com.example.vignette`, what it is and by whom.
fn summary(manifest: &PluginManifest, locale: &Locale) -> String {
    let p = &manifest.plugin;
    let mut text = format!("{} {} ({})", name(manifest, locale), p.version, p.id);
    let theirs = locale.get(&["plugin", "description"]);
    let description = theirs.unwrap_or(&p.description);
    if !description.is_empty() {
        text += &format!("\n{description}");
    }
    if !p.authors.is_empty() {
        text += &format!("\n{} {}", tr("By"), p.authors.join(", "));
    }
    text
}

/// `of` each of `all`.
fn names<T>(all: &[T], of: fn(&T) -> &String) -> Vec<Value> {
    all.iter()
        .map(|one| Value::from(of(one).as_str()))
        .collect()
}

fn contents(manifest: &PluginManifest) -> Map<String, Value> {
    let mut commands = names(&manifest.commands, |c| &c.name);
    commands.extend(names(&manifest.automations, |a| &a.name));
    let inside = Fields(Map::new()).with("effects", names(&manifest.effects, |e| &e.name));
    let inside = inside.with("presets", names(&manifest.presets, |f| &f.name));
    let inside = inside.with("templates", names(&manifest.templates, |f| &f.name));
    inside.with("commands", commands).0
}

fn info(market: &Market, matches: &ArgMatches) -> Result<Answer, Problem> {
    let from = path(matches);
    match as_id(from).map(|id| market.store.get(id)) {
        Some(Ok(installed)) => Ok(info_installed(&installed)),
        None | Some(Err(Problem::NotInstalled(_))) => Ok(info_package(&stage(market, from)?.0)),
        Some(Err(problem)) => Err(problem),
    }
}

fn describe(manifest: &PluginManifest, locale: &Locale) -> (String, Fields) {
    let p = &manifest.plugin;
    let mut text = summary(manifest, locale);
    let inside = contents(manifest);
    for (what, names) in &inside {
        let names: Vec<&str> = (names.as_array().into_iter().flatten())
            .filter_map(Value::as_str)
            .collect();
        if !names.is_empty() {
            text += &format!("\n  {what}: {}", names.join(", "));
        }
    }
    let ids = manifest.effects.iter().map(|e| manifest.effect_full_id(e));
    let ids: Vec<Value> = ids.map(Value::from).collect();
    let json = Fields(Map::new())
        .with("id", p.id.as_str())
        .with("version", p.version.to_string())
        .with("name", p.name.as_str())
        .with("name_zh", locale.of(ZH, &["plugin", "name"]))
        .with("description", p.description.as_str())
        .with("description_zh", locale.of(ZH, &["plugin", "description"]))
        .with("authors", p.authors.clone())
        .with("license", p.license.clone())
        .with("homepage", p.homepage.clone())
        .with("level", as_json(&Level::of(manifest)))
        .with("contents", inside)
        .with("effect_ids", ids)
        .with("template_files", names(&manifest.templates, |t| &t.file))
        .with("preset_files", names(&manifest.presets, |p| &p.file));
    (text, json)
}

fn info_installed(installed: &Installed) -> Answer {
    let (mut text, mut json) = describe(&installed.manifest, &installed.locale);
    let changed = installed.changed();
    if !installed.enabled {
        text += &format!("\n{}", tr("It is disabled."));
    }
    if changed {
        text += &format!("\n{}", tr("Its files were changed after it was installed."));
    }
    let here = Fields(Map::new())
        .with("path", shown(&installed.path))
        .with("enabled", installed.enabled)
        .with("built_in", installed.built_in)
        .with("too_slow", installed.too_slow)
        .with("changed", changed)
        .with("fingerprint", installed.record.fingerprint.as_str())
        .with("origin", as_json(&installed.record.origin));
    json.set("installed", here.into());
    Answer::new(text, json.with("status", "installed"))
}

fn info_package(staged: &Staged) -> Answer {
    let (mut text, mut json) = describe(staged.manifest(), &staged.package.locale);
    if let Some(whose) = unchecked(staged) {
        text += &format!("\n{whose}");
        json.set("repository", as_json(&staged.repository()));
    }
    match staged.ask() {
        Some(ask) => {
            text += &format!("\n{}", tr(asks(ask.level)));
            for grant in &ask.grants {
                text += &format!("\n  - {}", grant.sentence());
            }
            json.set("asks", grants(&ask));
            json.set("approval", ask.approval.into());
        }
        None => text += &format!("\n{}", tr("It carries no code.")),
    }
    if let Err(problem) = staged.fits() {
        text += &format!("\n{}", problem.sentence());
        let why = Fields(Map::new()).with("code", problem.code());
        json.set("not_here", why.with("message", problem.sentence()).into());
    }
    let json = json.with("fingerprint", staged.fingerprint.as_str());
    Answer::new(
        text,
        json.with("size", staged.size).with("status", "package"),
    )
}
