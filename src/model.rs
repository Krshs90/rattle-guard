use std::collections::BTreeMap;
use std::fmt;

use crate::rules::rule_by_id;
use crate::scanner::is_test_path;
use crate::suggest::{Fix, Span};
use crate::sure::Sure;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Severity {
    Info,
    Low,
    Medium,
    High,
    Critical,
}

impl Severity {
    pub fn as_str(self) -> &'static str {
        match self {
            Severity::Critical => "critical",
            Severity::High => "high",
            Severity::Medium => "medium",
            Severity::Low => "low",
            Severity::Info => "info",
        }
    }

    pub fn upper_str(self) -> &'static str {
        match self {
            Severity::Critical => "CRITICAL",
            Severity::High => "HIGH",
            Severity::Medium => "MEDIUM",
            Severity::Low => "LOW",
            Severity::Info => "INFO",
        }
    }

    pub fn sarif_level(self) -> &'static str {
        match self {
            Severity::Critical | Severity::High => "error",
            Severity::Medium => "warning",
            Severity::Low | Severity::Info => "note",
        }
    }

    pub fn penalty(self) -> u32 {
        match self {
            Severity::Critical => 25,
            Severity::High => 12,
            Severity::Medium => 5,
            Severity::Low => 2,
            Severity::Info => 0,
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "critical" => Some(Severity::Critical),
            "high" => Some(Severity::High),
            "medium" => Some(Severity::Medium),
            "low" => Some(Severity::Low),
            "info" => Some(Severity::Info),
            _ => None,
        }
    }
}

impl fmt::Display for Severity {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.upper_str())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Category {
    SpecSoundness,
    BuildVerification,
    AxiomBoundary,
    UnsafeSurface,
    Termination,
    ProofHygiene,
    OwnRule,
}

impl Category {
    pub fn as_str(self) -> &'static str {
        match self {
            Category::SpecSoundness => "Spec Soundness",
            Category::BuildVerification => "Build Verification",
            Category::AxiomBoundary => "Axiom Boundary",
            Category::UnsafeSurface => "Unsafe Surface",
            Category::Termination => "Termination",
            Category::ProofHygiene => "Proof Hygiene",
            Category::OwnRule => "Project Rule",
        }
    }
}

impl fmt::Display for Category {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Finding {
    pub rule_id: &'static str,
    pub severity: Severity,
    pub category: Category,
    pub title: &'static str,
    pub file: String,
    pub line: usize,
    pub column: usize,
    pub snippet: String,
    pub message: String,
    pub remediation: &'static str,
    /// How many of the same this stands for.
    pub count: usize,
    /// With `scan --prove`, whether AnTT proved what this says. `None` if it
    /// wasn't asked, as for a rule that isn't about what a contract means.
    pub proved: Option<bool>,
    /// Why the code accepts this, if a comment there does.
    pub allowed: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CrateMetrics {
    pub rt_files: usize,
    pub rt_lines: usize,
    pub antt_spec_files: usize,
    pub antt_spec_lines: usize,
    pub antt_proof_files: usize,
    pub antt_proof_lines: usize,
    pub bazel_files: usize,
    pub verdict_axiom_files: usize,
    /// Files that end in `.rt` and are Lean or a web template, which this doesn't read.
    pub foreign_files: usize,
    /// All functions, public or not.
    pub fn_count: usize,
    pub pub_fn_count: usize,
    pub ensures_count: usize,
    pub total_count: usize,
    pub unsafe_count: usize,
    pub extern_count: usize,
    pub axiom_count: usize,
    pub hole_count: usize,
    pub unproved_targets: usize,
    /// The public contracts, and how many of them this can work out.
    pub promised: usize,
    pub decided: usize,
}

impl CrateMetrics {
    /// Only how much was read, for a file that promises nobody anything.
    pub fn sizes(self) -> CrateMetrics {
        CrateMetrics {
            rt_files: self.rt_files,
            rt_lines: self.rt_lines,
            antt_spec_files: self.antt_spec_files,
            antt_spec_lines: self.antt_spec_lines,
            antt_proof_files: self.antt_proof_files,
            antt_proof_lines: self.antt_proof_lines,
            bazel_files: self.bazel_files,
            verdict_axiom_files: self.verdict_axiom_files,
            foreign_files: self.foreign_files,
            ..CrateMetrics::default()
        }
    }

    /// Whether nearly all contracts are ones that this can work out. If not, a
    /// project without a finding isn't one without a fault.
    pub fn is_worked_out(&self) -> bool {
        self.decided * 10 >= self.promised * 9
    }

