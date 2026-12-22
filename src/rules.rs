use crate::model::{Category, Severity};

#[derive(Debug, Clone, Copy)]
pub struct RuleDef {
    pub id: &'static str,
    pub title: &'static str,
    pub severity: Severity,
    pub category: Category,
    pub summary: &'static str,
    pub threat_model_ref: &'static str,
    pub remediation: &'static str,
}

pub const RULES: &[RuleDef] = &[
    RuleDef {
        id: "RG001",
        title: "Vacuous Postcondition",
        severity: Severity::Critical,
        category: Category::SpecSoundness,
        summary: "Function postcondition (`ensures`) is trivially true (`true`, `⊤`, or `() ≡ ()`), allowing any behavior to pass proof checking.",
        threat_model_ref: "THREAT_MODEL.md — 'You still need to review the contracts and specifications'",
        remediation: "Replace the trivial postcondition with a meaningful functional specification constraining `result` and mutated state.",
    },
    RuleDef {
        id: "RG002",
        title: "Contradictory Precondition",
        severity: Severity::Critical,
        category: Category::SpecSoundness,
        summary: "Function precondition (`requires`) is unsatisfiable (`false` or `⊥`), making the function unreachable or vacuously proved.",
        threat_model_ref: "THREAT_MODEL.md — 'Review the contracts and specifications'",
        remediation: "Replace the contradictory precondition with the real domain constraint required by callers.",
    },
    RuleDef {
        id: "RG003",
        title: "Unproved Build Target",
        severity: Severity::Critical,
        category: Category::BuildVerification,
        summary: "Bazel build configuration disables proof verification (`proved = False`, `--unproved`, or `--output_groups=code`).",
        threat_model_ref: "THREAT_MODEL.md — 'Rattle makes no guarantees for a program that's built without proofs'",
        remediation: "Remove `proved = False`, `--unproved`, and `--output_groups=code` so Bazel verifies proofs on every build.",
    },
    RuleDef {
        id: "RG004",
        title: "Foreign FFI Axiom Boundary",
        severity: Severity::Critical,
        category: Category::AxiomBoundary,
        summary: "Declares an `extern` foreign function or block; its contract becomes an unverified axiom and drops verification from x86-64 bytes to MIR.",
        threat_model_ref: "THREAT_MODEL.md — 'With foreign code: one false axiom voids every guarantee, including memory safety'",
        remediation: "Replace foreign code with pure verified Rattle, or audit the generated `NAME.verdict.axioms` and isolate the FFI shim.",
    },
    RuleDef {
        id: "RG005",
        title: "Opted-In Proof Axiom",
        severity: Severity::High,
        category: Category::AxiomBoundary,
        summary: "Bazel target opts into non-empty `axioms = [...]`, or an `.antt` file declares an `axiom` or `postulate`.",
        threat_model_ref: "THREAT_MODEL.md — 'With axioms in proofs: consistency has not been proven'",
        remediation: "Prove the lemma constructively without custom axioms or postulates, or explicitly document and justify the TCB opt-in.",
    },
    RuleDef {
        id: "RG006",
        title: "Incomplete Proof Hole",
        severity: Severity::High,
        category: Category::ProofHygiene,
        summary: "Contains an unfinished proof hole or panic stub (`sorry`, `admit`, `todo!`, or `unimplemented!`).",
        threat_model_ref: "THREAT_MODEL.md — 'Proofs can't contain holes or add their own axioms'",
        remediation: "Complete the proof term in AnTT or replace the stub macro with a verified implementation.",
    },
    RuleDef {
        id: "RG007",
        title: "Active Verdict Axioms Artifact",
        severity: Severity::High,
        category: Category::AxiomBoundary,
        summary: "A `*.verdict.axioms` file contains active axiom entries assumed during program verification.",
        threat_model_ref: "THREAT_MODEL.md — 'Verifying a program prints these axioms and writes them to NAME.verdict.axioms'",
        remediation: "Inspect every listed axiom carefully; eliminate unnecessary foreign contracts or prove them inside Rattle.",
    },
    RuleDef {
        id: "RG008",
        title: "Unsafe Block or Impl Surface",
        severity: Severity::Medium,
        category: Category::UnsafeSurface,
        summary: "Uses `unsafe` block or `unsafe impl` in Rattle source, requiring manual separation-logic justification against the memory model.",
        threat_model_ref: "THREAT_MODEL.md — 'Standard library contracts rule out heap overflows, use after free, and double frees'",
        remediation: "Prefer safe verified abstractions; if `unsafe` is required, keep the block minimal and verify its safety invariant.",
    },
    RuleDef {
        id: "RG009",
        title: "Public Function Missing Contract",
        severity: Severity::Medium,
        category: Category::SpecSoundness,
        summary: "A public function (`pub fn`) omits an `ensures { ... }` postcondition contract, leaving its functional behavior unspecified.",
        threat_model_ref: "THREAT_MODEL.md — 'A verified executable meets main's contract'",
        remediation: "Add an `ensures { ... }` clause stating the exact functional guarantee for callers and human reviewers.",
    },
    RuleDef {
        id: "RG010",
        title: "Public Function Missing `#[total]`",
        severity: Severity::Low,
        category: Category::Termination,
        summary: "A public function omits `#[total]`, meaning non-termination or panicking is not ruled out at its signature.",
        threat_model_ref: "THREAT_MODEL.md — 'Terminates if main is total, no thread is starved'",
        remediation: "Annotate pure/terminating public functions with `#[total]` to guarantee termination and panic freedom.",
    },
    RuleDef {
        id: "RG011",
        title: "Prechecked Proof Trust",
        severity: Severity::Medium,
        category: Category::BuildVerification,
        summary: "Build rule references `prechecked_proofs`, shifting trust to whatever external artifact produced those proofs.",
        threat_model_ref: "THREAT_MODEL.md — 'If you tell Bazel to take prechecked proofs, you also trust whatever produced them'",
        remediation: "Verify proofs from source in CI/CD instead of consuming externally prechecked proof artifacts.",
    },
    RuleDef {
        id: "RG012",
        title: "Commented-Out Contract or Suppression",
        severity: Severity::Info,
        category: Category::ProofHygiene,
        summary: "Detected a commented-out `requires`/`ensures` contract or warning/audit suppression directive.",
        threat_model_ref: "THREAT_MODEL.md — 'Review the contracts and specifications'",
        remediation: "Remove stale commented-out contracts or restore the intended mathematical specification.",
    },
    RuleDef {
        id: "RG013",
        title: "Vacuous `panics_only_if` Clause",
        severity: Severity::High,
        category: Category::SpecSoundness,
        summary: "Function `panics_only_if` clause is trivially true (`true`, `⊤`, or `() ≡ ()`), effectively waiving panic freedom.",
        threat_model_ref: "THREAT_MODEL.md — 'Meets main's contract, including never panicking if the contract says so'",
        remediation: "Tighten `panics_only_if` to the exact condition under which a panic is permitted, or remove it to guarantee panic freedom.",
    },
];

pub fn rule_by_id(id: &str) -> &'static RuleDef {
    RULES
        .iter()
        .find(|r| r.id == id)
        .expect("rule id must exist in RULES registry")
}
