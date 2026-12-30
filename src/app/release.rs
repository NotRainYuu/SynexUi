//! When a window that nobody sees gives back what it holds. Nothing here touches a window, so
//! all of it can be tested.

use std::time::{Duration, Instant};

/// What a window gives back while nobody sees it, and after how long. Set it with
/// [`App::background_release`](crate::App::background_release) for a hidden window and with
/// [`App::minimized_release`](crate::App::minimized_release) for a minimised one. All of it is made
/// again when the window comes back, and looks the same.
///
/// ```no_run
/// # use std::time::Duration;
/// # use synex_ui::prelude::*;
/// # fn main() -> Result<(), synex_ui::Error> {
/// App::new("Notes")
///     .background_release(BackgroundRelease::Deep(Duration::from_secs(30)))
///     .minimized_release(BackgroundRelease::Keep)
///     .run(|ui| ui.label("Hello"))
/// # }
/// ```
#[non_exhaustive]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BackgroundRelease {
    /// Nothing, so that it is back at once.
    Keep,
    /// What is as large as the window, and pictures that are in memory as well. The graphics card
    /// stays open, so it is back within some hundredths of a second.
    Light(Duration),
    /// All that is on the graphics card. Opening that again takes a few tenths of a second, and
    /// about a second when the window was away for more than a minute.
    Full(Duration),
    /// Also what is in memory only to save time: drawn letters, laid out text, and pictures that
    /// widgets have from files. The first picture afterwards takes a little longer still, and
    /// pictures from files fade in once they are read again.
    Deep(Duration),
}

/// Why nobody sees the window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Away {
    Hidden,
    Minimized,
    /// On another virtual desktop. There is no word from the system when it is seen again.
    Elsewhere,
}

/// What to give back. Each step includes the ones before it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Stage {
    #[default]
    Nothing,
    /// Like `Light`, but the window goes on showing its last picture.
    Unseen,
    Light,
    Full,
    Deep,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Step {
    Release(Stage),
    /// The connection to the driver, which outlives the device for a while.
    Driver,
}

/// The driver stays loaded for so long after the device has gone. Coming back is several times
/// as fast with it, and some drivers crash when they are loaded and unloaded too often. After
/// that the memory it takes counts for more.
const DRIVER_STAYS: Duration = Duration::from_secs(60);

/// A window on another virtual desktop keeps everything for at least so long.
const ELSEWHERE_STAYS: Duration = Duration::from_secs(60);

/// Knows since when nobody sees the window, and what it has given back since.
#[derive(Default)]
pub(super) struct ReleaseClock {
    since: Option<(Away, Instant)>,
    done: Stage,
    driver: bool,
}

/// Those for a hidden and for a minimised window.
pub(crate) type Rules = [BackgroundRelease; 2];

/// 8 seconds, so that hiding a window by mistake costs nothing. People come back to a minimised
/// one more often and expect it at once.
pub(crate) const DEFAULT_RULES: Rules = [BackgroundRelease::Full(Duration::from_secs(8)), BackgroundRelease::Light(Duration::from_secs(20))];

fn rule(away: Away, [hidden, minimized]: Rules) -> Option<(Stage, Duration)> {
    use BackgroundRelease as R;
    let (stage, after) = match if away == Away::Hidden { hidden } else { minimized } {
        R::Keep => return None,
        R::Light(d) => (Stage::Light, d),
        R::Full(d) => (Stage::Full, d),
        R::Deep(d) => (Stage::Deep, d),
    };
    Some(if away == Away::Elsewhere { (Stage::Unseen, after.max(ELSEWHERE_STAYS)) } else { (stage, after) })
}

/// Whether a hidden window ends up without the graphics card.
pub(super) fn closes_card(rules: Rules) -> bool {
    rule(Away::Hidden, rules).is_some_and(|(stage, _)| stage >= Stage::Full)
}

