# Stenograph

High-throughput, zero-copy, multi-transport structured logger written in Rust with first-class Node.js / Bun bindings via [NAPI-RS](https://napi.rs).

Built to eliminate V8 heap churn, `JSON.stringify` bottlenecks, and worker-thread IPC overhead in high-volume services.

## Benchmarks

Measured with [`tinybench`](https://github.com) against [`pino`](https://github.com) (`base: null`, async destination to `/dev/null`, flushed via `afterAll`):

| Benchmark | Pino (avg ops/s) | Stenograph (avg ops/s) | Median Latency | Speedup |
| :--- | ---: | ---: | ---: | ---: |
| **Flat message** | 1,338,970 | **3,513,537** | **291 ns** vs 875 ns | **2.62x** |
| **Object metadata** | 1,021,351 | **1,400,822** | **708 ns** vs 1,083 ns | **1.37x** |
| **Child logger + meta** | 1,088,141 | **1,649,606** | **584 ns** vs 1,000 ns | **1.52x** |

* **Deterministic latency:** Stenograph holds `±0.08%` variance across 6.5M samples with zero V8 garbage-collection pauses.

---

## Architecture

* **Thread-local `BytesMut` slabs:** Formats log lines into pre-warmed 64 KB slabs and slices off immutable, reference-counted `Bytes` handles in O(1) pointer bumps (`slab.split().freeze()`).
* **Bump-allocated FFI traversal:** Incoming JS strings and metadata objects are read directly into a thread-local `bumpalo` arena via raw NAPI calls and reset in a single instruction—avoiding global heap `malloc`/`free` churn.
* **Pre-baked child loggers:** `logger.child(bindings)` serializes bindings once in Rust and splices raw JSON bytes via `memcpy` on every log call.
* **Isolated multi-transport fanout:** Formatted `Bytes` slices are broadcast (atomic refcount bump, zero copy) across bounded `crossbeam-channel` queues to dedicated background transport threads with automatic micro-batching.
* **Cached coarse timestamps:** Uses `coarsetime` + `itoa` and caches formatted epoch digits until the millisecond ticks.

---

## Installation

### Node.js / Bun / TypeScript
```bash
npm install @oxidized-js/stenograph
# or
pnpm add @oxidized-js/stenograph
```

### Rust
```bash
cargo add stenograph
```

---

## Usage (TypeScript / JavaScript)

```ts
import { createLogger } from '@oxidized-js/stenograph'

const logger = createLogger({
  level: 'info',
  stdout: true,
  file: './logs/app.log', // optional file transport
})

logger.info('server listening')
logger.info({ port: 3000, env: 'production' }, 'startup complete')

// Child loggers pre-serialize bindings in Rust for zero-allocation splicing
const reqLogger = logger.child({ service: 'auth', region: 'us-west' })
reqLogger.warn({ userId: 42, latencyMs: 18.4 }, 'slow token verification')

// Automatically flushes on beforeExit/exit, or call manually:
logger.flush()
```

### API

* `createLogger(options?)`
  * `level?: 'trace' | 'debug' | 'info' | 'warn' | 'error' | 'fatal'` (default: `'info'`)
  * `stdout?: boolean` (default: `true`)
  * `file?: string` (optional append-mode file path)
  * `autoFlushOnExit?: boolean` (default: `true`)
* `logger.trace | debug | info | warn | error | fatal(msg)`
* `logger.trace | debug | info | warn | error | fatal(meta, msg?)`
* `logger.child(bindings): Logger`
* `logger.setLevel(level): void`
* `logger.flush(): void`

---

## Usage (Rust)

```rust
use serde::Serialize
use stenograph::{FileTransport, LoggerEngine, StdoutTransport}

#[derive(Serialize)]
struct RequestMeta<'a> {
  req_id: u64,
  path: &'a str,
}

fn main() -> std::io::Result<()> {
  let logger = LoggerEngine::new(vec![
    Box::new(StdoutTransport::new()),
    Box::new(FileTransport::new("./app.log")?),
  ])

  logger.log(
    30, // info
    "request handled",
    Some(&RequestMeta { req_id: 101, path: "/v1/health" }),
    None,
  )

  logger.flush()
  Ok(())
}
```

### Custom Transports

Implement the `Transport` trait to plug in custom sinks (network collectors, rotating files, ring buffers):

```rust
use bytes::Bytes
use stenograph::Transport

pub struct CustomTransport

impl Transport for CustomTransport {
  fn write_batch(&mut self, batch: &[Bytes]) {
    for line in batch {
      // batch write slice
    }
  }

  fn flush(&mut self) {
    // flush underlying sink
  }
}
```

---

## Building from Source

```bash
# Build pure Rust core
cargo build --release -p stenograph

# Build native Node.js addon with native CPU SIMD optimizations
RUSTFLAGS="-C target-cpu=native" napi build --release
```

## License

MIT
