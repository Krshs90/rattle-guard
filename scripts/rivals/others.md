Some of the others do things that rattle-guard doesn't:

- **One runs the code.** It finds inputs that break a function, works out loop invariants and writes proofs for AnTT to check.
- **One reads the tests too.** It says when a change weakens a test. rattle-guard reads the settings of CI for that since 0.12.0, and not the tests.
- **One lists only what changed**, with no verdict. For a team that reads every edit to a contract, that may be all it takes.

On this set, by kind of change:
