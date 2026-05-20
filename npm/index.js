#!/usr/bin/env node

const path = require("path");
const { spawn } = require("child_process");

const binaryName = process.platform === "win32" ? "mynahq.exe" : "mynahq";

const binaryPath = path.join(__dirname, "bin", binaryName);

const child = spawn(binaryPath, process.argv.slice(2), {
  stdio: "inherit",
});

child.on("exit", (code) => {
  process.exit(code);
});
