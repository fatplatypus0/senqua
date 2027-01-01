# AGENTS.md — working on senqua

Rules for AI agents (and humans) changing this repository. The language is
[Blood](https://github.com/anomalyco/blood) v0.0.30 (pre-alpha).

## Hard workflow rules

1. **No hunches.** Every `std.*` / `pkg.*` signature used must come from the
   skill, a read of the actual package source, or a prior compiler-confirmed
   use in this repo. Do not guess names.
2. Before writing any helper, run `blood pkg search` and `blood map --sig`
   against the relevant namespace — the stdlib probably already has it.
3. Inner loop: edit → `blood test` (workspace tests). Finish every change with
   `blood check .` and `blood lint .`.
4. **CI is the compiler** for agents without a local toolchain: push a branch,
   open a PR, and let the `CI` workflow (setup-blood v0.0.30 → `pkg lock` →
   `check` → `test` → `lint` → `build` → memory proof) arbitrate. Fix and
   re-push; never leave a red PR.

## Release flow

The `Release` workflow publishes a Linux x86-64 binary to GitHub Releases
whenever the `version` in `package.blood` changes and reaches `main`. It builds,
tests, computes a SHA256SUMS.txt, and creates the `v$VERSION` release — unless
that tag already exists, in which case it skips. To cut a release: bump
`version`, merge, wait for the workflow. Every CI run also uploads the binary as
the `senqua-linux-x86_64` artifact.

## Files

| File | Role |
|---|---|
| `package.blood` | manifest; `http` + `tls.awslc` deps, ffi grants |
| `src/main.blood` | `senqua.main` entry; argv; the capability `provide` block |
| `src/state.blood` | `Track`/`Ctl`/`Player`, pure logic — **no services** |
| `src/search.blood` | yt-dlp flat search → `state.Track`s |
| `src/stream.blood` | three anonymous doors; `setsid` + pidfile pipeline lifecycle |
| `src/uiv.blood` | TUI draw + keys; mutates `Player`, sends `Ctl` |
| `src/app.blood` | `scope`/`fork` wiring: watcher owns pipelines |

## Architecture invariants

- **Anonymous only.** No cookies, no accounts, no browser data. The visitor id
  is fetched per run and lives in memory. `--ignore-config` is always passed to
  yt-dlp.
- **Door order is fixed:** innertube VISIONOS → yt-dlp `visionos` → yt-dlp
  default. Failures fall through, never abort.
- **Only the watcher task touches processes.** Keys and messages send `Ctl`
  requests over a channel; the watcher resolves and runs `ffmpeg | aplay`
  (started via `setsid`, killed by process group via pidfile).
- **Generation counter:** every intentional transport change bumps
  `Player.gen`; watcher notifications carry the generation that started them,
  so stale notifications are ignored.
- Keep the player process itself allocation-light: heavy work belongs to the
  external tools. The CI memory proof measures RSS on `--version` (currently
  ≈3 MB, target 5–20 MB) and must stay inside that target.

## Language traps worth remembering

- No `/* */` block comments; one statement per line; no trailing `;`.
- No `let mut`: plain `let` bindings are assignable; `mut` marks parameters
  (and is written again at the call site when passing a mutable binding).
- `if` is a statement here: compute into a binding, then branch assignments.
  `match` and `try/catch` are expressions.
- `fork { .. }` must sit inside `scope { .. }`; forked bodies transfer results
  through channels (`Sink.send`), never shared locals.
- Enum variants: `.TrackEnded(g)`; struct patterns in catch arms:
  `std.sys.IoError { .. } => ...`.
- Strings interpolate with `$name` / `${expr}`; `$$` is a literal for the shell.
