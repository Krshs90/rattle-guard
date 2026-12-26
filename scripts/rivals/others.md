Some of the others do things that rattle-guard doesn't:

- **One runs the code.** It finds inputs that break a function, works out loop invariants and writes proofs for AnTT to check.
- **One reads the whole pull request.** It also says when a change weakens the tests or the CI that would have caught a mistake.
- **One goes field by field.** It says which fields of a `&mut` a contract no longer promises anything about.
- **One lists only what changed**, with no verdict. For a team that reads every edit to a contract, that may be all it takes.

On this set, by kind of change:
