//! The app's own screens: what there is to show, what a touch can do, and
//! the drawing of each page.

pub mod data;
pub mod host;
pub mod icons;
pub mod pages;
pub mod paint;

use std::time::SystemTime;

use silky_runtime::Language;

use crate::platform::Pick;
use crate::settings::{AppLanguage, Side};

/// A page; the library is at the bottom of the stack.
#[derive(Debug, Clone, PartialEq)]
pub enum Page {
    Library,
    Game(String),
    Saves(String),
    /// Asking before a game is removed.
    Confirm(String),
    Add,
    Settings,
    Font,
    Language,
    Licences,
    Stopped(Box<Stop>),
}

/// A game that could not go on.
#[derive(Debug, Clone, PartialEq)]
pub struct Stop {
    pub name: String,
    /// The error and what led to it.
    pub error: String,
    pub newest: Option<SystemTime>,
}

/// What a tap does.
#[derive(Debug, Clone, PartialEq)]
pub enum Action {
    Back,
    Go(Page),
    /// Shows a game in the tablet's right half.
    Select(String),
    Continue(String),
    Start(String),
    Load(String, String),
    TextLanguage(String, Language),
    Remove(String),
    Pick(Pick),
    StopImport(u64),
    Side(Side),
    TwoFinger,
    Swipe,
    Font(Option<String>),
    AppLanguage(AppLanguage),
    CopyDetails,
    /// Takes a tap that must not reach what is behind.
    Nothing,
}
