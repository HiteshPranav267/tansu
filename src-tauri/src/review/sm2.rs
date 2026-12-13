//! Spaced repetition: SM-2 with four grades.
//!
//! Each card has an *ease* (how fast its interval grows, 2.5 to start) and an
//! *interval* in days. A good answer multiplies the interval by the ease; a
//! wrong one starts the card over.

use crate::clock::Date;

const START_EASE: f64 = 2.5;
const MIN_EASE: f64 = 1.3;
const MAX_INTERVAL: i64 = 3650;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Grade {
    Again = 1,
    Hard = 2,
    Good = 3,
    Easy = 4,
}

impl Grade {
    pub const ALL: [Grade; 4] = [Grade::Again, Grade::Hard, Grade::Good, Grade::Easy];

    pub fn from_number(n: u8) -> Option<Grade> {
        Grade::ALL.into_iter().find(|g| *g as u8 == n)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct CardState {
    pub ease: f64,
    /// Days until the next review. 0 = being relearned today.
    pub interval: i64,
    /// Correct answers in a row.
    pub reps: u32,
    pub lapses: u32,
    pub due: Date,
}

impl CardState {
    pub fn new(today: Date) -> Self {
        Self {
            ease: START_EASE,
            interval: 0,
            reps: 0,
            lapses: 0,
            due: today,
        }
    }

    /// The card after being graded on `today`.
    pub fn graded(&self, grade: Grade, today: Date) -> CardState {
        // Right after a wrong answer the card comes back in the same session.
        // Those repeats must not change the ease again (SM-2 rule).
        let relearning = self.lapses > 0 && self.interval == 0;
        let ease = if relearning {
            self.ease
        } else {
            // SM-2 quality: Again 2, Hard 3, Good 4, Easy 5.
            let miss = f64::from(4 - grade as u8);
            (self.ease + 0.1 - miss * (0.08 + miss * 0.02)).max(MIN_EASE)
        };
        if grade == Grade::Again {
            return CardState {
                ease,
                interval: 0,
                reps: 0,
                lapses: self.lapses + u32::from(!relearning),
                due: today,
            };
        }
        let interval = match (self.reps, grade) {
            (0, Grade::Easy) => 4,
            (0, _) => 1,
            (1, Grade::Hard) => 3,
            (1, Grade::Good) => 6,
            (1, _) => 8,
            _ => {
                // Each better grade waits at least a day longer than the one below.
                let grow = |by: f64| (self.interval as f64 * by).round() as i64;
                let hard = grow(1.2).max(self.interval + 1);
                let good = grow(ease).max(hard + 1);
                match grade {
                    Grade::Hard => hard,
                    Grade::Good => good,
                    _ => grow(ease * 1.3).max(good + 1),
                }
            }
        }
        .min(MAX_INTERVAL);
        CardState {
            ease,
            interval,
            reps: self.reps + 1,
            lapses: self.lapses,
            due: today.plus(interval),
        }
    }

    /// The interval each grade would give, for the labels on the buttons.
    pub fn previews(&self, today: Date) -> [i64; 4] {
        Grade::ALL.map(|g| self.graded(g, today).interval)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn day(s: &str) -> Date {
        Date::parse(s).unwrap()
    }

    #[test]
    fn good_answers_space_out() {
        let mut t = day("2026-12-13");
        let mut c = CardState::new(t);
        let mut seen = Vec::new();
        for _ in 0..4 {
            c = c.graded(Grade::Good, t);
            seen.push(c.interval);
            t = c.due;
        }
        assert_eq!(seen, [1, 6, 15, 38]); // 6 × 2.5, 15 × 2.5
        assert!((c.ease - 2.5).abs() < 1e-9);
        assert_eq!(c.reps, 4);
    }

    #[test]
    fn again_restarts_and_counts_one_lapse() {
        let t = day("2026-12-13");
        let mut c = CardState::new(t);
        for _ in 0..3 {
            c = c.graded(Grade::Good, c.due);
        }
        let wrong = c.graded(Grade::Again, t);
        assert_eq!((wrong.interval, wrong.reps, wrong.lapses), (0, 0, 1));
        assert_eq!(wrong.due, t);
        assert!((wrong.ease - 2.18).abs() < 1e-9);
        // Wrong again in the same session: no further penalty.
        let twice = wrong.graded(Grade::Again, t);
        assert_eq!(twice, wrong);
        let ok = twice.graded(Grade::Good, t);
        assert_eq!((ok.interval, ok.lapses), (1, 1));
        assert!((ok.ease - 2.18).abs() < 1e-9);
    }

    #[test]
    fn ease_has_a_floor_and_grades_stay_in_order() {
        let mut c = CardState::new(day("2026-12-13"));
        for n in 0..12 {
            c = c.graded(Grade::Hard, c.due);
            let [again, hard, good, easy] = c.previews(c.due);
            assert!(again < hard && hard < good && good < easy, "step {n}");
        }
        assert!((c.ease - MIN_EASE).abs() < 1e-9);
    }

    #[test]
    fn intervals_are_capped() {
        let mut c = CardState::new(day("2026-12-13"));
        for _ in 0..40 {
            c = c.graded(Grade::Easy, c.due);
        }
        assert_eq!(c.interval, MAX_INTERVAL);
    }
}
