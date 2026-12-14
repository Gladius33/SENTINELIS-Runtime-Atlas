/*
 * Deadline Inspector — QNX IPC baseline/overload workload.
 * SPDX-License-Identifier: Apache-2.0
 *
 * The server is a separate QNX process reached through name_attach/name_open.
 * The client times synchronous MsgSend() (including server processing and reply).
 * Results use the same eight-column CSV schema as deadline_probe.c.
 *
 * Original workload behavior executed on QNX 8 on 2026-11-19.
 * Optional ClockCycles() sidecar instrumentation has not yet been rerun on QNX.
 */
#define _POSIX_C_SOURCE 200809L

#include <sys/neutrino.h>
#include <sys/dispatch.h>
#include <sys/iofunc.h>
#include <sys/iomsg.h>
#include <errno.h>
#include <inttypes.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <time.h>

#define SERVICE_NAME "deadline-inspector-ipc"
#define MSG_WORK ((uint16_t)(_IO_MAX + 5))
#define MSG_STOP ((uint16_t)(_IO_MAX + 6))
#define PERIOD_NS INT64_C(10000000)
#define DEADLINE_NS INT64_C(2000000)
#define MAX_CYCLES 2000u
#define MAX_WORK_US 10000u

typedef struct {
    uint16_t type;
    uint16_t reserved;
    uint32_t sequence;
    uint32_t work_us;
} request_t;

typedef struct {
    uint32_t sequence;
    uint32_t status;
} reply_t;

typedef union {
    uint16_t type;
    struct _pulse pulse;
    request_t request;
} receive_t;

static int64_t now_ns(void)
{
    struct timespec ts;
    if (clock_gettime(CLOCK_MONOTONIC, &ts) != 0) {
        return -1;
    }
    return (int64_t)ts.tv_sec * INT64_C(1000000000) + ts.tv_nsec;
}

static struct timespec to_timespec(int64_t ns)
{
    struct timespec ts;
    ts.tv_sec = (time_t)(ns / INT64_C(1000000000));
    ts.tv_nsec = (long)(ns % INT64_C(1000000000));
    return ts;
}

static int parse_uint(const char *value, uint32_t maximum, uint32_t *out)
{
    char *end = NULL;
    unsigned long number;

    if (value == NULL || *value == '\0' || *value == '-') {
        return -1;
    }

    errno = 0;
    number = strtoul(value, &end, 10);
    if (errno != 0 || end == value || *end != '\0' ||
        number == 0 || number > maximum) {
        return -1;
    }

    *out = (uint32_t)number;
    return 0;
}

/* Deliberately burns CPU to simulate a slow real-time server. */
static int busy_work(uint32_t work_us)
{
    int64_t begin = now_ns();
    int64_t duration = (int64_t)work_us * 1000;
    if (begin < 0) {
        return -1;
    }

    for (;;) {
        int64_t current = now_ns();
        if (current < 0) {
            return -1;
        }
        if (current - begin >= duration) {
            return 0;
        }
    }
}

static int run_server(void)
{
    name_attach_t *attach = name_attach(NULL, SERVICE_NAME, 0);
    if (attach == NULL) {
        perror("name_attach");
        return EXIT_FAILURE;
    }

    fprintf(stderr, "IPC server ready: /dev/name/local/%s\n", SERVICE_NAME);
    int outcome = EXIT_SUCCESS;
    int running = 1;

    while (running) {
        receive_t message;
        memset(&message, 0, sizeof(message));

        int rcvid = MsgReceive(attach->chid, &message, sizeof(message), NULL);
        if (rcvid < 0) {
            if (errno == EINTR) {
                continue;
            }
            perror("MsgReceive");
            outcome = EXIT_FAILURE;
            break;
        }
        if (rcvid == 0) {
            /* name_attach channels also deliver connection-management pulses. */
            if (message.pulse.code == _PULSE_CODE_DISCONNECT) {
                (void)ConnectDetach(message.pulse.scoid);
            }
            continue;
        }

        /* name_open() can generate a reserved QNX _IO_CONNECT request.
           Acknowledge it, otherwise the client may fail to connect. */
        if (message.type == _IO_CONNECT) {
            if (MsgReply(rcvid, 0, NULL, 0) < 0) {
                perror("MsgReply _IO_CONNECT");
                outcome = EXIT_FAILURE;
                break;
            }
            continue;
        }
        if (message.type <= _IO_MAX) {
            (void)MsgError(rcvid, ENOSYS);
            continue;
        }

        if (message.type == MSG_STOP) {
            if (MsgReply(rcvid, 0, NULL, 0) < 0) {
                perror("MsgReply stop");
                outcome = EXIT_FAILURE;
            }
            running = 0;
            continue;
        }
        if (message.type != MSG_WORK ||
            message.request.work_us > MAX_WORK_US) {
            (void)MsgError(rcvid, EINVAL);
            continue;
        }

        reply_t reply;
        reply.sequence = message.request.sequence;
        reply.status = busy_work(message.request.work_us) == 0 ? 0u : 1u;
        if (MsgReply(rcvid, 0, &reply, sizeof(reply)) < 0) {
            perror("MsgReply");
            outcome = EXIT_FAILURE;
            break;
        }
    }

    if (name_detach(attach, 0) < 0) {
        perror("name_detach");
        outcome = EXIT_FAILURE;
    }
    return outcome;
}

