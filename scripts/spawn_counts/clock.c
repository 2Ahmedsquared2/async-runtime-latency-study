// For count.py, loaded with LD_PRELOAD: a clock that moves by CLOCK_STEP nanoseconds at each reading. The wait for a timer is then always
// the same number of turns.
#define _GNU_SOURCE
#include <stdlib.h>
#include <time.h>

static unsigned long long now = 1000000000000ULL;
static long step;

int clock_gettime(clockid_t id, struct timespec *t) {
    (void)id;
    if (!step) {
        const char *s = getenv("CLOCK_STEP");
        step = s ? atol(s) : 50;
    }
    unsigned long long n = __atomic_add_fetch(&now, step, __ATOMIC_SEQ_CST);
    t->tv_sec = n / 1000000000ULL;
    t->tv_nsec = n % 1000000000ULL;
    return 0;
}
