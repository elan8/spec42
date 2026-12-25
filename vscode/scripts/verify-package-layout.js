#!/usr/bin/env node

const fs = require("fs");
const path = require("path");
const yauzl = require("yauzl");

function usage() {
  console.error("Usage: node scripts/verify-package-layout.js --vsix <path> [--target <platform> --version <version>]");
  process.exit(2);
}

const argumentIndex = process.argv.indexOf("--vsix");
if (argumentIndex < 0 || !process.argv[argumentIndex + 1]) {
  usage();
}

const vsixPath = path.resolve(process.argv[argumentIndex + 1]);
if (!fs.existsSync(vsixPath)) {
  throw new Error(`VSIX does not exist: ${vsixPath}`);
}

const targetIndex = process.argv.indexOf("--target");
const versionIndex = process.argv.indexOf("--version");
const target = targetIndex >= 0 ? process.argv[targetIndex + 1] : undefined;
const version = versionIndex >= 0 ? process.argv[versionIndex + 1] : undefined;
if ((targetIndex >= 0 || versionIndex >= 0) && (!target || !version)) {
  usage();
}

const requiredEntries = new Set(["extension/package.json"]);

const serverEntry = target && `extension/server/${target}/spec42${target.startsWith("win32-") ? ".exe" : ""}`;
if (target) {
  requiredEntries.add("extension.vsixmanifest");
  requiredEntries.add(serverEntry);
}

yauzl.open(vsixPath, { lazyEntries: true }, (openError, archive) => {
  if (openError) {
    throw openError;
  }

  archive.on("entry", (entry) => {
    requiredEntries.delete(entry.fileName);
    if (entry.fileName.startsWith("extension/media/pdfjs/")) {
      throw new Error(`Unexpected PDF preview asset: ${entry.fileName}`);
    }
    if (target && entry.fileName.startsWith("extension/server/") &&
        !entry.fileName.endsWith("/") && entry.fileName !== serverEntry) {
      throw new Error(`Unexpected server entry for ${target}: ${entry.fileName}`);
    }
    if (target && entry.fileName === serverEntry && entry.uncompressedSize === 0) {
      throw new Error(`Packaged server is empty: ${serverEntry}`);
    }
    if (entry.fileName === "extension/package.json" || (target && entry.fileName === "extension.vsixmanifest")) {
      archive.openReadStream(entry, (error, stream) => {
        if (error) throw error;
        const chunks = [];
        stream.on("data", (chunk) => chunks.push(chunk));
        stream.on("error", (streamError) => { throw streamError; });
        stream.on("end", () => {
          const contents = Buffer.concat(chunks).toString("utf8");
          if (entry.fileName === "extension.vsixmanifest") {
            const identity = contents.match(/<Identity\b[^>]*>/)?.[0];
            if (!identity?.includes(`TargetPlatform="${target}"`) || !identity.includes(`Version="${version}"`)) {
              throw new Error(`VSIX manifest does not declare ${target} version ${version}`);
            }
          } else {
            const manifest = JSON.parse(contents);
            if (target && manifest.version !== version) {
              throw new Error(`VSIX package.json does not declare version ${version}`);
            }
            if (/spec42Elan8Tools|spec42\.(doc42|elan8Tools)\./.test(contents)) {
              throw new Error("VSIX package.json still contributes ModelApps");
            }
          }
          archive.readEntry();
        });
      });
      return;
    }
    archive.readEntry();
  });
  archive.on("end", () => {
    if (requiredEntries.size > 0) {
      throw new Error(
        `VSIX is missing required entries: ${[...requiredEntries].sort().join(", ")}`,
      );
    }
    console.log(`Verified required assets in ${path.basename(vsixPath)}`);
  });
  archive.readEntry();
});
