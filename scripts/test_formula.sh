#!/bin/sh
# Installs the committed formula with Homebrew, as a user would, and tests it.
set -eu
brew tap krshs90/rattle-guard "$(git rev-parse --show-toplevel)"
brew install krshs90/rattle-guard/rattle-guard
brew test krshs90/rattle-guard/rattle-guard
rattle-guard --version