    pub fn add(&mut self, other: &CrateMetrics) {
        self.rt_files += other.rt_files;
        self.rt_lines += other.rt_lines;
        self.antt_spec_files += other.antt_spec_files;
        self.antt_spec_lines += other.antt_spec_lines;
        self.antt_proof_files += other.antt_proof_files;
        self.antt_proof_lines += other.antt_proof_lines;
        self.bazel_files += other.bazel_files;
        self.verdict_axiom_files += other.verdict_axiom_files;
        self.foreign_files += other.foreign_files;
        self.fn_count += other.fn_count;
        self.pub_fn_count += other.pub_fn_count;
        self.ensures_count += other.ensures_count;
        self.total_count += other.total_count;
        self.unsafe_count += other.unsafe_count;
        self.extern_count += other.extern_count;
        self.axiom_count += other.axiom_count;
        self.hole_count += other.hole_count;
        self.unproved_targets += other.unproved_targets;
        self.promised += other.promised;
        self.decided += other.decided;
    }

    pub fn total_files(&self) -> usize {
        self.rt_files
            + self.antt_spec_files
            + self.antt_proof_files
            + self.bazel_files
            + self.verdict_axiom_files
    }

    /// Of 100 public functions, how many have a contract. `None` without any.
    pub fn covered(&self) -> Option<u32> {
        let all = self.pub_fn_count;
        (all > 0).then(|| (self.ensures_count * 100 / all) as u32)
    }

    /// Whether there is code that others see, or a `main`, and no contract on any.
    pub fn promises_nothing(&self, findings: &[Finding]) -> bool {
        let is_seen = self.pub_fn_count > 0 || findings.iter().any(|f| f.rule_id == "RG009");
        is_seen && self.ensures_count == 0
    }

    pub fn contract_coverage_pct(&self) -> f64 {
        if self.pub_fn_count == 0 {
            return 100.0;
        }
        (self.ensures_count as f64 / self.pub_fn_count as f64) * 100.0
    }

    pub fn total_coverage_pct(&self) -> f64 {
        if self.pub_fn_count == 0 {
            return 100.0;
        }
        (self.total_count as f64 / self.pub_fn_count as f64) * 100.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TcbStatus {
    NoFindings,
    MinorFindings,
    ReviewRequired,
    UnverifiedOrCompromised,
    NotEnoughData,
    /// A file wasn't read to its end, so nothing can be said of the whole.
    NotParsed,
}

impl TcbStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            TcbStatus::NoFindings => "NO_FINDINGS",
            TcbStatus::MinorFindings => "MINOR_FINDINGS",
            TcbStatus::NotEnoughData => "NOT_ENOUGH_DATA",
            TcbStatus::NotParsed => "NOT_PARSED",
            TcbStatus::ReviewRequired => "REVIEW_REQUIRED",
            TcbStatus::UnverifiedOrCompromised => "UNVERIFIED_OR_COMPROMISED",
        }
    }

    pub fn badge_color(self) -> &'static str {
        match self {
            TcbStatus::NoFindings => "brightgreen",
            TcbStatus::MinorFindings => "green",
            TcbStatus::NotEnoughData => "lightgrey",
            TcbStatus::NotParsed => "red",
            TcbStatus::ReviewRequired => "yellow",
            TcbStatus::UnverifiedOrCompromised => "red",
        }
    }

    pub fn hex_color(self) -> &'static str {
        match self {
            TcbStatus::NoFindings | TcbStatus::MinorFindings => "#22c55e",
            TcbStatus::ReviewRequired => "#eab308",
            TcbStatus::UnverifiedOrCompromised | TcbStatus::NotParsed => "#ef4444",
            TcbStatus::NotEnoughData => "#64748b",
        }
    }
}

impl fmt::Display for TcbStatus {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SeverityCounts {
    pub critical: usize,
    pub high: usize,
    pub medium: usize,
    pub low: usize,
    pub info: usize,
}

impl SeverityCounts {
    pub fn from_findings(findings: &[Finding]) -> Self {
        let mut counts = Self {
            critical: 0,
            high: 0,
            medium: 0,
            low: 0,
            info: 0,
        };
        for f in findings {
            match f.severity {
                Severity::Critical => counts.critical += 1,
                Severity::High => counts.high += 1,
                Severity::Medium => counts.medium += 1,
                Severity::Low => counts.low += 1,
                Severity::Info => counts.info += 1,
            }
        }
        counts
    }

    pub fn total(&self) -> usize {
        self.critical + self.high + self.medium + self.low + self.info
    }
}

#[derive(Debug, Clone)]
pub struct AuditReport {
    pub target: String,
    pub tool_version: &'static str,
    /// False when there was no Rattle function to check, or a file wasn't read
    /// to its end. The score is then 0.
    pub scored: bool,
    pub trust_score: u32,
    pub grade: &'static str,
    pub tcb_status: TcbStatus,
    pub counts: SeverityCounts,
    pub metrics: CrateMetrics,
    pub findings: Vec<Finding>,
    /// What the settings or a baseline kept out of this report.
    pub notes: Vec<String>,
    /// Exact edits that answer a finding, by file, for the formats that programs read.
    pub fixes: BTreeMap<String, Vec<(Fix, Span)>>,
    /// The scanned folder's place in its git repository, such as `crates/a/`.
    pub repo_prefix: String,
}

impl Finding {
    /// What AnTT proved of it, in a sentence.
    pub fn proof(&self) -> Option<&'static str> {
        (self.proved == Some(true)).then_some(match self.rule_id {
            "RG002" => "AnTT proved that no call meets it.",
            "RG040" => "AnTT proved that no answer meets it.",
            _ => "AnTT proved that every answer meets it.",
        })
    }

    /// How far to trust it, which isn't how bad it is.
    pub fn sure(&self) -> Sure {
        if self.proved == Some(true) {
            return Sure::Sure;
        }
        crate::sure::of(self.rule_id)
    }

    /// The message, what AnTT proved, and why the code accepts it.
    pub fn says(&self) -> String {
        let mut said = self.message.clone();
        if let Some(proof) = self.proof() {
            said = format!("{said} {proof}");
        }
        if let Some(why) = &self.allowed {
            said = format!("{said} Allowed by a comment in the code: {why}");
        }
        said
    }

    /// Whether this would count elsewhere, and is only about a test's own code.
    pub fn is_test_only(&self) -> bool {
        self.severity == Severity::Info
            && rule_by_id(self.rule_id).severity > Severity::Info
            && is_test_path(&self.file)
    }

    /// Whether this file wasn't read to its end, and isn't only for tests.
    pub fn is_unread(&self) -> bool {
        self.rule_id == crate::scanner::UNREAD && self.severity > Severity::Info
    }
}

impl AuditReport {
    pub fn fixes_for(&self, f: &Finding) -> impl Iterator<Item = &(Fix, Span)> {
        let all = self.fixes.get(&f.file).into_iter().flatten();
        let f = f.clone();
        all.filter(move |(fix, _)| fix.is_for(&f))
    }

    pub fn score_text(&self) -> String {
        if self.scored && self.grade == "N/A" {
            format!("{}/100", self.trust_score)
        } else if self.scored {
            format!("{}/100 ({})", self.trust_score, self.grade)
        } else {
            "not scored".to_string()
        }
    }

    /// Green is for a whole. A sound part of something is only blue.
    pub fn badge_color(&self) -> &'static str {
        if self.is_sound_part() {
            "blue"
        } else {
            self.tcb_status.badge_color()
        }
    }

    pub fn hex_color(&self) -> &'static str {
        if self.is_sound_part() {
            "#3b82f6"
        } else {
            self.tcb_status.hex_color()
        }
    }

    fn is_sound_part(&self) -> bool {
        use TcbStatus::{MinorFindings, NoFindings};
        let is_sound = matches!(self.tcb_status, NoFindings | MinorFindings);
        self.scored && self.grade == "N/A" && is_sound
    }

    /// The score, and how much of the code it is about. Neither says much alone.
    pub fn full_text(&self) -> String {
        match self.metrics.covered() {
            Some(covered) => format!("{}, {covered}% covered", self.score_text()),
            None => self.score_text(),
        }
    }

    /// The files that weren't read to their end.
    pub fn not_parsed(&self) -> Vec<&str> {
        let mut files: Vec<&str> = self
            .findings
            .iter()
            .filter(|f| f.is_unread())
            .map(|f| f.file.as_str())
            .collect();
        files.dedup();
        files
    }

    /// The files that weren't read, a line each, under what it is about. It goes
    /// before anything else that a report says. Empty if there are none.
    pub fn unread_lines(&self) -> Vec<String> {
        const SHOWN: usize = 20;
        let files = self.not_parsed();
        let Some(more) = files.len().checked_sub(1) else {
            return Vec::new();
        };
        let mut out = vec![if more == 0 {
            "This file could not be read to its end:".to_string()
        } else {
            format!(
                "These {} files could not be read to their end:",
                files.len()
            )
        }];
        out.extend(files.iter().take(SHOWN).map(|f| f.to_string()));
        if files.len() > SHOWN {
            out.push(format!("and {} more", files.len() - SHOWN));
        }
        out
    }

    /// Why there is no score, or nothing if there is one.
    pub fn not_scored(&self) -> Option<String> {
        if self.scored {
            return None;
        }
        Some(match self.not_parsed().len() {
            0 if self.metrics.promises_nothing(&self.findings) => {
                "Not scored: no public function here has a contract, so there is nothing to judge."
                    .to_string()
            }
            0 => "Not scored: no Rattle functions were found to check.".to_string(),
            1 => "Not scored: 1 file wasn't read to its end, so anything could be in the rest of it."
                .to_string(),
            n => format!("Not scored: {n} files weren't read to their end, so anything could be in the rest of them."),
        })
    }
}
