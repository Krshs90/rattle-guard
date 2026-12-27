//! How sure a finding is. It says how far to trust one, and not how bad it is: a
//! hole in a proof is bad if it is one, but most that we looked at were left there
//! on purpose.

mod levels;

/// The surest one is the greatest.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
#[allow(clippy::enum_variant_names)]
pub enum Sure {
    /// It depends on something that a scan can't read.
    Check,
    /// It follows from what the contract means, by our reading.
    Likely,
    /// The text decides it, or AnTT proved it.
    Sure,
}

impl Sure {
    pub fn as_str(self) -> &'static str {
        match self {
            Sure::Sure => "sure",
            Sure::Likely => "likely",
            Sure::Check => "check",
        }
    }

    /// As GitHub's code scanning has it.
    pub fn precision(self) -> &'static str {
        match self {
            Sure::Sure => "high",
            Sure::Likely => "medium",
            Sure::Check => "low",
        }
    }

    fn means(self) -> &'static str {
        match self {
            Sure::Sure => {
                "What this says is there in the text. Whether it matters is for you to judge."
            }
            Sure::Likely => "This goes by what the contract means, which a scan can read wrong.",
            Sure::Check => {
                "This depends on something that a scan can't read, so look before you act on it."
            }
        }
    }
}

/// How sure a rule is. A rule of the project's own finds the text that it names.
pub fn of(rule: &str) -> Sure {
    let known = levels::LEVELS.iter().find(|l| l.0 == rule);
    known.map_or(Sure::Sure, |l| l.1)
}

/// The same in words, with what the hand checks say of it.
pub fn explain(rule: &str) -> String {
    let how = of(rule);
    let (right, decided) = levels::LEVELS
        .iter()
        .find(|l| l.0 == rule)
        .map_or((0, 0), |l| (l.2, l.3));
    let checked = match decided {
        0 => "None of our hand checks has a finding of it that this version still reports.".into(),
        n => {
            format!("Of {n} in our hand checks that this version still reports, {right} are right.")
        }
    };
    format!("How sure: {}. {} {checked}", how.as_str(), how.means())
}
