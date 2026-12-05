# Stenograph Monorepo

High-throughput, zero-copy, multi-transport structured logger written in Rust with native Node.js / Bun bindings via [NAPI-RS](https://napi.rs).

## Repository Structure

```text
stenograph/
├── Cargo.toml                  # Rust workspace root
├── pnpm-workspace.yaml         # pnpm workspace configuration
├── crates/
│   ├── stenograph/             # Core pure-Rust logging engine (published to crates.io)
│   └── stenograph-js/          # NAPI-RS native binding & TypeScript wrapper (published to npm)
├── benches/                    # Tinybench performance suite (vs. Pino)
└── .github/workflows/          # Cross-platform build & trusted publishing CI
```

## Benchmarks

Measured with [`tinybench`](https://github.com) against [`pino`](https://github.com) (`base: null`, async destination to `/dev/null`, flushed via `afterAll`):

| Benchmark | Pino (avg ops/s) | Stenograph (avg ops/s) | Median Latency | Speedup |
| :--- | ---: | ---: | ---: | ---: |
| **Flat message** | 1,338,970 | **3,513,537** | **291 ns** vs 875 ns | **2.62x** |
| **Object metadata** | 1,021,351 | **1,400,822** | **708 ns** vs 1,083 ns | **1.37x** |
| **Child logger + meta** | 1,088,141 | **1,649,606** | **584 ns** vs 1,000 ns | **1.52x** |

- **Deterministic tail latency:** Holds `±0.08%` variance across 6.5M samples with zero V8 garbage-collection pauses.

---

## Prerequisites

- **Rust** (stable toolchain via `rustup`)
- **Node.js** `>= 20` (or **Bun**)
- **pnpm** `>= 9`

---

## Local Development

### 1. Install Dependencies
```bash
pnpm install
```

### 2. Build Rust Core & Native Addon
```bash
# Build pure Rust core crate
cargo build --release -p stenograph

# Build native Node.js addon + TypeScript wrapper with native CPU SIMD optimizations
RUSTFLAGS="-C target-cpu=native" pnpm --filter @oxidized-js/stenograph build
```

### 3. Run Benchmarks
```bash
node benches/vs-pino.js
# or
bun benches/vs-pino.js
```

### 4. Run Rust Tests
```bash
cargo test --workspace
```

---

## Packages

| Package | Registry | Directory | Description |
| :--- | :--- | :--- | :--- |
| [`stenograph`](./crates/stenograph) | [crates.io](https://crates.io) | `crates/stenograph` | Pure Rust zero-copy logging engine & transports |
| `@oxidized-js/stenograph` | npm | `crates/stenograph-js` | NAPI-RS native addon & TypeScript wrapper |

---

## Releasing

Releases are automated via `.github/workflows/release.yml`:

- **Dry Run (Manual):** Trigger **Actions -> Release -> Run workflow** with `dry_run: true` to cross-compile all 5 OS/architecture `.node` binaries and verify `.crate` + `.tgz` packaging without publishing.
- **Live Publish:** Push a version tag (`v*`) after bumping versions in `crates/stenograph/Cargo.toml` and `crates/stenograph-js/package.json`:
  ```bash
  git tag v0.1.0
  git push origin v0.1.0
  ```
  CI compiles binaries for macOS (`arm64`, `x64`), Linux (`x64`, `arm64`), and Windows (`x64`), publishes `stenograph` to **crates.io**, and publishes `@oxidized-js/stenograph` to **npm** via OIDC Trusted Publishing.

## License

MIT
