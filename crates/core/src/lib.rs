//! Doménová logika XML → CSV bez závislosti na UI: profily, čítanie XML,
//! zostavenie tabuľky, zápis CSV a uložené nastavenia.

pub mod conversion;
pub mod error;
pub mod known_tags;
pub mod library;
pub mod measurement;
pub mod profile;
pub mod settings;
pub mod store;
pub mod table;

pub use error::{Error, ProfileError, Result};
