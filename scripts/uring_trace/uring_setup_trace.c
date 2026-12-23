// LD_PRELOAD shim: logs the flags word of every io_uring_setup(2) made through libc syscall().
// The io-uring crate (no direct-syscall feature) calls libc::syscall, so this sees monoio's and compio's rings.
// Fault injection (tests only): URING_FAULT_SETUP=<errno> / URING_FAULT_REGISTER=<errno> make that
// syscall fail with that errno without entering the kernel.
// Output: one line per setup on stderr: "URING_SETUP flags=0x.. sq_thread_idle=.. sq_entries=.. ret=..".
#define _GNU_SOURCE
#include <dlfcn.h>
#include <stdarg.h>
#include <errno.h>
#include <stdio.h>
#include <stdlib.h>
#include <sys/syscall.h>
#include <linux/io_uring.h>
long syscall(long n, ...) {
    static long (*real)(long, ...);
    if (!real) real = (long (*)(long, ...))dlsym(RTLD_NEXT, "syscall");
    va_list ap; va_start(ap, n);
    long a[6]; for (int i = 0; i < 6; i++) a[i] = va_arg(ap, long);
    va_end(ap);
    const char *f = n == SYS_io_uring_setup ? getenv("URING_FAULT_SETUP") : n == SYS_io_uring_register ? getenv("URING_FAULT_REGISTER") : NULL;
    if (f && *f) { errno = atoi(f); return -1; }
    long r = real(n, a[0], a[1], a[2], a[3], a[4], a[5]);
    if (n == SYS_io_uring_setup) {
        struct io_uring_params *p = (struct io_uring_params *)a[1];
        fprintf(stderr, "URING_SETUP flags=0x%x sq_thread_idle=%u sq_entries=%u ret=%ld\n", p->flags, p->sq_thread_idle, p->sq_entries, r);
    }
    return r;
}
