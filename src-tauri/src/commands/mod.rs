//! Commandes appelées par l'interface (invoke). Toute la logique reste côté Rust ;
//! les secrets ne repartent jamais vers l'interface (seulement masqués).

pub mod app;
pub mod projects;
pub mod social;
pub mod studio;
pub mod styles;
pub mod voices;
pub mod voicestudio;

use crate::state::Shared;

pub type St<'a> = tauri::State<'a, Shared>;
