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

- **A key** is timed to the last write that shows. The first baseline, `rust-69df29e.json`, timed it
  to the last write of any kind, and Rust's board ends a key in text with 25 bytes that show
  nothing, 20 ms on with 1000 tasks: its text keys (1.7 ms and 21.9 ms) are really 0.8 ms and 1.1
  ms.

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
| board, a key, text | 0.8 ms | 1.1 ms |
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

## After: Blood at 927bf971

Both measured side by side, 100 runs of each command, on a quiet machine (load 1.4 at the start, 0.7
at the end), from copies of the programs. Every command's output and every pixel was the same. Below
1×, Blood is less; for requests a second more is better. The spreads are in
`bench/results/rust-69df29e-blood-927bf971.json`.

| command line | Rust | Blood | Blood ÷ Rust |
|---|---|---|---|
| start-up (_nop) | 2.49 ms | 2.15 ms | 0.86× |
| --help | 2.06 ms | 1.81 ms | 0.88× |
| ls | 4.20 ms | 3.40 ms | 0.81× |
| ls --all | 4.36 ms | 3.48 ms | 0.80× |
| show BP-5 | 9.00 ms | 8.33 ms | 0.93× |
| config | 4.39 ms | 3.45 ms | 0.79× |
| news | 3.56 ms | 3.26 ms | 0.91× |
| diff --stat | 12.0 ms | 11.7 ms | 0.97× |
| check | 11.6 ms | 10.6 ms | 0.91× |
| guide | 5.31 ms | 4.76 ms | 0.90× |
| ls, 1000 tasks | 23.0 ms | 12.3 ms | 0.54× |
| ls --all --json, 1000 tasks | 21.0 ms | 12.6 ms | 0.60× |
| repos --json, 9 repos | 35.2 ms | 19.8 ms | 0.56× |
| stats, 1000 tasks | 27.0 ms | 16.9 ms | 0.62× |
| note (writes) | 3.38 ms | 3.12 ms | 0.92× |
| model (writes) | 3.59 ms | 3.26 ms | 0.91× |
| add (writes) | 12.5 ms | 11.1 ms | 0.89× |
| later (writes) | 3.93 ms | 3.37 ms | 0.86× |
| peak memory, `ls` | 6.9 MB | 10.4 MB | 1.51× |
| peak memory, `ls`, 1000 tasks | 14.9 MB | 13.2 MB | 0.88× |

| board | Rust | Blood | Blood ÷ Rust |
|---|---|---|---|
| text, small: first frame | 8.49 ms | 8.18 ms | 0.96× |
| text, small: a key | 0.81 ms | 0.44 ms | 0.54× |
| text, small: CPU a key | 1.73 ms | 1.23 ms | 0.71× |
| text, small: idle CPU a second | 8.07 ms | 7.13 ms | 0.88× |
| text, small: memory | 7.2 MB | 9.0 MB | 1.26× |
| text, large: first frame | 66.5 ms | 36.9 ms | 0.55× |
| text, large: a key | 1.07 ms | 0.92 ms | 0.86× |
| text, large: CPU a key | 17.9 ms | 8.53 ms | 0.48× |
| text, large: idle CPU a second | 31.0 ms | 20.6 ms | 0.67× |
| text, large: memory | 31.3 MB | 19.2 MB | 0.61× |
| image, small: first frame | 227 ms | 178 ms | 0.78× |
| image, small: a key | 12.7 ms | 10.4 ms | 0.82× |
| image, small: CPU a key | 11.9 ms | 9.07 ms | 0.76× |
| image, small: idle CPU a second | 9.71 ms | 9.12 ms | 0.94× |
| image, small: memory | 35.8 MB | 16.2 MB | 0.45× |
| image, large: first frame | 247 ms | 182 ms | 0.74× |
| image, large: a key | 24.2 ms | 16.8 ms | 0.69× |
| image, large: CPU a key | 23.4 ms | 15.8 ms | 0.67× |
| image, large: idle CPU a second | 27.8 ms | 20.3 ms | 0.73× |
| image, large: memory | 63.6 MB | 25.1 MB | 0.39× |

| web | Rust | Blood | Blood ÷ Rust |
|---|---|---|---|
| small: ready | 10.2 ms | 9.01 ms | 0.89× |
| small: `/api/fleet` | 0.11 ms | 0.11 ms | 0.99× |
| small: requests a second | 8316 | 7894 | 0.95× |
| small: an event | 102 ms | 101 ms | 0.99× |
| small: idle CPU a second | 1.73 ms | 1.74 ms | 1.00× |
| small: memory | 13.7 MB | 15.4 MB | 1.12× |
| large: ready | 63.9 ms | 35.5 ms | 0.56× |
| large: `/api/fleet` | 0.14 ms | 0.15 ms | 1.02× |
| large: requests a second | 9154 | 8938 | 0.98× |
| large: an event | 121 ms | 111 ms | 0.92× |
| large: idle CPU a second | 24.3 ms | 10.8 ms | 0.44× |
| large: memory | 40.6 MB | 23.0 MB | 0.57× |

