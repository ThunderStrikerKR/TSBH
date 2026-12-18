import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { existsSync, readFileSync } from "node:fs";
import { extname } from "node:path";
import { fileURLToPath } from "node:url";

const root = fileURLToPath(new URL("../", import.meta.url));
const roots = ["egui-app/src", "src", "src-tauri/src", "src-tauri/resources", "crates"];
const textExtensions = new Set([
  ".rs", ".json", ".jsonc", ".ts", ".tsx", ".js", ".mjs", ".html", ".svg",
  ".css", ".toml", ".rc", ".nsi", ".wxs", ".ps1", ".ftl", ".po", ".yaml", ".yml",
]);
// Check authored application text, not historical documentation or user data.
// Address parsers may accept the characters in imported addresses; their regex
// character classes use the regex engine's hex syntax, not UI string escapes.
const dotCodePoints = new Set([0x00b7, 0x0387, 0x2027, 0x2219, 0x22c5, 0x30fb, 0xff65]);
const literalDots = [...dotCodePoints].map(cp => String.fromCodePoint(cp)).join("");
const dotPattern = new RegExp(
  String.raw`[${literalDots}]|\\u(?:\{([0-9a-f]+)\}|([0-9a-f]{4}))|\\x([0-9a-f]{2})|&#(?:x([0-9a-f]+)|([0-9]+));|&(middot|centerdot|interpunct|sdot);`, "gi",
);

function violations(path, source) {
  const found = [];
  for (const [lineIndex, line] of source.split(/\r?\n/).entries()) {
    for (const match of line.matchAll(dotPattern)) {
      const [, braced, unicode, byte, hexEntity, decEntity, named] = match;
      const cp = named ? (named.toLowerCase() === "sdot" ? 0x22c5 : 0x00b7)
        : decEntity ? Number.parseInt(decEntity, 10)
        : braced || unicode || byte || hexEntity
          ? Number.parseInt(braced || unicode || byte || hexEntity, 16)
          : match[0].codePointAt(0);
      if (dotCodePoints.has(cp)) {
        found.push(`${path}:${lineIndex + 1}:${match.index + 1}: middle dot U+${cp.toString(16).toUpperCase().padStart(4, "0")} is forbidden in application text`);
      }
    }
  }
  return found;
}

function selfTest() {
  for (const cp of dotCodePoints) {
    const hex = cp.toString(16);
    for (const representation of [String.fromCodePoint(cp), "\\u{" + hex + "}", "\\u" + hex.padStart(4, "0"), "&#" + cp + ";", "&#x" + hex + ";"]) {
      assert.equal(violations("test.rs", "label: \"A" + representation + "B\"").length, 1, representation);
    }
  }
  for (const representation of ["\\xB7", "&middot;", "&CenterDot;", "&sdot;"]) {
    assert.equal(violations("test.rs", "A" + representation + "B").length, 1, representation);
  }
  assert.deepEqual(violations("test.rs", "A / B, C and D\nr\"[0-9\\x{00B7}.]\""), []);
  assert.match(violations("line.rs", "first\nA" + String.fromCodePoint(0x00b7) + "B")[0], /^line\.rs:2:2:/);
}

selfTest();
const names = execFileSync("git", ["ls-files", "-z", "--cached", "--others", "--exclude-standard", "--", ...roots], { cwd: root, encoding: "utf8" });
const files = [...new Set(names.split("\0"))].filter(path => textExtensions.has(extname(path)) && existsSync(new URL("../" + path, import.meta.url)));
assert(files.length > 0, "No application sources found for the middle-dot gate");
const problems = files.flatMap(path => violations(path, readFileSync(new URL("../" + path, import.meta.url), "utf8")));
for (const problem of problems) console.error(problem);
console.log(`UI_MIDDLE_DOT_GATE: ${files.length} files, ${problems.length} violation(s)`);
if (problems.length) process.exitCode = 1;
