use crate::model::{CrateMetrics, Finding, Severity, SeverityCounts, TcbStatus};
use crate::rules::{is_own, ONLY_COVERAGE};

pub struct ScoreResult {
    pub scored: bool,
    pub trust_score: u32,
    pub grade: &'static str,
    pub tcb_status: TcbStatus,
}

const MAX_MEDIUM_PENALTY: u32 = 30;
const MAX_LOW_PENALTY: u32 = 10;
/// A grade is for a whole, so there is none if most of it promises nothing.
const GRADED_FROM: u32 = 50;

/// How sound what is there is, from what is wrong with it. How much is there is
/// `CrateMetrics::covered`, so that a project isn't graded down for being unfinished.
pub fn compute_score(findings: &[Finding], metrics: &CrateMetrics) -> ScoreResult {
    if findings.iter().any(Finding::is_unread) {
        return ScoreResult {
            scored: false,
            trust_score: 0,
            grade: "N/A",
            tcb_status: TcbStatus::NotParsed,
        };
    }
    let wrong: Vec<Finding> = findings
        .iter()
        .filter(|f| !ONLY_COVERAGE.contains(&f.rule_id) && !is_own(f.rule_id))
        .cloned()
        .collect();
    let counts = SeverityCounts::from_findings(&wrong);
    // Code that promises nothing would get full marks for it.
    let is_silent = metrics.fn_count == 0 || metrics.promises_nothing(findings);
    if is_silent && counts.critical + counts.high + counts.medium == 0 {
        return ScoreResult {
            scored: false,
            trust_score: 0,
            grade: "N/A",
            tcb_status: TcbStatus::NotEnoughData,
        };
    }

    let mut crit_high_penalty = 0u32;
    let mut med_penalty = 0u32;
    let mut low_penalty = 0u32;

    for f in &wrong {
        match f.severity {
            Severity::Critical | Severity::High => {
                crit_high_penalty += f.severity.penalty();
            }
            Severity::Medium => {
                med_penalty = (med_penalty + f.severity.penalty()).min(MAX_MEDIUM_PENALTY);
            }
            Severity::Low => {
                low_penalty = (low_penalty + f.severity.penalty()).min(MAX_LOW_PENALTY);
            }
            Severity::Info => {}
        }
    }

    let total_penalty = crit_high_penalty + med_penalty + low_penalty;
    let mut score = 100u32.saturating_sub(total_penalty);

    if counts.critical > 0 && score > 49 {
        score = 49;
    }

    let is_graded = metrics
        .covered()
        .is_none_or(|covered| covered >= GRADED_FROM);
    let grade = match score {
        _ if !is_graded => "N/A",
        97..=100 if metrics.is_worked_out() => "A+",
        90..=100 => "A",
        80..=89 => "B",
        70..=79 => "C",
        60..=69 => "D",
        _ => "F",
    };

    let tcb_status = if counts.critical > 0 {
        TcbStatus::UnverifiedOrCompromised
    } else if counts.high > 0 || counts.medium > 0 {
        TcbStatus::ReviewRequired
    } else if findings.iter().any(|f| !is_own(f.rule_id)) {
        TcbStatus::MinorFindings
    } else {
        TcbStatus::NoFindings
    };

    ScoreResult {
        scored: true,
        trust_score: score,
        grade,
        tcb_status,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Category;

    /// A crate with a contract on each of this many functions.
    fn with(fn_count: usize) -> CrateMetrics {
        CrateMetrics {
            fn_count,
            pub_fn_count: fn_count,
            ensures_count: fn_count,
            ..CrateMetrics::default()
        }
    }

    fn make_finding(severity: Severity) -> Finding {
        Finding {
            rule_id: "RG001",
            severity,
            category: Category::SpecSoundness,
            title: "Test",
            file: "lib.rt".to_string(),
            line: 1,
            column: 1,
            snippet: String::new(),
            message: String::new(),
            remediation: "",
            count: 1,
            proved: None,
            allowed: None,
        }
    }

    /// Without its contracts, the Rattle code in `proved/score` is plain Rust.
    #[test]
    fn agrees_with_the_rattle_code() {
        const GRID: [usize; 4] = [6, 10, 8, 8];
        let rattle = include_str!("../proved/score/src/main.rt");
        let (code, _) = rattle.split_once("/// Exits with").unwrap();
        let mut rust: String = code
            .lines()
            .filter(|l| !l.trim_start().starts_with("ensures") && !l.starts_with("#![total]"))
            .flat_map(|l| [l, "\n"])
            .collect();
        let [c, h, m, l] = GRID;
        rust.push_str(&format!(
            "fn main() {{ for c in 0..{c} {{ for h in 0..{h} {{ for m in 0..{m} {{ for l in 0..{l} {{
                println!(\"{{}}\", score(c, h, m, l)); }} }} }} }} }}"
        ));
        let dir = std::env::temp_dir().join(format!("rattle-guard-score-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let (source, program) = (dir.join("score.rs"), dir.join("score.exe"));
        std::fs::write(&source, rust).unwrap();
        let rustc = std::env::var_os("RUSTC").unwrap_or_else(|| "rustc".into());
        let built = std::process::Command::new(rustc)
            .args(["--edition=2021", "-o"])
            .args([&program, &source])
            .status()
            .unwrap();
        assert!(built.success());
        let output = std::process::Command::new(&program).output().unwrap();
        std::fs::remove_dir_all(&dir).unwrap();
        let text = String::from_utf8(output.stdout).unwrap();
        let mut answers = text.lines().map(|l| l.parse::<u32>().unwrap());
        for at in 0..c * h * m * l {
            let counts = [at / (h * m * l), at / (m * l) % h, at / l % m, at % l];
            let findings: Vec<Finding> = [
                Severity::Critical,
                Severity::High,
                Severity::Medium,
                Severity::Low,
            ]
            .into_iter()
            .zip(counts)
            .flat_map(|(severity, n)| (0..n).map(move |_| make_finding(severity)))
            .collect();
            let ours = compute_score(&findings, &with(1));
            assert_eq!(Some(ours.trust_score), answers.next(), "{counts:?}");
        }
        assert_eq!(answers.next(), None);
    }

    #[test]
    fn clean_crate_gets_a_plus() {
        let findings = vec![];
        let s = compute_score(&findings, &with(1));
        assert_eq!(s.trust_score, 100);
        assert_eq!(s.grade, "A+");
        assert_eq!(s.tcb_status, TcbStatus::NoFindings);
    }

    #[test]
    fn nothing_to_check_is_not_scored() {
        let s = compute_score(&[], &with(0));
        assert!(!s.scored);
        assert_eq!(s.grade, "N/A");
        assert_eq!(s.tcb_status, TcbStatus::NotEnoughData);
    }

    #[test]
    fn single_critical_caps_score_at_49() {
        let findings = vec![make_finding(Severity::Critical)];
        let s = compute_score(&findings, &with(1));
        assert_eq!(s.trust_score, 49);
        assert_eq!(s.grade, "F");
        assert_eq!(s.tcb_status, TcbStatus::UnverifiedOrCompromised);
    }

    #[test]
    fn high_finding_triggers_review_required() {
        let findings = vec![make_finding(Severity::High)];
        let s = compute_score(&findings, &with(1));
        assert_eq!(s.trust_score, 88);
        assert_eq!(s.grade, "B");
        assert_eq!(s.tcb_status, TcbStatus::ReviewRequired);
    }

    #[test]
    fn medium_and_low_penalties_are_capped() {
        let mut findings = Vec::new();
        for _ in 0..20 {
            findings.push(make_finding(Severity::Medium));
        }
        for _ in 0..50 {
            findings.push(make_finding(Severity::Low));
        }
        let s = compute_score(&findings, &with(1));

        assert_eq!(s.trust_score, 60);
        assert_eq!(s.grade, "D");
        assert_eq!(s.tcb_status, TcbStatus::ReviewRequired);
    }

    #[test]
    fn what_is_missing_does_not_count_as_wrong() {
        let missing = Finding {
            rule_id: "RG009",
            ..make_finding(Severity::Medium)
        };
        let s = compute_score(std::slice::from_ref(&missing), &with(1));
        assert_eq!(
            (s.trust_score, s.tcb_status),
            (100, TcbStatus::MinorFindings)
        );

        // Most of a crate that promises nothing gets no grade, however sound the rest is.
        let part = CrateMetrics {
            ensures_count: 4,
            ..with(10)
        };
        let s = compute_score(&[], &part);
        assert_eq!((s.trust_score, s.grade), (100, "N/A"));

        // But nothing at all isn't perfect.
        let bare = CrateMetrics {
            ensures_count: 0,
            ..with(3)
        };
        let s = compute_score(std::slice::from_ref(&missing), &bare);
        assert_eq!((s.scored, s.tcb_status), (false, TcbStatus::NotEnoughData));
        // A program with no public function, whose `main` promises nothing.
        let program = CrateMetrics {
            fn_count: 2,
            ..CrateMetrics::default()
        };
        assert!(!compute_score(&[missing], &program).scored);
        let s = compute_score(&[make_finding(Severity::Critical)], &bare);
        assert_eq!((s.scored, s.trust_score), (true, 49));
    }
}
