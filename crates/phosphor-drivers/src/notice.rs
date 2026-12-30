// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Dennis Walter Godowsky
//! Whether to say something after logging in. Rare on purpose: a card without a driver, a
//! driver that stopped working, and once, how the restart after the setup went.

use crate::settings::Settings;
use drivers_core::facts::Facts;
use drivers_core::judge::{State, Verdict};

const WEEK: u64 = 7 * 86_400;

/// The notice's name: another card, another kernel or another trouble is another notice.
pub fn name(f: &Facts, v: &Verdict) -> String {
    let cards: Vec<String> = f.nvidia().map(|c| c.id.clone()).collect();
    match v.state {
        State::Missing => format!("missing {}", cards.join(" ")),
        State::Works => format!("works {}", f.setup.as_ref().map_or(0, |s| s.time)),
        s => format!("{s:?} {}", f.kernel),
    }
}

pub fn due(f: &Facts, v: &Verdict, s: &Settings, now: u64) -> bool {
    // The restart after the setup, looked at once, good or bad.
    let news = f.setup.as_ref().is_some_and(|x| x.boot != f.boot_id && !x.packages.is_empty()) && v.state == State::Works;
    if !s.notice || !(v.state.worth_asking() || news) {
        return false;
    }
    let n = name(f, v);
    !s.quiet.iter().any(|(q, until)| *q == n && (*until == 0 || *until > now))
}

/// `again`: ask once more in a week.
pub fn seen(s: &mut Settings, name: &str, again: bool, now: u64) {
    s.quiet.retain(|(q, until)| q != name && (*until == 0 || *until > now));
    s.quiet.push((name.into(), if again { now + WEEK } else { 0 }));
    let n = s.quiet.len().saturating_sub(30);
    s.quiet.drain(..n);
}

#[cfg(test)]
mod tests {
    use super::*;
    use drivers_core::{demo, judge::judge};

    #[test]
    fn asks_once_then_waits() {
        let (f, mut s) = (demo::missing(), Settings::default());
        let v = judge(&f);
        assert!(due(&f, &v, &s, 100));
        seen(&mut s, &name(&f, &v), true, 100);
        assert!(!due(&f, &v, &s, 100 + WEEK - 1) && due(&f, &v, &s, 101 + WEEK));
        seen(&mut s, &name(&f, &v), false, 100);
        assert!(!due(&f, &v, &s, 100 + 99 * WEEK));
        // Another card is another question.
        let mut g = f.clone();
        g.cards[0].id = "1b80".into();
        assert!(due(&g, &judge(&g), &s, 200));
        s.notice = false;
        assert!(!due(&g, &judge(&g), &s, 200));
    }

    #[test]
    fn good_news_once() {
        let (f, mut s) = (demo::working(), Settings::default());
        let v = judge(&f);
        assert!(due(&f, &v, &s, 1));
        seen(&mut s, &name(&f, &v), false, 1);
        assert!(!due(&f, &v, &s, 9_999_999));
        // Without a setup by this app, a working driver is no news.
        let mut g = f.clone();
        g.setup = None;
        assert!(!due(&g, &judge(&g), &Settings::default(), 1));
    }
}
