use crate::model::{Finding, SeverityCounts, TcbStatus};

pub struct ScoreResult {
    pub trust_score: u32,
    pub grade: &'static str,
    pub tcb_status: TcbStatus,
}

pub fn compute_score(findings: &[Finding], counts: &SeverityCounts) -> ScoreResult {
    let total_penalty: u32 = findings.iter().map(|f| f.severity.penalty()).sum();
    let mut score = 100u32.saturating_sub(total_penalty);

    // Hard cap: any Critical finding prevents a passing grade.
    if counts.critical > 0 && score > 49 {
        score = 49;
    }

    let grade = match score {
        97..=100 => "A+",
        90..=96 => "A",
        80..=89 => "B",
        70..=79 => "C",
        60..=69 => "D",
        _ => "F",
    };

    let tcb_status = if counts.critical > 0 {
        TcbStatus::UnverifiedOrCompromised
    } else if counts.high > 0 || counts.medium > 0 {
        TcbStatus::ReviewRequired
    } else {
        TcbStatus::VerifiedClean
    };

    ScoreResult {
        trust_score: score,
        grade,
        tcb_status,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Category, Severity};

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
        }
    }

    #[test]
    fn clean_crate_gets_a_plus() {
        let findings = vec![];
        let counts = SeverityCounts::from_findings(&findings);
        let s = compute_score(&findings, &counts);
        assert_eq!(s.trust_score, 100);
        assert_eq!(s.grade, "A+");
        assert_eq!(s.tcb_status, TcbStatus::VerifiedClean);
    }

    #[test]
    fn single_critical_caps_score_at_49() {
        let findings = vec![make_finding(Severity::Critical)];
        let counts = SeverityCounts::from_findings(&findings);
        let s = compute_score(&findings, &counts);
        assert_eq!(s.trust_score, 49);
        assert_eq!(s.grade, "F");
        assert_eq!(s.tcb_status, TcbStatus::UnverifiedOrCompromised);
    }

    #[test]
    fn high_finding_triggers_review_required() {
        let findings = vec![make_finding(Severity::High)];
        let counts = SeverityCounts::from_findings(&findings);
        let s = compute_score(&findings, &counts);
        assert_eq!(s.trust_score, 88);
        assert_eq!(s.grade, "B");
        assert_eq!(s.tcb_status, TcbStatus::ReviewRequired);
    }
}
