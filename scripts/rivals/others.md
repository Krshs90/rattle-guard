Some of the others do things that rattle-guard doesn't:

- **One runs the code.** It finds inputs that break a function, works out loop invariants and writes proofs for AnTT to check.
- **One lists only what changed**, with no verdict. For a team that reads every edit to a contract, that may be all it takes.

- **One proves its answers.** We left it out of this test, since it needs Rattle. It has AnTT prove that two results pass a contract, and has Rattle prove a body that returns the wrong one. rattle-guard tries values, and only asks AnTT with `prove`.

On this set, by kind of change:
