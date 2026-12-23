// Gives the terminal back when the board traps, as ratatui's panic hook does for the Rust's. Blood
// says what trapped on stderr and calls `_exit`, with nothing to hook between, so `_exit` is ours.
// The message waits in a pipe meanwhile: written on the other screen, it would go with it.
#define _GNU_SOURCE
#include <fcntl.h>
#include <stdlib.h>
#include <termios.h>
#include <unistd.h>

static struct termios was;
static volatile pid_t board; // 0: not armed
static int err = -1, said = -1;

static void all(int fd, const char *s, ssize_t n) {
    while (n > 0) {
        ssize_t k = write(fd, s, n);
        if (k <= 0) return;
        s += k;
        n -= k;
    }
}

void bullpen_guard(const struct termios *mode) {
    int ends[2];
    was = *mode;
    if (isatty(2) && pipe(ends) == 0) {
        for (int i = 0; i < 2; i++) {
            fcntl(ends[i], F_SETFD, FD_CLOEXEC);
            fcntl(ends[i], F_SETFL, O_NONBLOCK);
        }
        err = fcntl(2, F_DUPFD_CLOEXEC, 3);
        said = ends[0];
        dup2(ends[1], 2);
        close(ends[1]);
    }
    board = getpid();
}

void bullpen_unguard(void) {
    char buf[4096];
    ssize_t n;
    board = 0;
    if (err < 0) return;
    dup2(err, 2);
    while ((n = read(said, buf, sizeof buf)) > 0) all(2, buf, n);
    close(err);
    close(said);
    err = said = -1;
}

void _exit(int code) {
    static const char back[] = "\x1b[?2004l\x1b[?1049l\x1b[?25h";
    if (board && board == getpid()) {
        all(1, back, sizeof back - 1);
        tcsetattr(0, TCSANOW, &was);
        bullpen_unguard();
    }
    _Exit(code);
}
