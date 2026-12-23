# Architecture Overview (Guide for Exploration and New File Placement)

`lcvgc` layers its modules within a single crate. The rule is that dependencies
flow **one-way, toward the lower layers**. `deps.svg` (regenerated with
`make deps`) is the single source of truth for the dependency graph.

## Layer Structure (bottom = foundation, top = exit; arrows point in the "depends on" direction)

```
domain   ← Zero dependencies. Shared vocabulary for every layer. Nothing sits below it.
  ↑
ast      ← domain only. The DSL syntax tree (data model).
  ↑
parser   ← ast, domain. Text → ast.
midi     ← domain only. MIDI primitives (message/note/cc/gate…).
  ↑
engine   ← ast, parser, midi, domain. Orchestrator for evaluation and playback.
  ↑
lsp      ← ast, engine, parser, midi, domain, (server). completion/hover/diagnostics/definition/symbol.
  ↑
server   ← lsp, engine, midi. The daemon itself. Entry point for LSP requests.

generator … Independent from the layers above. Used by bin/lcvgc-gen (external format → DSL).
            Production code does not depend on other layers (engine/midi references are test-only).
```

## Iron Rules (when adding new code or references)

1. **If a new value type or enum is shared by multiple layers, put it in `domain`.**
   `domain` must not import any other module (it stays dependency-free).
2. **Dependencies must always flow top → bottom.** If you find yourself wanting to
   `use` an upper layer (`parser`/`engine`) from a lower layer (e.g. `ast`), question
   the design. Push the type you want to share down into `domain` or `ast`.
3. **`engine` is the hub.** Playback and evaluation logic belongs here as a rule.
   `engine` may pull together ast/parser/midi, but must not reference `lsp`/`server`.
4. **Add LSP features under `lsp/`**, and put daemon I/O and protocol under `server/`.
5. Keep external-format conversion (importing MIDI files, etc.) contained within
   `generator/` (the three-stage reader → Score(IR) → emitter). Do not call it from other layers.

## When Adding or Changing a Keyword

The spelling, reservedness, and completion description of a DSL keyword are written only in
the enums declared with `keyword_enum!` (`ast/keyword.rs`) in `ast`. The parser, completion,
context detection, and the reserved-word check all derive from those enums.

- There is one enum per context (`TopLevelKeyword`, `InstrumentKeyword`,
  `ClipOptionKeyword`, ...). Add a variant to the enum of that context.
- Code that dispatches on a keyword uses an exhaustive `match` without `_ =>`, so a missing
  case is a compile error. Places with a fixed order and no dispatch, such as `use`, are not
  covered; verify parser support there with tests.
- For a word that appears in several contexts, write the spelling once and refer to it from
  the other enums, as in `TopLevelKeyword::Tempo.keyword()`.
- When you add a new enum, register it in `all_keywords()` in `ast/keyword.rs`. If you forget,
  its words do not become reserved, and this is not a compile error.
- The descriptions and examples in the tutorial inserted into new `.cvg` files are separate
  from the enums. Write them in `DOCS` (`SyntaxDoc`) of the `parser/*.rs` file that parses the
  keyword. When you add a file to `parser/`, also register it in `SECTIONS` in
  `lsp/tutorial.rs`. Tests in `lsp/tutorial.rs` catch both omissions, except when the same
  spelling is already documented for another context.
- Where completion lives depends on which environment holds the information. The daemon and
  nvim run in different environments, so include-path completion belongs to the plugin
  (lcvgc.nvim) and is not done in the daemon.

## Known Exceptions and Caveats (where the diagram and reality diverge)

- **A mutual reference (cycle) remains between `lsp ↔ server`.** `server` calls
  `lsp::*`, and `lsp::analyzer` references `server::protocol::IncludeSource`. If you
  create a new type that spans these two layers, consider carving the shared type out
  into a separate location.
- **A hidden `ast` → `parser` edge.** `ast/clip_cc.rs` references
  `parser::cell_normalize::CellToken` as a generic argument. `cargo modules` does not
  follow this nested generic, so it **does not appear in deps.svg**, but in reality
  ast has a thin dependency on parser. Do not treat ast as a pure leaf.
- The most recent refactor (PR #109) resolved cycles such as `ast↔parser` and
  `midi↔domain` by introducing `domain`. Do not break this direction.

## Quick Reference for Searching

| What you're looking for | Where to look |
|---|---|
| Note name/octave/chord type/MIDI channel | `domain/` |
| DSL keyword spellings/reserved words/descriptions | `ast/keyword.rs` and the `*Keyword` enums in `ast/` |
| Tutorial descriptions/examples | `DOCS` in `parser/*.rs` (assembled by `lsp/tutorial.rs`) |
| DSL syntax tree definitions | `ast/` (centered on `clip_*.rs`) |
| Interpreting text syntax | `parser/` (file layout maps 1:1 to ast) |
| MIDI message/note/CC/gate | `midi/` |
| Playback/evaluation/scheduling/state | `engine/` (evaluator/player/clock/scene_runner…) |
| Completion/hover/diagnostics/go-to-definition | `lsp/` |
| Daemon I/O and LSP protocol handlers | `server/` |
| External-format import | `generator/` (the `lcvgc-gen` binary) |

## Regenerating the Dependency Graph

```
make deps
# cargo modules dependencies --lib -p lcvgc --no-externs --no-fns --no-sysroot | dot -Tsvg > deps.svg
```

## When Changing Syntax or the Protocol (Missing-Update Check)

When you change the syntax or the daemon protocol, update the specs (Japanese and English) in the same PR.
`make doc-check` (`scripts/check-docs.sh`) detects missing updates from the diff against main.

| What you changed | What to update with it |
|---|---|
| `parser/` or `ast/` | `specs/lcvgc-dsl-spec.ja.md` and `specs/lcvgc-dsl-spec.md` |
| `server/protocol.rs` | `specs/lsp-in-out.ja.md` and `specs/lsp-in-out.md` |
| `specs/*.ja.md` | the matching English `specs/*.md` (and vice versa) |

- The all-in-one pre-commit check is `make check` (fmt, lint, test, script tests, doc-check).
- When working with Claude Code, a hook in `.claude/settings.json` runs `make doc-check`
  before `git commit` and blocks the commit if it fails.
- For changes that need no spec update (such as internal refactoring), set `SKIP_DOC_CHECK=1`
  or put `[skip-doc-check]` in the commit message to skip the check.
- What cannot be checked mechanically (whether descriptions match the behavior, and the impact on
  tree-sitter-cvg and lcvgc.nvim) is checked in review.
