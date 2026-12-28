---
name: parallel-round
description: Run a round of parallel work on rusty-calc. Claude coordinates; worktree subagents each build one step; Claude reviews each branch, checks the combined result in a scratch worktree, fast-forwards main once all gates pass, then updates the shared docs. Use when the user asks to work on several steps at once, to "start a round", or to delegate steps to agents.
---

# A parallel round

The user talks only to you, the coordinator. You split the work, brief one worktree subagent per task, review and test each branch, and merge to main **once the gates pass, without asking**. Then you give one summary. Ask the user only about real design questions. Built from round 1 (2026-12-03: C4b, the Risch speed-up and O8e, all merged). Each rule below fixes something that cost time then.

## 0. The machine

Two machines; check which one this is first.
- **Linux (Arch)**, repo at `/home/DoubleAA/Coding/GitHub/rusty-calc`.
- **Windows 11** (since 2026-12-27), repo at `C:\Coding\rusty-calc`: the same 24 threads,
  31 GB and GPU, so the Linux counts hold, not the older Windows machine's cap of 2–3 agents.
  Files are checked out as CRLF (`core.autocrlf`): a script that edits them must keep that.
  Python is `python`; `python3` is the Store's stub. `du` over `target/` takes minutes.

Notes marked "Windows only" below are from the older Windows machine. On Linux the GPU is an RX 9070 XT on RADV — its "not a
conformant Vulkan implementation" line on every GPU test run is Mesa's and is harmless.
`crates/app/tests/output/` is gitignored and `screens.rs` makes it now, so a fresh
worktree no longer fails every screenshot test.

## 1. Before starting agents

- The session's folder must be the repo root (section 0), or `isolation: "worktree"` fails (the parent folder isn't a git repo). A command that ends outside the repo resets the folder, so `cd` back right before each spawn.
- Commit all outstanding work. Worktrees won't see uncommitted changes.
- Worktrees start at **`origin/main`**, not local main (round 6: all three began at the
  last push, a round behind). Push main first, with the user's OK, or tell each agent in
  its brief to run `git merge --ff-only <main's sha>` before anything else and to check
  `git merge-base HEAD <sha>`.
- Free the disk: every worktree has its own `target/` (5–19 GB each), and in round 5 the
  drive filled to 0 bytes, breaking all three agents' links. Delete `target/` in the
  `agent-*` worktrees of earlier rounds (merged; only a build cache) before spawning.
