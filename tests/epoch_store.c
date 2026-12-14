/* Linux regression test for the actual startup code. No mock IPC or QNX claim. */
#include <assert.h>
#include <errno.h>
#include <fcntl.h>
#include <stdio.h>
#include <string.h>
#include <sys/stat.h>
#include <unistd.h>

enum failure { NONE, WRITE_ERR, SHORT_WRITE, FLUSH_FIRST, CLOSE_FIRST,
               BAD_READ, CORRUPT, FLUSH_SECOND, CLOSE_SECOND, DIR_FLUSH, DIR_CLOSE };
static enum failure fault;
static int regular_syncs, regular_closes;

static int is_directory(int fd) {
    struct stat s;
    assert(fstat(fd, &s) == 0);
    return S_ISDIR(s.st_mode);
}
static int fail_io(void) { errno = EIO; return -1; }
static int test_sync(int fd) {
    if (is_directory(fd)) {
        if (fault == DIR_FLUSH) return fail_io();
    } else {
        ++regular_syncs;
        if ((fault == FLUSH_FIRST && regular_syncs == 1) ||
            (fault == FLUSH_SECOND && regular_syncs == 2)) return fail_io();
    }
    return fsync(fd);
}
static int test_close(int fd) {
    int directory = is_directory(fd);
    int rc = close(fd);
    if (directory && fault == DIR_CLOSE) return fail_io();
    if (!directory) {
        ++regular_closes;
        if ((fault == CLOSE_FIRST && regular_closes == 1) ||
            (fault == CLOSE_SECOND && regular_closes == 2)) return fail_io();
    }
    return rc;
}
static ssize_t test_write(int fd, const void *buf, size_t count) {
    if (fault == WRITE_ERR) return fail_io();
    return write(fd, buf, count - (fault == SHORT_WRITE));
}
static ssize_t test_read(int fd, void *buf, size_t count) {
    if (fault == BAD_READ) return fail_io();
    ssize_t n = read(fd, buf, count);
    if (fault == CORRUPT && n > 0) ((char *)buf)[0] ^= 1;
    return n;
}
#define fsync test_sync
#define close test_close
#define write test_write
#define read test_read
#include "../qnx/runtime/epoch_store.h"
#undef fsync
#undef close
#undef write
#undef read

int main(int argc, char **argv) {
    assert(argc == 2);
    const char *path = argv[1];
    int lock = lock_role(path, "guard");
    assert(lock >= 0);
    for (int i = WRITE_ERR; i <= DIR_CLOSE; ++i) {
        fault = (enum failure)i;
        regular_syncs = regular_closes = 0;
        assert(claim_epoch(path, "guard", (uint64_t)i) < 0);
        fault = NONE;
        /* Even a partial or empty marker must block reuse. */
        assert(claim_epoch(path, "guard", (uint64_t)i) < 0);
    }
    regular_syncs = regular_closes = 0;
    assert(claim_epoch(path, "guard", 20) == 0 && regular_syncs == 2 && regular_closes == 2);
    assert(claim_epoch(path, "guard", 19) < 0);
    assert(chmod(path, 0770) == 0);
    assert(claim_epoch(path, "guard", 21) < 0);
    assert(chmod(path, 0700) == 0);
    assert(close(lock) == 0);
    puts("epoch storage fault paths PASS");
    return 0;
}
