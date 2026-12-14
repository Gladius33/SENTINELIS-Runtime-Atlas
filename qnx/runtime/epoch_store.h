/* Startup only. Exclusive trusted directory and role lock, never delete markers. */
#ifndef AEGIS_EPOCH_STORE_H
#define AEGIS_EPOCH_STORE_H
#include <dirent.h>
#include <errno.h>
#include <fcntl.h>
#include <inttypes.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/stat.h>
#ifdef __QNXNTO__
#include <sys/statvfs.h>
#endif
#include <unistd.h>

static int state_error(const char *op, int err) {
    fprintf(stderr, "AEGIS_STATE op=%s errno=%d (%s)\n", op, err, strerror(err));
    errno = err;
    return -1;
}

static int state_close(int fd, const char *op) {
    /* Never retry close. The descriptor may already have been released. */
    return close(fd) == 0 ? 0 : state_error(op, errno);
}

static int state_directory(const char *path, const char *open_op) {
    int d = open(path, O_RDONLY | O_DIRECTORY | O_NOFOLLOW);
    if (d < 0) return state_error(open_op, errno);
    struct stat st;
    if (fstat(d, &st) < 0) state_error("directory.fstat", errno);
    else if (!S_ISDIR(st.st_mode) || st.st_uid != geteuid() || (st.st_mode & 0022))
        state_error("directory.permissions", EPERM);
    else return d;
    state_close(d, "directory.close");
    return -1;
}

static int lock_role(const char *dir, const char *role) {
    int d = state_directory(dir, "lock.open_directory");
    if (d < 0) return -1;
    char name[64];
    int n = snprintf(name, sizeof(name), "%s.lock", role);
    if (n < 0 || (size_t)n >= sizeof(name)) {
        state_error("lock.name", n < 0 ? errno : ENAMETOOLONG);
        state_close(d, "lock.close_directory");
        return -1;
    }
    int f = openat(d, name, O_RDWR | O_CREAT | O_NOFOLLOW | O_NONBLOCK, 0600);
    if (f < 0) state_error("lock.openat", errno);
    if (state_close(d, "lock.close_directory") < 0 || f < 0) {
        if (f >= 0) state_close(f, "lock.close");
        return -1;
    }
    struct stat st;
    struct flock l = {0};
    l.l_type = F_WRLCK;
    l.l_whence = SEEK_SET;
    if (fstat(f, &st) < 0) state_error("lock.fstat", errno);
    else if (!S_ISREG(st.st_mode) || st.st_uid != geteuid() || (st.st_mode & 0077) || st.st_nlink != 1)
        state_error("lock.permissions", EPERM);
    else if (fcntl(f, F_SETLK, &l) < 0) state_error("lock.fcntl", errno);
    else return f;
    state_close(f, "lock.close");
    return -1;
}

static int check_highwater(int d, const char *role, uint64_t epoch) {
    int copy = dup(d);
    if (copy < 0) return state_error("scan.dup", errno);
    DIR *dir = fdopendir(copy);
    if (!dir) {
        state_error("scan.fdopendir", errno);
        state_close(copy, "scan.close");
        return -1;
    }
    size_t len = strlen(role);
    int rc = 0;
    for (;;) {
        errno = 0;
        struct dirent *e = readdir(dir);
        if (!e) {
            if (errno) rc = state_error("scan.readdir", errno);
            break;
        }
        if (strncmp(e->d_name, role, len) || e->d_name[len] != '-') continue;
        const char *start = e->d_name + len + 1;
        char *end = NULL;
        errno = 0;
        unsigned long long value = strtoull(start, &end, 10);
        if (errno || *start < '1' || *start > '9' || !end || strcmp(end, ".used")) {
            rc = state_error("scan.invalid_marker", errno ? errno : EINVAL);
            break;
        }
        if (value >= epoch) {
            rc = state_error("scan.epoch_not_new", EEXIST);
            break;
        }
    }
    if (closedir(dir) < 0) rc = state_error("scan.closedir", errno);
    return rc;
}

static const char marker_text[] = "AEGIS epoch claimed; reconciliation required before a new epoch\n";