- **Agents get a share of the machine; you get all of it** (the user's call, 2026-12-28).
  `.claude/worktrees/.cargo/config.toml` caps each agent at 2 compile jobs and 2 test threads,
  and puts its GPU tests on the integrated GPU (screens: 75 pass, 21 s against 19 s):
  cargo reads the config of every parent folder, so it reaches the `agent-*` worktrees and
  not the main checkout or your scratch worktree (`.claude/check-round`, outside that folder
  for this reason). It's gitignored, so if it's missing (the other machine), write it before
  spawning:
  ```toml
  [build]
  jobs = 2

  [env]
  RUST_TEST_THREADS = "2"
  WGPU_POWER_PREF = "low"
  ```
- Run the full gates on main once (section 6). Then failures that already exist are known before an agent reports them.

## 2. Splitting the work

- Pick tasks from ROADMAP.md's "Start here", or take the user's choice.
- **Write the closed design first** (the user, 2026-12-28): before any agent starts, a file `docs/design/round-N.md` says for each task what is in, what is out, exact inputs and outputs, limits, words and types. Probe each case on the code and read what it touches; bring the user every choice they would see; commit it; the briefs point at it. Round 35's probing found one planned task already done and one drawing idea that broke a rule.
- For each task, grep the enums and functions it will change. Tasks that touch the same functions go **one after another**, never at once.
- Name the **owner** of any helper two agents might both need, in both briefs (round 24: S3 and S4 each wrote the same 3D Newton search; round 25's E was told `find_space.rs` owns it, and reused it).
- Each agent appends its properties and stress cases at the end of the same files, so expect a conflict at each in the scratch worktree: keep both, close the earlier block between them (round 25: L, Y and E all added `proptest!` blocks at the end of properties.rs).
- Broad mechanical tasks (lints, attributes, renames) can run alongside others, but they merge **last**.
- **How many agents.** Aim for **8**: the user wants more agents per round now that each is
  capped at 2 compile jobs and 2 test threads (2026-12-28; the number is Claude's, from the
  limits below, so adjust it to what a round shows). That is 16 of the 24 threads;
  the rest is for you and the user. Rounds before the caps had up to five.
  - **Collisions still decide.** List every task's files first and drop any that shares one:
    six clean tasks beat eight that conflict at the merge. Don't invent work to reach 8.
  - **Memory is the tightest limit** (31 GB): allow about 2 GB free per agent when spawning,
    an estimate, not measured at 8 (screens alone needs 2.8 GB). Short of that, start fewer
    and spawn the rest as others finish. If a link or a build dies for memory, do the same.
  - **Disk:** each worktree builds its own `target/` (5–19 GB), so about 150 GB for 8. Check
    before spawning and delete old `agent-*/target/` (section 1).
  - Load costs wall-clock time, not failures: agents run only the fast tier and their own
    stress cases. Your full tier has the whole machine, so run it after the agents finish.
- Within that, prefer bigger tasks to slivers. Each agent pays its own startup cost (instructions, design docs), so two steps that touch the same files go to one agent, one after the other.
- Model per agent: **`sonnet` for every agent** (the user's call, 2026-12-03), hard math steps included. The tests and the code's own checks find mistakes over time; what matters is that an agent says what it couldn't solve. Hard steps still get one agent each, alone; easy ones are bundled into one longer session.
  - You stay on Opus: you orchestrate, review, and take what agents escalate (section 4).
- Effort per agent (the user's call, 2026-12-03): `effort: "low"` for mechanical agents (lints, attributes, renames, sweeps that clippy or the compiler checks). Other agents keep the default.
- Show the user a table of agent, task, model, effort, the files it owns, and merge order. Then start the agents straight away, without asking, **unless the user asked to design the round** ("let's design the next parallel round"): then write the plan down (ROADMAP's "Next", the memory's round notes, the user's decisions) and stop. The user runs `/clear` and starts the round in a fresh session (the user's call, 2026-12-05).

## 3. The brief (all eight parts, every time)

Spawn with `isolation: "worktree"`, `run_in_background: true`, the chosen `model`, and `effort: "low"` for mechanical agents. Keep the brief tight: every line is paid for again on each of the agent's turns.

1. **Context.** "You are one of N agents working in parallel, each in its own git worktree, on a branch from main at <sha>. The others are doing <X> (files …). A coordinator merges the branches; you report to it, not to the user."
2. **Task.** The step id and goal, and the **sections** to read, named exactly ("c4-solving.md: the C4b entry and decision 6"), not whole files ("already decided; don't redesign it"). Subagents already get CLAUDE.md automatically, so don't tell them to read it (that loads it twice). Name the CLAUDE.md rules that matter most for this task instead.
3. **When to decide, when to stop, when to escalate.** **An agent makes no decision about the project** (the user, 2026-12-28). Anything visible or shared the design doesn't settle (a printed form, words, scope, a limit, a public type) is a question to the coordinator: commit what's sound, ask with the options, and go on with an independent part. It chooses only private names, layout inside its own files and extra tests. **A problem it can't solve** (a derivation it isn't sure of, a test failing for a reason it can't find, an algorithm that won't fit the bounds): don't guess and don't weaken a test to pass. Commit what's sound, then report it at once under "Escalated": what was tried, what failed (the input, the output, the test), and what it suspects. Say in the brief that escalating is expected, not a failure. Performance work: measure first; a fix at the cause is fine; a new cutoff that turns a decided answer into "undecided" is not, without the user.
4. **Boundaries.**
   - The files it owns, and the files the other agents own.
   - The exact minimal edits allowed in shared files. **Say that "append only" is about merge conflicts, not a fence against repairs**: round 27's D found that four of five shapes in an existing stress test closed one paren instead of `n`, so they had only ever parsed at n=1 and the test had never nested — and left it unfixed because the brief said append only. A repair inside an existing function body doesn't collide with appends at the end of the file.
   - Name design-file sections by what they contain, and tell the agent to **grep and overrule a wrong pointer**: round 27's brief sent the intervals work to `c4-solving.md`, where the section does not exist (it is in `c3-integration.md`); the agent checked, placed it right, and flagged it.
   - **Never edit ROADMAP.md, Todos.md, CLAUDE.md or docs/design/README.md.** Write the "as built" note only in its own design file.
   - Needing a private helper from a file it doesn't own (a `pub` or a `pub use`): escalate, never copy it (round 8's A copied mathcore's field rewrite into document, with an unbounded recursion; the coordinator exported the original at merge).
5. **Done means (the agent's share; the coordinator runs the expensive checks once, section 6):**
   - `cargo fmt`
   - `cargo clippy --all-targets --all-features -- -D warnings`
   - `cargo test` (the fast tier)
   - any stress cases it added: `cargo test -p <crate> --all-features --test stress <name>`
   - the property tests it added or changed, at `PROPTEST_CASES=20000`, run by name
   - **not** the full tier, and **not** the whole 20,000-case proptest run
   - pipe test output through `grep -E "^error|test result|FAILED|panicked"`; never let whole logs into its context
   - long runs in the foreground (a timeout of up to 10 min) or `run_in_background` alone, never an `until … sleep` loop waiting on a file: round 17's C stacked three identical ones despite "no sleep timers", and each woke it again
   - **commit before waiting on any gate.** Round 27's E held 11 files uncommitted for a 20k property run and then sat idle on a background job that had already ended; uncommitted work is the one thing a round cannot recover from. A gate still outstanding is reported as outstanding — the coordinator runs it over the whole combined tree anyway.
   - **no subagents, no forks.** A fork reports to **main**, not to the agent that spawned it, so the parent waits for a report that never comes while the coordinator gets it twice. Round 27's A spent ~190k tokens that way and left nothing on disk; its survey had to be relayed back by hand.
   - screenshot tests only if the UI or render changed
   - tests for any new math
6. **Machine notes.**
   - "Cargo is capped at 2 compile jobs and 2 test threads in your worktree. Never raise it
     (no `-j`, no `--test-threads` above 2, no `CARGO_BUILD_JOBS` or `RUST_TEST_THREADS`),
     and run one cargo command at a time. GPU tests run on the integrated GPU: leave
     `WGPU_POWER_PREF` alone, and leave timings on the discrete GPU to the coordinator."
   - `python3` is here and is the tidy way to do a multi-file edit; it was not on the
     Windows machine this skill was written on, where several notes below come from.
   - Bash heredocs mangle Rust, so use Write/Edit.
   - Scratch tests go in `crates/mathcore/tests/zz_scratch.rs` and are deleted before committing. The public API: `mathcore::{parse, diff, compile, antiderivative}`.
   - clippy.toml bans clocks, so temporary timing code must never be committed.
7. **Commit.** On its own branch, in the style of `git log`, ending with the Co-Authored-By line from the session's attribution instructions. No merging, no pushing.
8. **Report.**
   - branch and commit hashes
   - what was built, with example inputs and outputs
   - any place the design was unclear, and what was asked and answered
   - each gate's result, with test counts
   - send the report with `SendMessage` to "main" (round 32)
   - for a change to `integrate`, `solve` or `simplify`: the time old against new, on random
     inputs, the unanswered ones too (round 31: the improper integrals passed every test and
     made the unanswered ones 12 times slower; only the coordinator's comparison showed it)
   - suggested lines for ROADMAP, Todos and CLAUDE.md
   - open questions

## 4. While agents run

- **An escalation** (a report's "Escalated" part) is yours to solve, on Opus: read only the code and the failing case it names, work out the answer (the derivation, the cause), and send it back with `SendMessage` to that agent, which still has its context, to build and test. Fix it yourself in the scratch worktree only when the answer is a few lines. A design question goes to the user, as before. Round 4's B stopped on one and was resumed this way.

- A notification that an agent is "waiting on its own background work" is interim. Say so in one line, and don't act on it.
- **A "finished" notification is not evidence that work exists.** Check the worktree before believing it: `git -C .claude/worktrees/agent-<id> log --oneline -1` and `git status --short`. Round 27 had two agents report finished with nothing committed — one waiting on a fork's report that had been delivered to the coordinator, one waiting on a proptest that had already ended. For the second, `ps -eo etimes,args | grep cargo` and the mtimes under its `target/` showed nothing was running; both were recovered with `SendMessage`, telling the agent what the machine actually showed.
- **Reclaim each agent's `target/` as it finishes**, not only before the round: five worktrees held ~100 GB in round 27 and the disk went from 151 GB free to 52 GB with two agents still building. Confirm the branch is committed and the tree clean first, then `rm -rf .claude/worktrees/agent-<id>/target`. The scratch worktree needs room for a release build too.
- Once an agent's report is in and its work is committed, stop it (`TaskStop`): agents
  left waiting on their own proptest runs or `sleep` timers wake again and again, each
  wake paid for (round 14: one woke ~15 times). The merge checks run their tests anyway.
  Kill leftover `sleep` shells too; agents once stacked 20 of them (round 12).
- An agent killed by an API or network error: check its worktree. If Claude Code removed
  it (nothing changed, so nothing was kept), spawn it again with the same brief; if it
  has work, resume it with `SendMessage` (round 9). Tell agents to commit early.
- A round whose agents died with the session (a `/clear`, a new session: `SendMessage` has
  no one to reach): spawn fresh agents **without** `isolation`, each told to work only in
  its old worktree by absolute path, reviewing the uncommitted work it finds (round 11).
- Never read an agent's output file, because it would overflow your context. If the user asks, say the agent is still running.

## 5. Reviewing each report

- Start from `git diff --stat main...<branch>`. Read only the parts that carry logic, never the whole diff, because everything you read is resent on each of your later turns. Filter out mechanical lines, for example `git diff main...<branch> -- <file> | grep "^[-+]" | grep -v "#\[must_use\]"`.
- Look for:
  - leftover timing or print code (`Instant`, `println`, `dbg!`)
  - new `_ =>` arms on our own enums (one on an `Option` or a number is fine)
  - copied helpers (CLAUDE.md, "One home per helper"), also across branches: two agents
    reading the same shared code each write the same loop around it, which only you see
    (round 10: the determinant's guards in system.rs and matrix.rs; unified at merge as
    `Reduced::guards`)
  - math claims, checked against Bronstein or Stewart
- If an output looks odd, check it against the existing convention before calling it a bug. For example, an exact ½ prints `0.5` standing alone and `x/2` in a term.

## 6. Merging: through a scratch worktree, never onto main mid-review

The expensive checks run **once per round**, on everything combined, and only here. The agents ran just the fast ones.

```
R=$(git rev-parse --show-toplevel)   # from the main checkout, not a worktree
git -C $R worktree add --detach .claude/check-round main   # not under worktrees/: the agents' cargo caps apply there
mkdir -p .claude/check-round/crates/app/tests/output   # gitignored; screenshots fail without it
# in that worktree, for each reviewed branch in the announced order:
git cherry-pick <branch>      # or git merge --ff-only for the first, if based on main
cargo clippy --all-targets --all-features -- -D warnings 2>&1 | tail -1 && cargo test 2>&1 | grep -E "^error|FAILED|panicked"
# once all are in (lint branches last, then their clippy --fix), the expensive checks, once:
cargo fmt --check
cargo test --workspace --all-features 2>&1 | grep -E "^error|FAILED|panicked|test result: F"
PROPTEST_CASES=20000 cargo test --release --test properties 2>&1 | grep -E "^error|test result|FAILED|Test failed"   # 6–11 min
PROPTEST_CASES=20000 cargo test --release -p mathcore --lib 2>&1 | grep -E "^error|test result|FAILED|Test failed"   # 1 min: risch_checks' properties, which the line above doesn't run (round 30: three gaps found only here)
# the derivative paths' benchmark (decision 6, derivatives.md "D2 as built"): compare with the
# recorded numbers; a row of the path table changes when its winner does (record it there)
git -C $R merge --ff-only <sha>     # a HASH: "HEAD" there means main's own HEAD
```

- Conflicts are mostly two branches appending at the same place (HELP, `mod` lines,
  `tests/layers.rs`'s rank array, the end of properties.rs and stress.rs): keep both. The
  files were CRLF on the old Windows machine, where a multi-line regex missed them; they
  are LF now, so a script can take a whole conflict at once. When
  both sides end at the same closing `}`, git puts it after the conflict: put one back
  between the two blocks. The same can happen at the top: git leaves a shared `#[test]`
  above the conflict, and the second block's first test silently stops running (round 29,
  twice). After resolving, check that every `#[test]` name of each branch is still marked
  as a test. How many braces go back depends on the nesting (round 22: a
  script that put one back each time dropped a `for` loop's `}`), so compile after every
  resolution: `cargo test --no-run --all-features -p <crate> 2>&1 | grep -E "^error"`
  (empty means it compiled). `--all-features` matters: every `tests/stress.rs` needs
  `slow-tests`, so without it cargo skips stress.rs and says `Finished`. Every filter
  above includes `^error` for this reason: `error\[` misses "unclosed delimiter", and a
  full tier that didn't compile looked clean (round 22).
- An append-only conflict that git interleaved line by line: don't untangle it. Take our whole
  file and add the lines theirs appended to the base (a ten-line script: `git show
  <base>:f`, `git show <theirs>:f`), then compare the number of tests with the sum (round 30).
- A branch that solves more turns another's tests into tests of nothing: round 32's exact
  integrals answered 12 of the numeric rule's cases before the rule was reached. A test of a
  fallback asserts that it got there. Run the fast tier on the combination before anything else.
- A probe that reports a wrong answer: check the probe first. In round 30 every false alarm was
  the probe's own (an ignored condition, a matrix that wasn't symmetric, a double root).
- Changes to Canon, `simplify` or the words of refusals: compare old and new on random inputs
  (two copies of `mathcore/src`, one renamed), and hold every difference against the agent's
  own list. The tests alone have missed lost integrals.
- `_other =>` and any other catch-all name is a wildcard too; `wildcard_arms.rs` counts both
  (since round 33), so a branch cut before a stricter ratchet can fail it only when combined.
- Two branches that append tests to one file conflict every time. Keeping both sides by hand
  loses a shared `#[test]` or a closing brace: take the appended part off one side, merge the
  rest with `git merge-file`, and append it again; then check that every `#[test]` name of
  each branch is still there. Two branches raising the same count or array length (ratchets,
  `NUMERIC_RANKS`) merge silently to one raise: clippy or the ratchet's test shows it.
- A slowdown can show only in the full tier's stress tests (round 22: C5 in `simplify`
  took a hessdet stress case from 47 to 75 s of its 60): find it by restoring that
  branch's source files alone over the combined tree, and send it back to its agent.
  Round 26: two stress timeouts, each found by running the pair at main and at each
  branch's tip in the scratch worktree (main passing rules out load), and both agents
  fixed theirs at the cause. Also check simplify's idempotence: F's cancel left a fraction
  a second pass finished (`roots_of_powers_keep_the_value`, 20k only).
- (Windows only, kept for the record) `link.exe` exit 1102 (out of memory) while an
  agent's `cargo mutants` or other builds run: the full tier with `-j 4` (or `-j 2` for
  the app's binaries) links; not a code bug.
- Check `git status` before a `git checkout` in the scratch worktree: a failed proptest
  writes its seed to `properties.proptest-regressions` and the checkout is refused, so a
  "main" run silently ran the merge result (round 26).
- **Compare old and new answers on random input** before the expensive checks: a scratch crate
  that depends on both versions of mathcore (main's and the combined one, copied out of the
  repo) and prints what was lost, what changed, and what got slower, for `simplify`,
  `antiderivative`, **`solve`**, critical points and equilibria. A canonical-form change once
  lost `solve(x/e^x = 0)` with every test passing (round 28); round 29's comparison found
  the slow cubic equilibria. New answers are checked numerically, roots against a dense scan.
- If the expensive checks fail, find the branch at fault by running that one test at each branch's commit in the scratch worktree, then fix it or leave that branch out.
- After a lint or attribute branch, run `cargo clippy --fix --allow-dirty --all-targets --all-features -p mathcore -p document -p render` for the functions the other branches added, and commit that separately.
- A branch that only reaches main after a later round's checks is fine. Don't run a second full pass for one late branch: include it in the next round.
- Afterwards, remove your `check-*` worktrees, from the repo root: `cd` into the scratch worktree moves the session there, and on Windows the removal was then refused ("Permission denied", leaving a half-removed folder for `git worktree prune` and `rm -rf`); on Linux it works, but running it from the root is still the habit to keep. The `agent-*` worktrees are locked by Claude Code, which cleans them up, so don't force-remove them.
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
- Suggest `/clear` to the user before the next round. Everything a new session needs is in this skill, ROADMAP.md and memory, while this session's context keeps every diff and log, resent on each turn. If they want to measure, `/usage` before and after a round shows what it cost.
- If the round taught something new about running rounds, edit this skill (it is the only copy of the playbook) and commit it with the docs.
