//! Plug-ins from a file, a folder and the market (docs/spec/plugin-market.md).
//!
//! - [`Staged`] is a package that was unpacked and looked at, and is not installed yet: what is
//!   in it, whether it loads here, what it would be allowed to do ([`Ask`]).
//! - [`Store`] has what is installed. Everything it does is one rename away from done: what was
//!   there before stays until the new one is complete, and BAE never sees a part.
//! - What carries no code is installed as it is. What does is installed only with the approval
//!   for exactly these files and permissions ([`Ask::approval`]).
//! - [`Market`] has the signed [`Catalog`] of what there is, and fetches from it. Every file is
//!   compared with what the catalog says of it, so it does not matter which server had it.
//! - A repository on GitHub that is not in the market is installed from, too ([`Market::find`]),
//!   under the same rules. Nobody but this BAE looked at it, and that is said.
//! - No package can have anything run while it is installed, updated or removed.
//!
//! None of it needs a window: `bae plugin` ([`MarketModule`]), the interface and agents use
//! the same functions. A BAE that runs loads what changed with
//! [`bae_plugin::PluginRuntime::search_again`].

mod ask;
pub mod catalog;
mod command;
mod entry;
mod files;
pub mod github;
mod market;
mod pack;
mod problem;
mod staged;
mod store;
mod words;

pub use ask::{Ask, Grant, Level};
pub use catalog::{Catalog, Listing, Release, Review};
pub use command::MarketModule;
pub use entry::{Entry, enter};
pub use github::{Address, Found, Repository};
pub use market::{Market, Source, Update, UpdateFrom};
pub use pack::{Packed, pack};
pub use problem::Problem;
pub use staged::Staged;
pub use store::{Done, Installed, Origin, Record, Store};

/// What `text` says. By way of a [`serde_json::Value`], as everything here: what reads a type is
/// compiled once then, and not once more for each kind of text.
pub(crate) fn from_json<T: serde::de::DeserializeOwned>(text: &[u8]) -> serde_json::Result<T> {
    serde_json::from_value(bae_model::read_json(text)?)
}

/// Puts the Chinese of what this crate says into the table.
pub fn register_words() {
    bae_i18n::register(words::ZH);
}