/* Check the same marker by name after the first successful flush and close.
 * On Power-Safe, fsync of a regular file commits a filesystem-wide snapshot.
 * This assumes mandatory device sync and no suppression of snapshot errors.
 * Never downgrade an attempted synchronization failure. */
static int confirm_marker(int d, const char *name, const struct stat *created) {
    int fd = openat(d, name, O_RDONLY | O_NOFOLLOW | O_NONBLOCK);
    if (fd < 0) return state_error("epoch.reopen", errno);
    struct stat st;
    char data[sizeof(marker_text)];
    int rc = -1;
    if (fstat(fd, &st) < 0) state_error("epoch.restat", errno);
    else if (!S_ISREG(st.st_mode) || st.st_uid != geteuid() || (st.st_mode & 0077) ||
             st.st_nlink != 1 || created->st_dev != st.st_dev || created->st_ino != st.st_ino)
        state_error("epoch.identity", EPERM);
    else {
        ssize_t got = read(fd, data, sizeof(data));
        if (got < 0) state_error("epoch.readback", errno);
        else if (got != (ssize_t)(sizeof(marker_text) - 1) ||
                 memcmp(data, marker_text, sizeof(marker_text) - 1))
            state_error("epoch.contents", EIO);
        else if (fsync(fd) < 0) state_error("epoch.fsync_reopened", errno);
        else rc = 0;
    }
    if (state_close(fd, "epoch.close_reopened") < 0) rc = -1;
    return rc;
}

#ifdef __QNXNTO__
static int check_qnx6(int d, const char *path) {
    struct statvfs fs;
    struct stat opened, named;
    /* fstatvfs on a directory can return ENOSYS on QNX SDP 8. */
    if (fstat(d, &opened) < 0) return state_error("volume.fstat", errno);
    if (statvfs(path, &fs) < 0) return state_error("volume.statvfs", errno);
    if (lstat(path, &named) < 0) return state_error("volume.lstat", errno);
    if (!S_ISDIR(named.st_mode) || named.st_dev != opened.st_dev || named.st_ino != opened.st_ino)
        return state_error("volume.identity", EXDEV);
    if (strcmp(fs.f_basetype, "qnx6")) return state_error("volume.requires_qnx6", ENOTSUP);
    if (fs.f_flag & ST_RDONLY) return state_error("volume.read_only", EROFS);
    return 0;
}
#endif

static int claim_epoch(const char *dir, const char *role, uint64_t epoch) {
    int d = state_directory(dir, "epoch.open_directory");
    if (d < 0) return -1;
    int rc = -1;
#ifdef __QNXNTO__
    if (check_qnx6(d, dir) < 0) goto done;
#endif
    if (check_highwater(d, role, epoch) < 0) goto done;
    char name[96];
    int n = snprintf(name, sizeof(name), "%s-%" PRIu64 ".used", role, epoch);
    if (n < 0 || (size_t)n >= sizeof(name)) {
        state_error("epoch.name", n < 0 ? errno : ENAMETOOLONG);
        goto done;
    }
    int f = openat(d, name, O_WRONLY | O_CREAT | O_EXCL | O_NOFOLLOW, 0600);
    if (f < 0) {
        state_error("epoch.create", errno);
        goto done;
    }
    struct stat created;
    if (fstat(f, &created) < 0) {
        state_error("epoch.fstat_new", errno);
        state_close(f, "epoch.close_file");
        goto done;
    }
    ssize_t written = write(f, marker_text, sizeof(marker_text) - 1);
    if (written < 0) state_error("epoch.write", errno);
    else if (written != (ssize_t)(sizeof(marker_text) - 1))
        state_error("epoch.short_write", EIO);
    else if (fsync(f) < 0) state_error("epoch.fsync_file", errno);
    else rc = 0;
    if (state_close(f, "epoch.close_file") < 0) rc = -1;
    if (rc == 0) rc = confirm_marker(d, name, &created);
#ifndef __QNXNTO__
    if (fsync(d) < 0) rc = state_error("epoch.fsync_directory", errno);
#endif
done:
    if (state_close(d, "epoch.close_directory") < 0) rc = -1;
    return rc;
}
#endif
