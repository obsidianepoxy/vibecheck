# vibecheck

A repo health check that talks like the timeline.

**Site:** https://obsidianepoxy.github.io/vibecheck/

Point it at a git repo. It reads the history, counts the smells, and gives you a verdict.

```
$ vibecheck .

  vibecheck  .

  commits        412
  last commit    2026-12-28
  branches       7 (2 stale)
  tests          found
  todos          23
  churn 30d      41 files
  dirty tree     no
  ----------------------------------------------
  red flags:
    - 23 TODOs. that's not a plan, that's a graveyard.
    - 2 branches haven't been touched in 3 months.

  tier B  (62 / 100)  mid, but salvageable.
```

## What it looks at

- commits, last commit date, dirty working tree
- branches, and how many have not been touched in 90 days
- tests: does any file or folder name look like one
- TODO / FIXME / XXX lines across the tree
- churn: files changed in the last 30 days

## Build and run

```bash
cargo build --release
./target/release/vibecheck /path/to/repo
```

No dependencies — everything comes from `git` and the filesystem, so it builds offline.

## Tiers

| tier | score | verdict |
| ---- | ----- | ------- |
| S | 85+ | ate. left no crumbs. |
| A | 70+ | solid. lowkey proud of you. |
| B | 50+ | mid, but salvageable. |
| C | 30+ | you're cooked. write a test. |
| F | below 30 | delulu. this repo is not okay. |

## License

MIT
