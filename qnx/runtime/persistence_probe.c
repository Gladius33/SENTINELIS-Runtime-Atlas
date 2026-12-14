/* Non-root QNX diagnostic. Use a new, empty, dedicated directory per run.
 * No runtime marker names, activation, deletion or reuse. */
#include <sys/stat.h>
#include <sys/statvfs.h>
#include <fcntl.h>
#include <unistd.h>
#include <errno.h>
#include <stdio.h>
#include <string.h>
#include <secpol/secpol.h>

static int failed;
static long report(const char *op, long rc, int error) {
    printf("%s rc=%ld errno=%d %s\n", op, rc, rc < 0 ? error : 0,
           rc < 0 ? strerror(error) : "OK");
    if (rc < 0) failed = 1;
    return rc;
}
#define STEP(result, name, expr) do { errno = 0; (result) = (expr); \
    report(name, (long)(result), errno); } while (0)
int main(int argc, char **argv) {
    if (argc != 2 || !geteuid() || !getegid()) return 2;
    printf("uid=%u gid=%u type=%u\n", (unsigned)geteuid(),
           (unsigned)getegid(), (unsigned)secpol_type_id());
    int dir, fd, rc;
    STEP(dir,"open.directory",open(argv[1],O_RDONLY|O_DIRECTORY|O_NOFOLLOW));
    if (dir < 0) return 3;
    struct stat st;
    STEP(rc,"fstat.directory",fstat(dir,&st));
    if (rc || !S_ISDIR(st.st_mode) || st.st_uid!=geteuid() || (st.st_mode&0077)) return 3;
    struct statvfs v;
    /* Filesystem identification is recorded separately from persistence. */
    if (statvfs(argv[1], &v) == 0)
        printf("fs=%s flags=%lu\n",v.f_basetype,(unsigned long)v.f_flag);
    else printf("statvfs unavailable errno=%d\n",errno);
    const char name[]="sync-diagnostic.dat";
    STEP(fd,"openat.new-file",openat(dir,name,O_WRONLY|O_CREAT|O_EXCL|O_NOFOLLOW,0600));
    if (fd < 0) return 4;
    char data[64]={0};
    strcpy(data,"AEGIS QNX6 diagnostic");
    ssize_t n;
    STEP(n,"write.file",write(fd,data,sizeof(data)));
    if(n != (ssize_t)sizeof(data)) failed=1;
    STEP(rc,"fsync.file",fsync(fd));
    STEP(rc,"close.file",close(fd));
    STEP(rc,"fsync.directory",fsync(dir));
    STEP(fd,"openat.readback",openat(dir,name,O_RDONLY|O_NOFOLLOW));
    if (fd >= 0) {
        char buf[65];
        STEP(n,"read.file",read(fd,buf,sizeof(buf)));
        if(n != (ssize_t)sizeof(data) || memcmp(buf,data,sizeof(data))) failed=1;
        STEP(rc,"fsync.readonly-file",fsync(fd));
        STEP(rc,"close.readback",close(fd));
    }
    STEP(fd,"openat.read-write",openat(dir,name,O_RDWR|O_NOFOLLOW));
    if (fd >= 0) {
        STEP(rc,"fsync.read-write-file",fsync(fd));
        STEP(rc,"close.read-write",close(fd));
    }
    STEP(rc,"close.directory",close(dir));
    return failed ? 5 : 0;
}
