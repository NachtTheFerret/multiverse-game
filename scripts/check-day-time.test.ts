import { spawnSync } from "node:child_process";
import { chmodSync, mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { delimiter, join } from "node:path";

import { describe, expect, it, onTestFinished } from "vitest";

const script = join(import.meta.dirname, "check-day-time.sh");

const executable = (path: string, lines: string[]) => {
  writeFileSync(path, ["#!/usr/bin/env bash", ...lines].join("\n"));
  chmodSync(path, 0o755);
};

/** What each side prints for a day of acts; a base without it refuses to take it. */
type Acts = { base: string; branch: string };

/** The exit code of the check when the lab of each side prints that line for a day. */
const run = (base: string, branch: string, acts: Partial<Acts> = {}) => {
  const folder = mkdtempSync(join(tmpdir(), "day-time-"));
  onTestFinished(() => rmSync(folder, { recursive: true, force: true }));
  mkdirSync(join(folder, "bin"));
  // A `cargo` that "builds" a lab printing the line of the side asked for.
  executable(join(folder, "bin", "cargo"), [
    'target="${@: -1}"',
    'line="$BRANCH_LINE"; acts="$BRANCH_ACTS"',
    'if [[ $target == target/base ]]; then line="$BASE_LINE"; acts="$BASE_ACTS"; fi',
    'mkdir -p "$target/release"',
    'cat > "$target/release/lab" <<END',
    "#!/usr/bin/env bash",
    'if [[ " \\$* " != *" acts "* ]]; then echo "$line"; exit 0; fi',
    'if [[ -z "$acts" ]]; then exit 1; fi',
    'echo "$acts"',
    "END",
    'chmod +x "$target/release/lab"',
  ]);
  return spawnSync("bash", [script, "elsewhere"], {
    cwd: folder,
    env: {
      ...process.env,
      PATH: `${join(folder, "bin")}${delimiter}${process.env["PATH"] ?? ""}`,
      BASE_LINE: base,
      BRANCH_LINE: branch,
      BASE_ACTS: acts.base ?? base,
      BRANCH_ACTS: acts.branch ?? branch,
    },
  }).status;
};

const day = (seconds: string) => `people: median ${seconds} s, worst 9.000 s`;

// The check runs on the Linux runner of CI.
describe.skipIf(process.platform === "win32")("check-day-time", () => {
  it("passes a day within the limit of the base", () => {
    expect(run(day("0.400"), day("0.450"))).toBe(0);
  });

  it("fails a day slower than the limit allows", () => {
    expect(run(day("0.400"), day("0.470"))).toBe(1);
  });

  it("fails a day of acts slower than the limit allows", () => {
    const acts = { base: day("0.100"), branch: day("0.200") };

    expect(run(day("0.400"), day("0.400"), acts)).toBe(1);
  });

  it("leaves the day of acts out when the base cannot take it", () => {
    expect(run(day("0.400"), day("0.400"), { base: "", branch: day("9.000") })).toBe(0);
  });

  it("fails when no time can be read, rather than passing unmeasured", () => {
    expect(run(day("0.400"), "a day took a while")).not.toBe(0);
  });
});
