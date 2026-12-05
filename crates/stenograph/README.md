# stenograph

High-throughput, zero-copy, multi-transport structured logger for Rust.

`stenograph` formats JSON log lines into thread-local `BytesMut` slabs, freezes them into reference-counted `Bytes` slices in O(1) pointer bumps, and broadcasts them across bounded `crossbeam-channel` queues to dedicated background transport workers with automatic micro-batching.

## Features

- **Thread-local slab allocation:** Reuses pre-warmed 64 KB `BytesMut` slabs per thread via `slab.split().freeze()`, avoiding per-log heap allocations.
- **Zero-copy multi-transport fanout:** Clones `Bytes` handles (atomic refcount bump only) across all configured sinks.
- **Isolated sink workers:** Each `Transport` runs on its own OS thread with bounded backpressure (`try_send`) and automatic batching (up to 256 records per write) so a slow disk or network sink never stalls hot caller threads.
- **Cached coarse timestamps:** Reads epoch milliseconds via `coarsetime` and caches formatted `itoa` digits until the millisecond ticks.
- **Pre-baked child prefixes:** Splice pre-serialized JSON fields via `memcpy` without re-serializing shared context.

## Installation

```bash
cargo add stenograph
```

## Quick Start

```rust
use serde::Serialize;
use stenograph::{FileTransport, LoggerEngine, StdoutTransport};

#[derive(Serialize)]
struct RequestMeta<'a> {
    req_id: u64,
    path: &'a str,
    status: u16,
}

fn main() -> std::io::Result<()> {
    let logger = LoggerEngine::new(vec![
        Box::new(StdoutTransport::new()),
        Box::new(FileTransport::new("./app.log")?),
    ]);

    // Flat message
    logger.log::<()>(30, "server started", None, None);

    // Structured metadata
    let meta = RequestMeta {
        req_id: 42,
        path: "/api/v1/users",
        status: 200,
    };
    logger.log(30, "request handled", Some(&meta), None);

    // Drain all transport queues and flush buffers before shutdown
    logger.flush();
    Ok(())
}
```

## Log Level Weights

`LoggerEngine::log` accepts standard numeric level weights:

| Weight | Level |
| :--- | :--- |
| `10` | `trace` |
| `20` | `debug` |
| `30` | `info` |
| `40` | `warn` |
| `50` | `error` |
| `60` | `fatal` |

## Implementing Custom Transports

Implement the `Transport` trait to add custom sinks (rotating files, HTTP/OTLP batchers, ring buffers, or test collectors):

```rust
use bytes::Bytes;
use stenograph::Transport;

pub struct CustomTransport;

impl Transport for CustomTransport {
    fn write_batch(&mut self, batch: &[Bytes]) {
        for line in batch {
            // Write pre-formatted JSON line bytes (includes trailing '\n')
            let _ = line;
        }
    }

    fn flush(&mut self) {
        // Flush underlying sink buffers
    }
}
```

## License

MIT
