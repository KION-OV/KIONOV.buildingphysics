//! A check has exactly one outcome. Failed checks are separate from open
//! checks. In particular, a possible exception requires review.
use super::{Outcome, Review};

#[derive(Default, Debug, Clone, Copy, PartialEq, Eq)]
pub struct Status {
    pub met: usize,
    pub failed: usize,
    pub missing: usize,
    pub documents: usize,
    pub review: usize,
    pub exceptions: usize,
}

impl Status {
    pub fn open(self) -> usize {
        self.missing + self.documents + self.review + self.exceptions
    }

    pub fn pending(self) -> usize {
        self.failed + self.open()
    }

    pub fn count(self, outcome: Outcome) -> usize {
        match outcome {
            Outcome::Met => self.met,
            Outcome::Failed => self.failed,
            Outcome::Missing => self.missing,
            Outcome::Document => self.documents,
            Outcome::Review => self.review,
            Outcome::Exception => self.exceptions,
        }
    }
}

impl Review {
    pub fn status(&self) -> Status {
        let mut result = Status::default();
        for check in &self.checks {
            match check.outcome {
                Outcome::Met => result.met += 1,
                Outcome::Failed => result.failed += 1,
                Outcome::Missing => result.missing += 1,
                Outcome::Document => result.documents += 1,
                Outcome::Review => result.review += 1,
                Outcome::Exception => result.exceptions += 1,
            }
        }
        result
    }
}
