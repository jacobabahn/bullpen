# bullpen in Blood, and how it compares

bullpen's Rust (`core`, `cli`, `board`, `web`, `draw`) rewritten in
[Blood](https://github.com/anomalyco/blood) 0.0.19, on the `blood` branch. How it is ported is in
`blood/PORTING.md`; this page is how it is measured, and the numbers.

## How it's measured

`bench/bench.py` runs each implementation as a person does, by its programs, and knows nothing of
the language they're in:

```sh
python3 bench/bench.py --impl rust=DIR --impl blood=DIR --out bench/results/NAME.json
python3 bench/bench.py --show bench/results/NAME.json      # its tables
```

- **The before is frozen**: the Rust at 69df29e, a release build in a worktree of its own.
- **Interleaved**: each round runs every implementation once, in an order that alternates, so what
  the machine does meanwhile falls on all of them. Medians, with p10 and p90.
- **The same work**: each case's output is compared with the first implementation's; one that
  differs is said, not timed as if it were the same. An image is compared pixel by pixel.
- **Quiet**: it won't start on a machine with a load over 3.
- **Two sizes**: 30 tasks, and 1000 tasks with eight more repositories.
- **The command line** by wall and CPU time, and peak memory; **the board** in a terminal (its
  first frame, a key's frame and its bytes, idle CPU, memory; text and image looks); **bullpen
  web** (ready, a request, an event, idle CPU, memory).

Rust against itself (100 runs) says what a difference has to be to mean anything: the command
line's medians are within 4% of each other, and most of the board's and web's within 10%. Three are
noisier: a key in the small image look (up to 21%), its first byte (14%) and web's requests a
second (13%).

## Before: Rust at 69df29e

| | small | large |
|---|---|---|
| start-up (`_nop`) | 1.8 ms | |
| `ls` | 4.1 ms | 23.0 ms |
| `show` | 8.5 ms | |
| `check` | 10.6 ms | |
| `repos --json`, 9 repositories | | 35.1 ms |
| `add` | 12.0 ms | |
| board, first frame, text | 7.1 ms | 80 ms |
| board, a key, text | 1.7 ms | 21.9 ms |
| board, a key, image | 12.4 ms | 23.4 ms |
| board, memory, text | 7.1 MB | 31.1 MB |
| web, ready | 9.8 ms | 62 ms |
| web, `/api/fleet` | 0.11 ms | 0.14 ms |
| web, memory | 13.7 MB | 40.9 MB |

Every case, with its spread, is in `bench/results/rust-69df29e.json`. Besides:

| | |
|---|---|
| programs | 12.2 MB (`bullpen`), 7.4 MB (`bullpen-board`), 8.1 MB (`bullpen-web`) |
| build from nothing | 62.9 s (323 s of CPU) |
| build after an edit in `core`, release | 19.7 s |
| build after an edit in `cli`, release | 14.0 s |
| test suite | 1578 tests in 51 s, all passing (`GIT_EDITOR=false` in the shell fails 2) |

## After: Blood

Not measured yet: the port isn't whole.