| | Rust | Blood |
|---|---|---|
| programs, stripped | 10.5, 6.4, 6.5 MB | 10.9, 6.9, 6.3 MB |
| build from nothing | 62.9 s (323 s of CPU) | 52.7 s (495 s of CPU) |
| build after an edit in `core`, all three | 19.7 s | 21.8 s |
| build after an edit in `cli`, `bullpen` alone | 14.0 s | 2.8 to 8.3 s |
| build after no edit, all three | not measured | 19.0 s |
| test suite | 1578 tests, all passing | 1578 tests, all passing |

- **Large states gain most**: 1000 tasks are read and drawn in half to two thirds of the time.
- **Behind the Rust**: memory where there's little to hold (a command 3 to 4 MB more at its peak,
  the text board 1.9 MB, the web server 1.7 MB), and image keys send 4% more bytes.
- **The web server under a full load** is what the table can't say: its client is Python, and is
  the limit. This Blood served from one core, and fell to a quarter of the Rust's 1000-task lists
  a second. It now serves from several: see "Many requests at once".
- **Not measured**: macOS, and an open chat's idle CPU on the web.

## Four design gains, in both

None of these is the language's: each is made in the Rust and in the Blood (28cb85b0), so that the
two can be told apart.

1. **Closed tasks aren't read** by `ls`, `show`, `repos` and completions: `closed.index` holds what
   they ask of one, while its file is as it was (`core/src/closed.rs`).
2. **git is asked less**: which repository a folder is in and whether a branch is on origin are read
   from its files when they're plain (`core/src/git_files.rs`), and `show` asks for one merge fewer.
3. **A key's image** is compressed at zlib level 3, not 6, and its rows are filtered more cheaply.
   Blood also stopped making a table again for every image, which was its port's own waste.
4. **People run the program itself**, not `bin/bullpen`, a shell script, first.

All four side by side, 100 runs of each command, load 1.1 at the start and 1.5 at the end; `rust`
and `blood` are the two of the tables above, by `bin/bullpen`. Output and pixels were the same.
Every case is in `bench/results/four-28cb85b0.json`.

| | Rust | Blood | Rust, with the four | Blood, with the four | both gains |
|---|---|---|---|---|---|
| start-up (_nop) | 2.44 ms | 2.04 ms | 1.69 ms | 1.45 ms | 1.7× |
| ls | 4.73 ms | 3.61 ms | 2.04 ms | 1.80 ms | 2.6× |
| show BP-5 | 9.25 ms | 8.50 ms | 5.23 ms | 4.75 ms | 1.9× |
| config | 4.53 ms | 3.42 ms | 2.19 ms | 1.66 ms | 2.7× |
| news | 3.56 ms | 3.27 ms | 1.54 ms | 1.35 ms | 2.6× |
| check | 11.3 ms | 10.6 ms | 9.14 ms | 8.96 ms | 1.3× |
| add (writes) | 12.2 ms | 11.3 ms | 7.59 ms | 6.87 ms | 1.8× |
| ls, 1000 tasks | 23.0 ms | 12.5 ms | 7.39 ms | 4.75 ms | 4.9× |
| ls --all --json, 1000 tasks | 21.3 ms | 12.9 ms | 19.1 ms | 10.6 ms | 2.0× |
| repos --json, 9 repos | 35.5 ms | 20.3 ms | 13.7 ms | 8.71 ms | 4.1× |
| stats, 1000 tasks | 27.3 ms | 17.8 ms | 25.4 ms | 15.8 ms | 1.7× |
| image, small: a key | 12.2 ms | 11.2 ms | 11.8 ms | 5.28 ms | 2.3× |
| image, small: first frame | 227 ms | 177 ms | 215 ms | 149 ms | 1.5× |
| image, large: a key | 24.7 ms | 14.7 ms | 23.0 ms | 13.1 ms | 1.9× |
| image, large: first frame | 249 ms | 185 ms | 235 ms | 157 ms | 1.6× |
| image: bytes a key | 25.8 KB | 26.8 KB | 26.6 KB | 29.4 KB | 0.88× |

- **The command line gains more from the design than from the language**: with 1000 tasks `ls` is
  3.1 times as fast by the four alone, 1.8 by Blood alone, 4.9 by both.
