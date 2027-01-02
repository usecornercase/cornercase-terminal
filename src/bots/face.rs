use botijo_ratatui::{Animate, Color, Eyes, Finish, Options, Shape, State};

use serde::{Deserialize, Serialize};

use crate::bots::chat::Kind;
use crate::graphics::{Protocol, Support, Tmux};

const FNV_OFFSET: u32 = 0x811c_9dc5;
const FNV_PRIME: u32 = 0x0100_0193;

const CAST: [(Shape, Color, Eyes, Finish); 11] = [
    (Shape::Star, Color::Lilac, Eyes::Oval, Finish::Line),
    (Shape::Circle, Color::Honey, Eyes::Pill, Finish::Gloss),
    (Shape::Ghost, Color::Sky, Eyes::Pill, Finish::Glass),
    (Shape::Cat, Color::Tangerine, Eyes::Dot, Finish::Flat),
    (Shape::Clover, Color::Lime, Eyes::Pill, Finish::Matte),
    (Shape::Circle, Color::Cherry, Eyes::Oval, Finish::Crochet),
    (Shape::Squircle, Color::Mint, Eyes::Pill, Finish::Fuzz),
    (Shape::Circle, Color::Cobalt, Eyes::Pill, Finish::Plush),
    (Shape::Flower, Color::Bubblegum, Eyes::Dot, Finish::Pearl),
    (Shape::Circle, Color::Peach, Eyes::Big, Finish::Gloss),
    (Shape::Heart, Color::Rose, Eyes::Pill, Finish::Flat),
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Look {
    Star,
    Honey,
    Ghost,
    Cat,
    Clover,
    Cherry,
    Mint,
    Cobalt,
    Flower,
    Peach,
    Heart,
}

impl Look {
    pub(crate) const DEFAULT: &str = "default";
    pub(crate) const ALL: [Self; 11] = [
        Self::Star,
        Self::Honey,
        Self::Ghost,
        Self::Cat,
        Self::Clover,
        Self::Cherry,
        Self::Mint,
        Self::Cobalt,
        Self::Flower,
        Self::Peach,
        Self::Heart,
    ];
    pub(crate) const ASKED: [&str; 12] = [
        Self::DEFAULT,
        "star",
        "honey",
        "ghost",
        "cat",
        "clover",
        "cherry",
        "mint",
        "cobalt",
        "flower",
        "peach",
        "heart",
    ];

    pub(crate) fn name(self) -> &'static str {
        Self::ASKED[self as usize + 1]
    }

    pub(crate) fn of(id: &str) -> Self {
        let id = id.trim().to_lowercase();
        let hash = id.bytes().fold(FNV_OFFSET, |hash, byte| (hash ^ u32::from(byte)).wrapping_mul(FNV_PRIME));
        Self::ALL[hash as usize % Self::ALL.len()]
    }

    pub(crate) fn asked(text: &str) -> Result<Option<Self>, String> {
        let text = text.trim();
        if text.is_empty() || text == Self::DEFAULT {
            return Ok(None);
        }
        let found = Self::ALL.into_iter().find(|look| look.name() == text);
        found.map(Some).ok_or_else(|| format!("the look is one of {}", Self::ASKED.join(", ")))
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) enum Last {
    Failed,
    Unread,
    #[default]
    Read,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct Doing {
    pub(crate) thinking: bool,
    pub(crate) routine: bool,
    pub(crate) asking: bool,
    pub(crate) last: Last,
}

impl Doing {
    pub(crate) fn state(self) -> State {
        match self {
            Self { thinking: true, .. } => State::Thinking,
            Self { routine: true, .. } => State::Working,
            Self { asking: true, .. } => State::Waiting,
            Self { last: Last::Failed, .. } => State::Error,
            Self { last: Last::Unread, .. } => State::Success,
            _ => State::Idle,
        }
    }
}

pub(crate) fn failed(kind: Kind) -> Option<bool> {
    match kind {
        Kind::Error => Some(true),
        Kind::You | Kind::Bot | Kind::Notice => Some(false),
        Kind::Step | Kind::Started | Kind::Finished | Kind::Waiting => None,
    }
}

pub(crate) fn options(id: &str, look: Look, state: State) -> Options {
    let (shape, color, eyes, finish) = CAST[look as usize];
    Options::new(id).shape(shape).color(color).eyes(eyes).finish(finish).state(state).animate(Animate::Hover)
}

pub(crate) fn drawn_in(support: &Support, truecolor: bool) -> bool {
    let named = matches!(support.protocol, Some(Protocol::Kitty | Protocol::Iterm)) && support.tmux == Tmux::None;
    truecolor || named
}

#[cfg(test)]
mod tests;