/// While something floats on the desktop, the card is needed for it. Only what belongs to the
/// window goes.
pub(super) fn with_layers(rules: Rules) -> Rules {
    use BackgroundRelease as R;
    rules.map(|r| match r {
        R::Full(d) | R::Deep(d) => R::Light(d),
        r => r,
    })
}

impl ReleaseClock {
    /// Tell it about the window; `None` is one that can be seen. Returns what to give back now.
    pub fn tick(&mut self, away: Option<Away>, rules: Rules, now: Instant) -> Option<Step> {
        let Some(away) = away else {
            *self = ReleaseClock::default();
            return None;
        };
        if self.since.is_none_or(|(a, _)| a != away) {
            self.since = Some((away, now));
        }
        let (step, _) = self.next(rules).filter(|(_, at)| *at <= now)?;
        match step {
            Step::Release(stage) => self.done = stage,
            Step::Driver => self.driver = true,
        }
        Some(step)
    }

    /// What comes next, and when. `None` if nothing is left to do.
    pub fn next(&self, rules: Rules) -> Option<(Step, Instant)> {
        let (away, since) = self.since?;
        let (stage, after) = rule(away, rules)?;
        // Without end if it is too far away for a clock.
        let at = since.checked_add(after)?;
        if stage > self.done {
            return Some((Step::Release(stage), at));
        }
        (self.done >= Stage::Full && !self.driver).then_some(Step::Driver).zip(at.checked_add(DRIVER_STAYS))
    }

    /// The card was opened for what floats on the desktop, although nobody sees the window.
    pub fn opened(&mut self) {
        self.done = self.done.min(Stage::Light);
        self.driver = false;
    }

    /// Everything was given back ahead of time.
    pub fn did_all(&mut self) {
        self.done = Stage::Deep;
    }
}

#[cfg(test)]
mod tests {
    use super::BackgroundRelease::*;
    use super::*;

    const HIDDEN: Option<Away> = Some(Away::Hidden);
    const MINIMIZED: Option<Away> = Some(Away::Minimized);

    fn secs(s: u64) -> Duration {
        Duration::from_secs(s)
    }

    #[test]
    fn a_hidden_window_gives_the_card_back_once_and_then_the_driver() {
        let (mut c, t) = (ReleaseClock::default(), Instant::now());
        let r = DEFAULT_RULES;
        assert_eq!(c.tick(HIDDEN, r, t), None);
        assert_eq!(c.next(r), Some((Step::Release(Stage::Full), t + secs(8))));
        assert_eq!(c.tick(HIDDEN, r, t + secs(7)), None);
        assert_eq!(c.tick(HIDDEN, r, t + secs(9)), Some(Step::Release(Stage::Full)));
        assert_eq!(c.tick(HIDDEN, r, t + secs(10)), None);
        assert_eq!(c.next(r), Some((Step::Driver, t + secs(68))));
        assert_eq!(c.tick(HIDDEN, r, t + secs(68)), Some(Step::Driver));
        // Then it sleeps for good.
        assert_eq!((c.tick(HIDDEN, r, t + secs(9999)), c.next(r)), (None, None));
    }

    /// Hidden, and back after a click on a notification before the time was over: the wake that
    /// was set for the release must not take the graphics card from a window on the screen.
    #[test]
    fn a_window_that_came_back_keeps_everything() {
        let (mut c, t) = (ReleaseClock::default(), Instant::now());
        c.tick(HIDDEN, DEFAULT_RULES, t);
        assert_eq!(c.tick(None, DEFAULT_RULES, t + secs(8)), None);
        assert_eq!(c.next(DEFAULT_RULES), None);
        // The next time begins from the start.
        assert_eq!(c.tick(HIDDEN, DEFAULT_RULES, t + secs(9)), None);
        assert_eq!(c.tick(HIDDEN, DEFAULT_RULES, t + secs(16)), None);
        assert_eq!(c.tick(HIDDEN, DEFAULT_RULES, t + secs(17)), Some(Step::Release(Stage::Full)));
    }

