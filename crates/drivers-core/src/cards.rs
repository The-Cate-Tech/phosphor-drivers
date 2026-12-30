// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Dennis Walter Godowsky
//! Which driver an NVIDIA card needs. The table is part of the program: a card that isn't
//! in it gets an honest "I don't know this one", never a guess.

use serde::{Deserialize, Serialize};

const TABLE: &str = include_str!("cards.tsv");

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Needs {
    /// The current driver or the 580 one: RTX 20 to 40 and GTX 16.
    Both,
    /// Only the current one: RTX 50.
    Open,
    /// Only the 580 one: GTX 750 to 10.
    Older,
    /// Its last driver was this branch, which Rocky 10 can't use.
    TooOld(String),
    /// A newer driver than the package source has.
    TooNew,
    Unknown,
}

/// What the card needs, and its name.
pub fn look_up(id: &str) -> (Needs, Option<&'static str>) {
    let id = id.trim_start_matches("0x").to_ascii_lowercase();
    let line = TABLE.lines().filter(|l| !l.starts_with('#')).find(|l| l.split('\t').next() == Some(id.as_str()));
    let Some(l) = line else { return (Needs::Unknown, None) };
    let mut p = l.split('\t').skip(1);
    let needs = match p.next().unwrap_or("") {
        "both" => Needs::Both,
        "open" => Needs::Open,
        "580" => Needs::Older,
        "new" => Needs::TooNew,
        b => Needs::TooOld(b.into()),
    };
    (needs, p.next())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_cards() {
        assert_eq!(look_up("0x2705"), (Needs::Both, Some("GeForce RTX 4070 Ti SUPER")));
        assert_eq!(look_up("0x2D04"), (Needs::Open, Some("GeForce RTX 5060 Ti")));
        assert_eq!(look_up("0x1b80"), (Needs::Older, Some("GeForce GTX 1080")));
        assert_eq!(look_up("0x0fc6"), (Needs::TooOld("470".into()), Some("GeForce GTX 650")));
        assert_eq!(look_up("0xffff"), (Needs::Unknown, None));
        assert!(TABLE.lines().filter(|l| !l.starts_with('#')).all(|l| l.split('\t').count() == 3));
    }
}
