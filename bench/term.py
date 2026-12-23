"""A terminal for the benchmark: a pty a program runs in, that notes when its last byte came and
answers what the board's image look asks (kitty graphics, colours, cell size, device attributes)."""

import fcntl
import os
import re
import select
import signal
import struct
import termios
import time

CELL = (16, 34)
QUERY = re.compile(rb"\x1b_G[^\x1b]*?i=(\d+)[^\x1b]*?a=q[^\x1b]*\x1b\\|\x1b_G[^\x1b]*?a=q[^\x1b]*?i=(\d+)[^\x1b]*\x1b\\")
UNSEEN = re.compile(rb"\x1b\[[0-9;:]*m|\x1b\[\?(?:25|2026)[hl]")
COLOURS = {0: "0000/0000/0000", 1: "cdcd/0000/0000", 2: "0000/cdcd/0000", 3: "cdcd/cdcd/0000", 4: "0000/0000/eeee"}


class Term:
    def __init__(self, argv, env, cwd, cols=100, rows=45, graphics=False):
        self.graphics, self.bytes, self.tail = graphics, 0, b""
        self.seen = b""
        master, slave = os.openpty()
        fcntl.ioctl(slave, termios.TIOCSWINSZ, struct.pack("HHHH", rows, cols, cols * CELL[0], rows * CELL[1]))
        self.started = time.perf_counter()
        self.pid = os.fork()
        if self.pid == 0:
            os.close(master)
            os.login_tty(slave)
            os.chdir(cwd)
            os.execve(argv[0], argv, env)
        os.close(slave)
        self.fd = master

    def answer(self, data):
        """What a terminal says to the questions in `data`; those cut off wait in `tail`."""
        buf = self.tail + data
        out = b""
        m = QUERY.search(buf)
        if m and self.graphics:
            out += b"\x1b_Gi=" + (m.group(1) or m.group(2)) + b";OK\x1b\\"
        if b"\x1b]10;?" in buf:
            out += b"\x1b]10;rgb:e5e5/e5e5/e5e5\x1b\\\x1b]11;rgb:1010/1010/1212\x1b\\"
            for n, c in COLOURS.items():
                out += f"\x1b]4;{n};rgb:{c}\x1b\\".encode() if n else b""
        if b"\x1b[16t" in buf:
            out += f"\x1b[6;{CELL[1]};{CELL[0]}t".encode()
        if b"\x1b[6n" in buf:
            out += b"\x1b[1;1R"
        if b"\x1b[c" in buf:
            out += b"\x1b[?62;4c"
        if out:
            os.write(self.fd, out)
            buf = b""
        self.tail = buf[-64:]

    def quiet(self, gap, limit=10.0, need=0, until=None):
        """Read until nothing came for `gap` seconds, once at least `need` bytes have and `until` was
        drawn: how many bytes came, and when the first and the last that show did (a write of colour
        resets alone changes nothing on the screen)."""
        got, start = 0, time.perf_counter()
        first = last = start
        while time.perf_counter() - start < limit:
            if not select.select([self.fd], [], [], gap)[0]:
                if got >= need and (until is None or until in self.seen):
                    break
                continue
            try:
                data = os.read(self.fd, 1 << 16)
            except OSError:
                break
            if not data:
                break
            if UNSEEN.sub(b"", data):
                last = time.perf_counter()
                first = last if first == start else first
            got += len(data)
            self.seen = (self.seen + data)[-400000:]
            self.answer(data)
        self.bytes += got
        return got, first, last

    def first_frame(self, gap=0.06, need=400):
        """Seconds from the start to the last byte of the first whole frame: the first burst (the board
        redraws its spinner every tick, so it is never silent for long), and with the image look the
        first that places an image."""
        drawn = b"a=p" if self.graphics else None
        got, _, last = self.quiet(gap, limit=5.0, need=need, until=drawn)
        if got < need or (drawn and drawn not in self.seen):
            raise RuntimeError(f"the program drew {got} bytes: {self.seen[-300:]!r}")
        return last - self.started

    def key(self, key, gap=0.03):
        """Seconds from a key to its frame's first byte and to its last, and the bytes sent."""
        at = time.perf_counter()
        os.write(self.fd, key)
        got, first, last = self.quiet(gap, limit=0.4, need=1)
        return first - at, last - at, got

    def usage(self):
        """(CPU seconds so far, resident KB, private KB) of the program."""
        with open(f"/proc/{self.pid}/stat") as f:
            fields = f.read().rsplit(")", 1)[1].split()
        cpu = (int(fields[11]) + int(fields[12])) / os.sysconf("SC_CLK_TCK")
        return (cpu, *memory(self.pid))

    def close(self):
        try:
            os.kill(self.pid, signal.SIGKILL)
        except ProcessLookupError:
            pass
        os.waitpid(self.pid, 0)
        os.close(self.fd)


def memory(pid):
    """(resident KB, private KB): what the kernel counts for it, and what is its alone."""
    rss = private = 0
    with open(f"/proc/{pid}/smaps_rollup") as f:
        for line in f:
            if line.startswith("Rss:"):
                rss = int(line.split()[1])
            elif line.startswith("Private_"):
                private += int(line.split()[1])
    return rss, private


def cpu_ns(pid):
    """CPU time of every thread of a process, in ns (schedstat: finer than the clock's ticks)."""
    total = 0
    for t in os.listdir(f"/proc/{pid}/task"):
        try:
            with open(f"/proc/{pid}/task/{t}/schedstat") as f:
                total += int(f.read().split()[0])
        except OSError:
            pass
    return total
