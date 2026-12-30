#!/bin/sh
# Installs the committed formula with Homebrew, as a user would, and tests it.
set -eu
brew tap proofgap/rattle-guard "$(git rev-parse --show-toplevel)"
brew install proofgap/rattle-guard/rattle-guard
brew test proofgap/rattle-guard/rattle-guard
rattle-guard --version
