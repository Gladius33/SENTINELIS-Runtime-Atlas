#define _POSIX_C_SOURCE 200809L
#include <stdio.h>
#include <stdint.h>
#include <inttypes.h>
#include <time.h>
#include <errno.h>

#define CYCLES 100
#define PERIOD_NS 10000000LL
#define DEADLINE_NS 2000000LL
#define WORK_NS 500000LL

typedef struct {
    int64_t planned;
    int64_t started;
    int64_t finished;
} sample_t;

static int64_t now_ns(void)
{
    struct timespec ts;
    if (clock_gettime(CLOCK_MONOTONIC, &ts) != 0) {
        return -1;
    }
    return (int64_t)ts.tv_sec * 1000000000LL + ts.tv_nsec;
}

static struct timespec to_timespec(int64_t value)
{
    struct timespec ts;
    ts.tv_sec = (time_t)(value / 1000000000LL);
    ts.tv_nsec = (long)(value % 1000000000LL);
    return ts;
}

int main(void)
{
    sample_t samples[CYCLES];
    int64_t base = now_ns();
    if (base < 0) {
        perror("clock_gettime");
        return 1;
    }
    base += 20000000LL;

    for (int i = 0; i < CYCLES; ++i) {
        int64_t planned = base + i * PERIOD_NS;
        struct timespec wakeup = to_timespec(planned);
        int err;

        do {
            err = clock_nanosleep(CLOCK_MONOTONIC, TIMER_ABSTIME, &wakeup, NULL);
        } while (err == EINTR);
        if (err != 0) {
            fprintf(stderr, "clock_nanosleep: error %d\n", err);
            return 1;
        }

        int64_t started = now_ns();
        if (started < 0) {
            perror("clock_gettime");
            return 1;
        }
        int64_t finished;
        do {
            finished = now_ns();
            if (finished < 0) {
                perror("clock_gettime");
                return 1;
            }
        } while (finished - started < WORK_NS);

        samples[i].planned = planned;
        samples[i].started = started;
        samples[i].finished = finished;
    }

    puts("cycle,planned_ns,started_ns,finished_ns,start_lag_ns,execution_ns,deadline_lateness_ns,missed");
    for (int i = 0; i < CYCLES; ++i) {
        int64_t lag = samples[i].started - samples[i].planned;
        int64_t execution = samples[i].finished - samples[i].started;
        int64_t lateness = samples[i].finished - (samples[i].planned + DEADLINE_NS);
        printf("%d,%" PRId64 ",%" PRId64 ",%" PRId64 ",%" PRId64 ",%" PRId64 ",%" PRId64 ",%d\n",
               i + 1, samples[i].planned, samples[i].started, samples[i].finished,
               lag, execution, lateness, lateness > 0);
    }
    return 0;
}