static int open_server(void)
{
    int connection = name_open(SERVICE_NAME, 0);
    if (connection < 0) {
        perror("name_open (start server first)");
    }
    return connection;
}

static int run_client(uint32_t cycles, uint32_t work_us, const char *anchors_path)
{
    int connection = open_server();
    if (connection < 0) {
        return EXIT_FAILURE;
    }

    FILE *anchors = NULL;
    if (anchors_path != NULL) {
        anchors = fopen(anchors_path, "w");
        if (anchors == NULL) {
            perror("fopen anchors");
            (void)name_close(connection);
            return EXIT_FAILURE;
        }
        fputs("cycle,clockcycles_before_send,clockcycles_after_reply\n", anchors);
    }

    int64_t base = now_ns();
    if (base < 0) {
        perror("clock_gettime");
        (void)name_close(connection);
        return EXIT_FAILURE;
    }
    base += INT64_C(20000000);

    /* The CSV is emitted after measuring each iteration. This can perturb
       subsequent cycles, so the experiment should not be treated as a WCET test. */
    puts("cycle,planned_ns,started_ns,finished_ns,start_lag_ns,execution_ns,deadline_lateness_ns,missed");

    for (uint32_t i = 0; i < cycles; ++i) {
        int64_t planned = base + (int64_t)i * PERIOD_NS;
        struct timespec wakeup = to_timespec(planned);
        int result;
        do {
            result = clock_nanosleep(CLOCK_MONOTONIC, TIMER_ABSTIME, &wakeup, NULL);
        } while (result == EINTR);
        if (result != 0) {
            fprintf(stderr, "clock_nanosleep: %d\n", result);
            (void)name_close(connection);
            return EXIT_FAILURE;
        }

        int64_t started = now_ns();
        request_t request = { MSG_WORK, 0, i + 1, work_us };
        reply_t reply = { 0, 1 };
        /* Hardware cycle-counter brackets from the SAME CLIENT thread.
           QNX 8 requires its cycle counters to be synchronized across CPUs.
           A matching kernel exchange must lie wholly inside this interval. */
        uint64_t cycles_before_send = ClockCycles();
        if (started < 0 ||
            MsgSend(connection, &request, sizeof(request), &reply, sizeof(reply)) < 0) {
            perror("clock_gettime / MsgSend");
            (void)name_close(connection);
            return EXIT_FAILURE;
        }
        uint64_t cycles_after_reply = ClockCycles();
        int64_t finished = now_ns();
        if (finished < 0 || reply.sequence != i + 1 || reply.status != 0) {
            fprintf(stderr, "Invalid server reply on cycle %u\n", i + 1);
            (void)name_close(connection);
            return EXIT_FAILURE;
        }

        int64_t lag = started - planned;
        int64_t duration = finished - started;
        int64_t lateness = finished - (planned + DEADLINE_NS);
        printf("%" PRIu32 ",%" PRId64 ",%" PRId64 ",%" PRId64
               ",%" PRId64 ",%" PRId64 ",%" PRId64 ",%d\n",
               i + 1, planned, started, finished,
               lag, duration, lateness, lateness > 0 ? 1 : 0);
        if (anchors != NULL) {
            if (fprintf(anchors, "%" PRIu32 ",%" PRIu64 ",%" PRIu64 "\n",
                        i + 1, cycles_before_send, cycles_after_reply) < 0) {
                perror("write ClockCycles anchors");
                fclose(anchors);
                (void)name_close(connection);
                return EXIT_FAILURE;
            }
        }
    }
    if (anchors != NULL && fclose(anchors) != 0) {
        perror("fclose anchors");
        (void)name_close(connection);
        return EXIT_FAILURE;
    }
    if (name_close(connection) < 0) {
        perror("name_close");
        return EXIT_FAILURE;
    }
    return EXIT_SUCCESS;
}

static int stop_server(void)
{
    int connection = open_server();
    if (connection < 0) {
        return EXIT_FAILURE;
    }
    request_t request = { MSG_STOP, 0, 0, 0 };
    int status = MsgSend(connection, &request, sizeof(request), NULL, 0);
    if (status < 0) {
        perror("MsgSend stop");
    }
    (void)name_close(connection);
    return status < 0 ? EXIT_FAILURE : EXIT_SUCCESS;
}

int main(int argc, char *argv[])
{
    if (argc == 2 && strcmp(argv[1], "server") == 0) {
        return run_server();
    }
    if (argc == 2 && strcmp(argv[1], "stop") == 0) {
        return stop_server();
    }
    if ((argc == 4 || argc == 5) && strcmp(argv[1], "client") == 0) {
        uint32_t cycles, work_us;
        if (parse_uint(argv[2], MAX_CYCLES, &cycles) != 0 ||
            parse_uint(argv[3], MAX_WORK_US, &work_us) != 0) {
            fprintf(stderr, "cycles must be 1..%u, work_us 1..%u\n",
                    MAX_CYCLES, MAX_WORK_US);
            return EXIT_FAILURE;
        }
        return run_client(cycles, work_us, argc == 5 ? argv[4] : NULL);
    }
    fprintf(stderr, "Usage: %s server | client <cycles> <work_us> [anchors.csv] | stop\n",
            argv[0]);
    return EXIT_FAILURE;
}