- **An image key gains in Blood, hardly in Rust** (4 to 7%, within what a key's time varies by).
- **The text board and the web server** have nothing of the four, and differ by noise. With 1000
  tasks the run above has Blood with the four behind Blood without: a text key 0.89 ms against
  0.74, web requests 7,451 a second against 10,095. Three runs more have the key within 0.01 ms, and
  requests at 7,279, 7,933 and 7,276 with the four against 7,573, 7,243 and 7,045 without. Rust's
  were 8,700, 7,667 and 8,845: ahead of Blood without the four in all three.
- **Level 1** encodes four times as fast as 3 and sends about half as much again: worth it only on
  a fast local network, so it isn't used.

## Many requests at once

Blood's web server first took every connection on one thread, so one core was its limit. Now:

- **Up to eight threads answer** (one for each processor, if there are fewer), each on connections
  of its own (`blood/web/src/main.blood`).
- **Connections are shared out evenly** (`door.blood`). One thread waits at the socket and gives
  each to the thread with the fewest. When whichever woke first took it, 8 connections could be on
  4 threads, and Blood was 15% behind the Rust there.
- **What may block is the crew's** (`crew.blood`), whose threads start when there's work. `http`'s
  own pool starts all of its threads at once, and Blood touches 72 KB for each thread there is.
- **Each request does less**: the page is made ready once and not each time, the table of files
  isn't copied to read one line, and the headers are searched faster.
- **glibc's memory isn't held to one arena**, where the threads waited on each other.
- **The program is built with `-O2`**: as fast as `-O3`, and 0.7 MB less of it is in memory.

Thousands of requests a second, by a client in C (16 processors, 8 cores). The three servers ran at
once and were asked in turn; the median of seven rounds:

| | connections | Rust | Blood, one thread | Blood now |
|---|---|---|---|---|
| task list, 1000 tasks (140 KB) | 1 | 29 | 27 | 29 |
| | 2 | 38 | 36 | 57 |
| | 4 | 90 | 35 | 96 |
| | 8 | 133 | 37 | 143 |
| | 16 | 128 | 36 | 169 |
| | 32 | 132 | 37 | 155 |
| | 64 | 103 | 37 | 136 |
| task list, small | 1 | 54 | 50 | 52 |
| | 2 | 83 | 94 | 100 |
| | 4 | 152 | 106 | 177 |
| | 8 | 242 | 111 | 275 |
| | 16 | 267 | 115 | 360 |
| | 32 | 290 | 112 | 382 |
| | 64 | 323 | 114 | 411 |
| the page, small | 1 | 60 | 51 | 59 |
| | 2 | 97 | 100 | 113 |
| | 4 | 168 | 120 | 204 |
| | 8 | 285 | 125 | 326 |
| | 16 | 296 | 127 | 444 |
| | 32 | 324 | 127 | 484 |
| | 64 | 355 | 128 | 514 |

| idle | Rust | Blood, one thread | Blood now |
|---|---|---|---|
| memory, small | 9.2 MB | 14.8 MB | 8.5 MB |
| memory, 1000 tasks | 43.7 MB | 21.9 MB | 12.0 MB |
| threads | 23 | 42 | 6 |
| CPU a request, 1000 tasks, 32 connections | 48.9 µs | 27.0 µs | 48.2 µs |

- **Ahead of the Rust from 2 connections up**, by 6 to 49% on the task lists and 14 to 50% on the
  page. **At one they're level**, within 5% either way: the kernel is most of a request.
- **It holds less than the Rust, idle or busy**: see below.
- **A new connection is answered sooner than by the Rust**: 45 to 81 µs against 79 to 213, in 4000
  of each in turn. Handing it from one thread to another costs about 1 µs.
- **One page notices nothing**: this is room for many. With the benchmark's own client, in Python,
  1000 tasks and four runs, requests a second were 1 to 19% below the Rust's: that client is slower
  than any of the servers, and gains nothing from more threads to answer it.
- **Checked** by the whole suite, by 24 pages at once (`tests/test_web_many.py`), by 18,000 short
  connections (none left open, and the load even after), and under load with the thread and address
  sanitizers. The address one reports nothing; the thread one only Blood's own `Shared` letting go
  of its last reference, a false alarm: that's ordered by a fence, which the sanitizer doesn't
  follow.
- The C client isn't in the repository.

### Its memory

It was 11.0 MB idle with 30 tasks (1.8 more than the Rust) and 18.2 with 1000. What brought it down:

- **A thread is made when there's something for it.** Each costs about 100 KB, used or not. One that
  answers requests is made with its first connection, and mission control's panels and the
  transcripts watched have one only while a page looks at them. Idle, it has 6 threads, and had 17.
- **Little is kept of a task closed more than three days ago**: its ID, its status and its dates,
  which are all the server looks at.
- **What a task waits on is looked up in a list of where each task stands**, not in a copy of every
  task, and the state read isn't copied again to be shown. The commands have the first of these too.

| memory | Rust, 30 tasks | Blood, 30 tasks | Rust, 1000 | Blood, 1000 |
|---|---|---|---|---|
| idle | 9.2 MB | 8.5 MB | 43.7 MB | 12.0 MB |
| 2 pages open | 10.2 MB | 9.9 MB | 45.9 MB | 14.8 MB |
| after the benchmark (`bench/results/web-memory.json`) | 13.6 MB | 11.4 MB | 40.6 MB | 17.5 MB |
| 42 pages open and 64 connections asking | 73.7 MB | 28.3 MB | 151 MB | 74.3 MB |

- **Neither gives back what a busy time took**, in the five seconds after it.
- **The snapshot is the Rust's to the byte**, with closed tasks of every age, and tasks that wait on
  them.
- **It's as fast as it was**: side by side with the build before it, 1000 tasks and 2 to 64
  connections, requests a second are within 3%, fifteen rounds of each.

