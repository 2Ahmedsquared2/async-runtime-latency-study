# Tick to order

`t2o-steady` and `t2o-burst` time the path that a trading program cares about: a price arrives, the program decides, an order leaves. The code is in `src/t2o.rs`, and each runtime has one arm in `src/adapters.rs` or `src/main.rs`. What happens to an order while 8 to 64 busy feeds compete with it is a test of its own: [order-burst.md](order-burst.md).

A mock exchange inside the process sends 64-byte ticks on one TCP connection and takes 64-byte orders on another, over loopback. The program reads a tick, updates a small book, and answers about one tick in seven.

- **What is timed:** from just before the exchange hands the tick to the kernel until it has read the whole order. In a burst all 32 ticks have the same start, so the later ones include the wait for the earlier ones.
- **Steady:** one tick every 100 us. **Burst:** 32 ticks in one write every 3.2 ms. The schedule does not wait for the program.
- **The same for every runtime:** the ticks (a fixed seed), the decision code, the order of the program's reads and writes, and TCP_NODELAY on. A trial that turns TCP_NODELAY off, or sets buffer sizes, quick ACKs or busy polling, is refused.
- **Not the same: the kernel calls behind a read.** `rt2` takes all that waits on a socket with one `readv` (`read_ahead`, on by default); tokio, smol, glommio, monoio, compio and the plain loop (`busypoll`) read one message per call here.
  In a burst that saves `rt2` most of its reads, so it can print a lower figure than the plain loop.
  `rt2-noahead` is `rt2-base` without it, and `rt2-park-noahead` is `rt2-park` without it. A lead of `rt2` counts only if the trial without it has the lead too (registration A22, point 5).
- **Checked:** the exchange works out every order beforehand and compares all bytes. A missing, wrong or extra order ends the run with exit code 1 or 2 and no record.
- **`ARL_T2O_CPU=<n>`** gives the exchange thread that CPU, and keeps every other thread of the process off it.

A record has the usual fields, and:

| field | meaning |
|---|---|
| `cpu_ms` | CPU time of the process in the measured part, **without** the exchange thread |
| `t2o_exchange_cpu_ms` | CPU time of the exchange thread, which never sleeps |
| `t2o_ticks` | ticks in the measured part |
| `t2o_send_lag_p99_ns` | how late the exchange sent its ticks. When this is not small against the result, the machine was too busy and the run says nothing |

## Who keeps a core awake

A runtime that never sleeps answers sooner and uses a whole core for it, so each trial is read with its CPU time. By default `rt2` never sleeps, and tokio, smol, glommio, monoio and compio do. `rt2` with `{"idle":"park"}` sleeps as they do.
glommio can be kept awake with its own `spin_before_park_us`, tokio and smol with a task of the harness (`spinner_us: "forever"`). compio takes that task too, but looks at its sockets less often because of it, and did not keep up with the ticks on a laptop. monoio has no such setting.
(Changed on 2026-12-24, before any run of the round.) That task adds no bookkeeping to a tick when it never ends: such a trial pays one load of a flag per tick, as a trial without the task does. A finite `spinner_us`, which tokio, smol and compio accept here, also costs a clock read, a store and a notify per tick inside the timed path; no trial of the registered round has one.

## What it is not

There is no real exchange, no encryption, no WebSocket and no network card, and only one feed and one order connection. The figures compare runtimes; they are not what a program would see against an exchange.

    ARL_T2O_CPU=2 ARL_KNOBS='{"pin_core":3}' target/release/async-runtime-latency rt2 t2o-steady 1 10 out.json   # built with --features rt2