    #[test]
    fn a_minimised_window_keeps_the_device() {
        let (mut c, t) = (ReleaseClock::default(), Instant::now());
        c.tick(MINIMIZED, DEFAULT_RULES, t);
        assert_eq!(c.tick(MINIMIZED, DEFAULT_RULES, t + secs(20)), Some(Step::Release(Stage::Light)));
        assert_eq!((c.tick(MINIMIZED, DEFAULT_RULES, t + secs(9999)), c.next(DEFAULT_RULES)), (None, None));
        // Hidden after that, it has more to give, and the time runs from there.
        let t = t + secs(10_000);
        assert_eq!(c.tick(HIDDEN, DEFAULT_RULES, t), None);
        assert_eq!(c.tick(HIDDEN, DEFAULT_RULES, t + secs(8)), Some(Step::Release(Stage::Full)));
        // And minimised again, nothing is left that this would give back.
        assert_eq!(c.tick(MINIMIZED, DEFAULT_RULES, t + secs(9)), None);
        assert_eq!(c.tick(MINIMIZED, DEFAULT_RULES, t + secs(40)), None);
    }

    #[test]
    fn a_window_on_another_desktop_waits_longer_and_keeps_its_picture() {
        let (mut c, t) = (ReleaseClock::default(), Instant::now());
        let away = Some(Away::Elsewhere);
        for (rule, after) in [(Light(secs(0)), 60), (Deep(secs(300)), 300)] {
            let r = [Full(secs(0)), rule];
            c.tick(None, r, t);
            assert_eq!(c.tick(away, r, t), None);
            assert_eq!(c.tick(away, r, t + secs(after - 1)), None);
            assert_eq!(c.tick(away, r, t + secs(after)), Some(Step::Release(Stage::Unseen)));
            assert_eq!(c.next(r), None);
        }
    }

    /// Something floats on the desktop while the window is hidden, goes, and comes back.
    #[test]
    fn layers_on_the_desktop_keep_the_card() {
        let (mut c, t) = (ReleaseClock::default(), Instant::now());
        let (all, some) = (DEFAULT_RULES, with_layers(DEFAULT_RULES));
        assert_eq!(some, [Light(secs(8)), Light(secs(20))]);
        c.tick(HIDDEN, some, t);
        assert_eq!(c.tick(HIDDEN, some, t + secs(8)), Some(Step::Release(Stage::Light)));
        assert_eq!((c.tick(HIDDEN, some, t + secs(500)), c.next(some)), (None, None));
        // The last one has gone.
        assert_eq!(c.tick(HIDDEN, all, t + secs(508)), Some(Step::Release(Stage::Full)));
        assert_eq!(c.tick(HIDDEN, all, t + secs(509)), Some(Step::Driver));
        // Another one, long after that.
        c.opened();
        assert_eq!((c.tick(HIDDEN, some, t + secs(900)), c.next(some)), (None, None));
        assert_eq!(c.tick(HIDDEN, all, t + secs(910)), Some(Step::Release(Stage::Full)));
    }

    #[test]
    fn odd_times_and_changed_rules() {
        let (mut c, t) = (ReleaseClock::default(), Instant::now());
        // At once.
        assert_eq!(c.tick(HIDDEN, [Light(secs(0)), Keep], t), Some(Step::Release(Stage::Light)));
        // Never.
        assert_eq!((c.tick(HIDDEN, [Deep(Duration::MAX), Keep], t + secs(9)), c.next([Deep(Duration::MAX), Keep])), (None, None));
        assert_eq!((c.tick(HIDDEN, [Keep; 2], t + secs(9)), c.next([Keep; 2])), (None, None));
        // The app changed its mind while the window was hidden.
        assert_eq!(c.tick(HIDDEN, [Deep(secs(5)), Keep], t + secs(9)), Some(Step::Release(Stage::Deep)));
        c.tick(None, DEFAULT_RULES, t);
        c.tick(HIDDEN, DEFAULT_RULES, t);
        c.did_all();
        assert_eq!(c.next(DEFAULT_RULES), Some((Step::Driver, t + secs(68))));
    }
}
