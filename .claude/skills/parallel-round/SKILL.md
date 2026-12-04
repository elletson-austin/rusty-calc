---
name: parallel-round
description: Run a round of parallel work on rusty-calc. Claude coordinates; worktree subagents each build one step; Claude reviews each branch, checks the combined result in a scratch worktree, fast-forwards main once all gates pass, then updates the shared docs. Use when the user asks to work on several steps at once, to "start a round", or to delegate steps to agents.
---

# A parallel round

The user talks only to you, the coordinator. You split the work, brief one worktree subagent per task, review and test each branch, and merge to main **once the gates pass, without asking**. Then you give one summary. Ask the user only about real design questions. Built from round 1 (2026-12-03: C4b, the Risch speed-up and O8e, all merged). Each rule below fixes something that cost time then.

## 1. Before starting agents

- The session's folder must be the repo root, `C:\Coding\vibecoded-slop\rusty-calc`, or `isolation: "worktree"` fails (the parent folder isn't a git repo). A command that ends outside the repo resets the folder, so `cd` back right before each spawn.
- Commit all outstanding work. Worktrees start at HEAD and won't see uncommitted changes.
- Run the full gates on main once (section 6). Then failures that already exist are known before an agent reports them.

## 2. Splitting the work

- Pick tasks from ROADMAP.md's "Start here", or take the user's choice.
- For each task, grep the enums and functions it will change. Tasks that touch the same functions go **one after another**, never at once.
- Broad mechanical tasks (lints, attributes, renames) can run alongside others, but they merge **last**.
- Run **2–3 agents at most.** Three cargo builds at once double every timing, and stress tests near their limit then time out (`growing_coefficients_end_in_overflow_not_a_wrong_answer` takes 17–19 s of its 20 s under load).
- Model per agent:
  - `sonnet` for a step whose design is already written down, and for read-only searches.
  - `opus` for hard algorithms, performance work, or anything needing a derivation.
  - You stay on Opus to review.
- Show the user a table of agent, task, model, the files it owns, and merge order. Then start the agents straight away, without asking.

## 3. The brief (all eight parts, every time)

Spawn with `isolation: "worktree"`, `run_in_background: true`, and the chosen `model`.

1. **Context.** "You are one of N agents working in parallel, each in its own git worktree, on a branch from main at <sha>. The others are doing <X> (files …). A coordinator merges the branches; you report to it, not to the user."
2. **Task.** The step id and goal, and the design file and section to read ("already decided; don't redesign it"). Read CLAUDE.md first.
3. **When to decide, when to stop.** Where the docs leave a small detail open, choose and list the choice in the report. A real design question: stop, commit what's sound, and report the options with a recommendation. Performance work: measure first; a fix at the cause is fine; a new cutoff that turns a decided answer into "undecided" is not, without the user.
4. **Boundaries.**
   - The files it owns, and the files the other agents own.
   - The exact minimal edits allowed in shared files.
   - **Never edit ROADMAP.md, Todos.md, CLAUDE.md or docs/design/README.md.** Write the "as built" note only in its own design file.
5. **Done means:**
   - `cargo fmt`
   - `cargo clippy --all-targets --all-features -- -D warnings`
   - `cargo test`
   - `cargo test --workspace --all-features`
   - `PROPTEST_CASES=20000 cargo test --release --test properties`
   - screenshot tests only if the UI or render changed
   - tests for any new math
6. **Machine notes.**
   - There's no Python here.
   - Bash heredocs mangle Rust, so use Write/Edit.
   - Scratch tests go in `crates/mathcore/tests/zz_scratch.rs` and are deleted before committing. The public API: `mathcore::{parse, diff, compile, antiderivative}`.
   - clippy.toml bans clocks, so temporary timing code must never be committed.
7. **Commit.** On its own branch, in the style of `git log`, ending with the Co-Authored-By line from the session's attribution instructions. No merging, no pushing.
8. **Report.**
   - branch and commit hashes
   - what was built, with example inputs and outputs
   - the choices it made
   - each gate's result, with test counts
   - suggested lines for ROADMAP, Todos and CLAUDE.md
   - open questions

## 4. While agents run

- A notification that an agent is "waiting on its own background work" is interim. Say so in one line, and don't act on it.
- Never read an agent's output file, because it would overflow your context. If the user asks, say the agent is still running.

## 5. Reviewing each report

- Read the diff without the mechanical parts. For example, `git diff main...<branch> | grep "^[-+]" | grep -v "#\[must_use\]"`.
- Look for:
  - leftover timing or print code (`Instant`, `println`, `dbg!`)
  - new `_ =>` arms on our own enums (one on an `Option` or a number is fine)
  - copied helpers (CLAUDE.md, "One home per helper")
  - math claims, checked against Bronstein or Stewart
- If an output looks odd, check it against the existing convention before calling it a bug. For example, an exact ½ prints `0.5` standing alone and `x/2` in a term.

## 6. Merging: through a scratch worktree, never onto main mid-review

```
R=/c/Coding/vibecoded-slop/rusty-calc
git -C $R worktree add --detach .claude/worktrees/check-<name> main
# in that worktree: git merge --ff-only <branch>, or git cherry-pick <branch> if main moved
# run the gates there:
cargo fmt --check && cargo clippy --all-targets --all-features -- -D warnings
cargo test --workspace --all-features
PROPTEST_CASES=20000 cargo test --release --test properties     # 6–11 min
git -C $R merge --ff-only <sha>     # a HASH: "HEAD" there means main's own HEAD
```

- Merge one branch at a time, in the order you announced.
- After a lint or attribute branch, run `cargo clippy --fix --allow-dirty --all-targets --all-features -p mathcore -p document -p render` for the functions the other branches added, and commit that separately.
- Afterwards, remove your `check-*` worktrees. The `agent-*` worktrees are locked by Claude Code, which cleans them up, so don't force-remove them.
- Stage named paths only. Never use `git add -A` or `.`, because `.ua/` and `graphify-out/` are untracked.

## 7. A failure during the merge checks

A failure in a random 20,000-case proptest is often one that already existed.

- Rerun its seed on the commit before each branch. It's cheap: `git checkout <sha>` in the scratch worktree, run that one test, then check out the merge result again.
- If it already existed and blocks the merge, and the fix is a cheap test change you already understand (e.g. the rounding allowance from `magnitude` in tests/properties.rs), fix it as its own small commit.
- Otherwise, one confirming check at most. Then add a "Possible bug" line to Todos.md (what failed, the input, the seed, what wasn't checked). Drop its seed from `properties.proptest-regressions`, so `cargo test` doesn't fail on it forever. Then move on: no further investigation (the user's call, 2026-12-03).

## 8. Finishing the round

- One docs commit, from the agents' suggested lines:
  - ROADMAP's "Start here": "Most recent" names this round's steps, short.
  - The fronts' entries.
  - Todos ticked.
  - CLAUDE.md's architecture and rules.
- Fast-forward main to it.
- Send one summary:
  - a table of the commits
  - what each step does, with examples
  - the choices the agents made that the user may want to change
  - any bugs found along the way
  - what's next
- Update the auto-memory's rusty-calc note with the commit hashes.
