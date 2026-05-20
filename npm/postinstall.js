const fs = require("fs");
const path = require("path");
const os = require("os");
const https = require("https");

const version = require("./package.json").version;

const platform = os.platform();
const arch = os.arch();

let fileName = "";

if (platform === "darwin") {
  fileName = arch === "arm64" ? "mynahq-macos-arm64" : "mynahq-macos-x64";
} else if (platform === "linux") {
  fileName = "mynahq-linux-x86_64";
} else if (platform === "win32") {
  fileName = "mynahq-windows-x86_64.exe";
} else {
  console.error("Unsupported platform");
  process.exit(1);
}

const url = `https://github.com/jainmohit535/mynahq-mock-server/releases/download/v${version}/${fileName}`;

const outputDir = path.join(__dirname, "bin");

if (!fs.existsSync(outputDir)) {
  fs.mkdirSync(outputDir);
}

const outputFile = path.join(
  outputDir,
  platform === "win32" ? "mynahq.exe" : "mynahq"
);

console.log(`Downloading ${fileName}`);

const file = fs.createWriteStream(outputFile);

function download(url, dest) {
  https.get(url, (response) => {
    // HANDLE REDIRECTS
    if (response.statusCode === 301 || response.statusCode === 302) {
      return download(response.headers.location, dest);
    }

    // HANDLE ERRORS
    if (response.statusCode !== 200) {
      console.error(`Download failed: ${response.statusCode}`);
      process.exit(1);
    }

    const file = fs.createWriteStream(dest);

    response.pipe(file);

    file.on("finish", () => {
      file.close();

      if (platform !== "win32") {
        fs.chmodSync(dest, 0o755);
      }

      console.log("MynahQ installed successfully");
    });
  });
}

console.log(`Downloading ${fileName}...`);

download(url, outputFile);

// https.get(url, (response) => {
//   console.log(response.statusCode);
//   console.log("location", response.headers.location);

//   if (response.statusCode === 301 || response.statusCode === 302) {
//     return download(response.headers.location, dest);
//   }

//   // HANDLE ERRORS
//   if (response.statusCode !== 200) {
//     console.error(`Download failed: ${response.statusCode}`);
//     process.exit(1);
//   }

//   response.pipe(file);

//   file.on("finish", () => {
//     file.close();

//     if (platform !== "win32") {
//       fs.chmodSync(outputFile, 0o755);
//     }

//     console.log("Mynahq installed successfully");
//   });
// });
