#!/usr/bin/env node
// Starts the program for this computer. It is in the package already, so
// nothing is downloaded, and installing runs no script.
"use strict";
const { spawn } = require("node:child_process");
const { chmodSync, existsSync } = require("node:fs");
const { join } = require("node:path");

const here = `${process.platform}-${process.arch}`;
const program = join(__dirname, here, process.platform === "win32" ? "rattle-guard.exe" : "rattle-guard");
if (!existsSync(program)) {
  console.error(`error: this package has no rattle-guard for ${here}. To build it, run: cargo install rattle-guard`);
  process.exit(2);
}

function start(mayRepeat) {
  const child = spawn(program, process.argv.slice(2), { stdio: "inherit" });
  child.on("error", (err) => {
    // Some package managers lose the bit that lets a file run.
    if (err.code === "EACCES" && mayRepeat) {
      try {
        chmodSync(program, 0o755);
        return start(false);
      } catch (_) {}
    }
    console.error(`error: can't start rattle-guard: ${err.message}`);
    process.exit(2);
  });
  // An editor that stops its language server stops this, so it stops that.
  const signals = ["SIGINT", "SIGTERM", "SIGHUP"];
  const pass = (signal) => child.kill(signal);
  signals.forEach((s) => process.on(s, pass));
  child.on("exit", (code, signal) => {
    signals.forEach((s) => process.off(s, pass));
    if (signal) process.kill(process.pid, signal);
    else process.exit(code ?? 2);
  });
}
start(true);
