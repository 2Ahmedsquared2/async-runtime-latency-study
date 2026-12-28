// For measure.py, loaded with LD_PRELOAD: counts the looks of a program by the number of events they returned.
#define _GNU_SOURCE
#include <stddef.h>
#include <sys/epoll.h>

unsigned long look_counts[65];

int epoll_wait(int ep, struct epoll_event *events, int max, int timeout) {
    int n = epoll_pwait(ep, events, max, timeout, NULL);
    if (n >= 0 && n <= 64) look_counts[n]++;
    return n;
}
