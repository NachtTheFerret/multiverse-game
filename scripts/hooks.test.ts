import { spawnSync } from "node:child_process";
import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";

import { describe, expect, it, onTestFinished } from "vitest";

import { commitMessageProblems, envFiles, workspaceScopes } from "#scripts/hooks";

const root = join(import.meta.dirname, "..");

/** A subject line of exactly `length` characters. */
const at = (length: number) => `fix(web): ${"a".repeat(length - "fix(web): ".length)}\n`;

/** The exit code of the hooks script, run as lefthook runs it. */
const run = (...args: string[]) =>
  spawnSync(process.execPath, [join(root, "scripts/hooks.ts"), ...args]).status;

describe("envFiles", () => {
  it("finds every .env file, in any folder, and leaves the examples", () => {
    expect(
      envFiles([
        ".env",
        "apps/web/.env",
        "apps\\web\\.env.local",
        "docker/.env.prod",
        "packages/db/.env.test",
        "apps/web/.env.example",
        "tooling/generators/turbo/generators/templates/nest-app/.env.example.hbs",
        "apps/api/src/env.ts",
        "docs/environments.md",
      ]),
    ).toEqual([
      ".env",
      "apps/web/.env",
      "apps\\web\\.env.local",
      "docker/.env.prod",
      "packages/db/.env.test",
    ]);
  });

  it("does not take an example for a name that only starts like one", () => {
    expect(envFiles([".env.example.local", ".env.examples"])).toEqual([
      ".env.example.local",
      ".env.examples",
    ]);
  });
});

describe("workspaceScopes", () => {
  it("names each workspace by its folder, Rust and TypeScript alike", () => {
    expect([...workspaceScopes(root)].toSorted()).toEqual([
      "agents",
      "content",
      "lab",
      "protocol",
      "server",
      "sim",
      "tsconfig",
      "web",
    ]);
  });
});

describe("commitMessageProblems", () => {
  const scopes = new Set(["api", "web", "executor"]);

  it("takes a Conventional Commit scoped by workspace, or not scoped, with a body", () => {
    expect(commitMessageProblems("fix(web): keep the page when a refetch fails\n", scopes)).toEqual(
      [],
    );
    expect(commitMessageProblems("docs: the working method\n\nWhy it changes.\n", scopes)).toEqual(
      [],
    );
    expect(commitMessageProblems("feat(executor, api)!: read a branch\n", scopes)).toEqual([]);
  });

  it("refuses a header that is not a Conventional Commit, or an unknown type", () => {
    expect(commitMessageProblems("Keep the page\n", scopes)).toHaveLength(1);
    expect(commitMessageProblems("fix(web) keep the page\n", scopes)).toHaveLength(1);
    expect(commitMessageProblems("feature(web): keep the page\n", scopes)).toEqual([
      expect.stringContaining('"feature" is not a type'),
    ]);
  });

  it("refuses a scope that is not a workspace", () => {
    expect(commitMessageProblems("fix(nocode): a word\n", scopes)).toEqual([
      expect.stringContaining('"nocode" is not a workspace'),
    ]);
    expect(commitMessageProblems("fix(@repo/web): a word\n", scopes)).toEqual([
      expect.stringContaining('"@repo/web" is not a workspace'),
    ]);
    expect(commitMessageProblems("fix(web, bot): a word\n", scopes)).toEqual([
      expect.stringContaining('"bot" is not a workspace'),
    ]);
  });

  it("takes 72 characters on the subject line, not 73", () => {
    expect(commitMessageProblems(at(72), scopes)).toEqual([]);
    expect(commitMessageProblems(at(73), scopes)).toEqual([
      "the subject line has 73 characters, 72 at most",
    ]);
  });

  it("wants a blank line between the subject and the body", () => {
    expect(commitMessageProblems("fix(web): a word\nWhy.\n", scopes)).toEqual([
      "a blank line goes between the subject and the body",
    ]);
  });

  it("reads the message as git keeps it: no comments, nothing under the scissors", () => {
    const message =
      "# Please enter the commit message\n\nfix(web): a word\n\nWhy.\n" +
      "# ------------------------ >8 ------------------------\nNot a Conventional Commit\n";
    expect(commitMessageProblems(message, scopes)).toEqual([]);
  });

  it("leaves alone what git writes itself: merges, reverts, fixups", () => {
    for (const header of [
      "Merge branch 'main' into feat/x",
      'Revert "fix(web): a word"',
      "fixup! fix(web): a word",
      "squash! fix(web): a word",
      "amend! fix(web): a word",
    ]) {
      expect(commitMessageProblems(`${header}\n`, scopes), header).toEqual([]);
    }
  });
});

describe("the hooks, as lefthook runs them", () => {
  it("fails on a staged .env file, and passes without one", () => {
    expect(run("env", "apps/web/.env.example", "README.md")).toBe(0);
    expect(run("env", "README.md", "apps/web/.env")).toBe(1);
  });

  it("fails on a message that breaks the rules, with the workspaces of this repository", () => {
    const dir = mkdtempSync(join(tmpdir(), "commit-msg-"));
    onTestFinished(() => rmSync(dir, { recursive: true, force: true }));
    const file = join(dir, "COMMIT_EDITMSG");
    writeFileSync(file, "fix(sim): a word\n");
    expect(run("commit-msg", file)).toBe(0);
    writeFileSync(file, "fix(nowhere): a word\n");
    expect(run("commit-msg", file)).toBe(1);
  });
});
