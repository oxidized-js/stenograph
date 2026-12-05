
use std::cell::RefCell;
use bytes::{BufMut, Bytes, BytesMut};
use crossbeam_channel::{bounded, Sender};
use serde::Serialize;
use std::fs::OpenOptions;
use std::io::{self, BufWriter, Write};
use std::sync::mpsc;
use std::thread;
use coarsetime::Clock;

thread_local! {
  static SLAB: RefCell<SlabState> = RefCell::new(SlabState {
    buf: BytesMut::with_capacity(64 * 1024),
    last_ms: 0,
    ts_cache: [0; 20],
    ts_len: 0,
  });
}

pub trait Transport: Send + 'static {
	fn write_batch(&mut self, batch: &[Bytes]);
	fn flush(&mut self);
}

struct SlabState {
	buf: BytesMut,
	last_ms: u64,
	ts_cache: [u8; 20],
	ts_len: usize,
}

enum Msg {
	Line(Bytes),
	Flush(mpsc::SyncSender<()>),
}

pub struct LoggerEngine {
	sinks: Vec<Sender<Msg>>,
}

impl LoggerEngine {
	pub fn new(transports: Vec<Box<dyn Transport>>) -> Self {
		let mut sinks = Vec::with_capacity(transports.len());

		for mut t in transports {
			let (tx, rx) = bounded::<Msg>(16_384);
			sinks.push(tx);

			thread::spawn(move || {
				let mut batch = Vec::with_capacity(256);

				while let Ok(first) = rx.recv() {
					let mut flush_ack = None;

					match first {
						Msg::Line(line) => batch.push(line),
						Msg::Flush(ack) => flush_ack = Some(ack),
					}

					while batch.len() < 256 && flush_ack.is_none() {
						match rx.try_recv() {
							Ok(Msg::Line(line)) => batch.push(line),
							Ok(Msg::Flush(ack)) => {
								flush_ack = Some(ack);
								break;
							}
							Err(_) => break,
						}
					}

					if !batch.is_empty() {
						t.write_batch(&batch);
						batch.clear();
					}

					if let Some(ack) = flush_ack {
						t.flush();
						let _ = ack.send(());
					}
				}
			});
		}

		Self { sinks }
	}

	#[inline]
	pub fn log<T: Serialize>(
		&self,
		level_weight: u8,
		msg: &str,
		meta: Option<&T>,
		prefix_json_fields: Option<&[u8]>,
	) {
		let now_ms = Clock::now_since_epoch().as_millis();
		let level = match level_weight {
			10 => b"\"trace\"".as_slice(),
			20 => b"\"debug\"",
			30 => b"\"info\"",
			40 => b"\"warn\"",
			50 => b"\"error\"",
			60 => b"\"fatal\"",
			_ => b"\"info\"",
		};

		SLAB.with(|cell| {
			let mut state = cell.borrow_mut();
			if state.buf.capacity() < 1024 {
				state.buf = BytesMut::with_capacity(64 * 1024);
			}

			// Only format timestamp digits when the millisecond actually ticks
			if now_ms != state.last_ms {
				let mut itoa_buf = itoa::Buffer::new();
				let s = itoa_buf.format(now_ms).as_bytes();
				state.ts_cache[..s.len()].copy_from_slice(s);
				state.ts_len = s.len();
				state.last_ms = now_ms;
			}

			let s = &mut *state;
			let mut writer = (&mut s.buf).writer();
			let _ = writer.write_all(b"{\"time\":");
			let _ = writer.write_all(&s.ts_cache[..s.ts_len]);

			let _ = writer.write_all(b",\"level\":");
			let _ = writer.write_all(level);
			let _ = writer.write_all(b",\"msg\":");
			let _ = serde_json::to_writer(&mut writer, msg);

			if let Some(prefix) = prefix_json_fields {
				if !prefix.is_empty() {
					let _ = writer.write_all(b",");
					let _ = writer.write_all(prefix);
				}
			}

			if let Some(m) = meta {
				let _ = writer.write_all(b",\"meta\":");
				let _ = serde_json::to_writer(&mut writer, m);
			}

			let _ = writer.write_all(b"}\n");

			let frozen: Bytes = state.buf.split().freeze();
			for tx in &self.sinks {
				let _ = tx.try_send(Msg::Line(frozen.clone()));
			}
		});
	}


	/// Blocks until every transport thread has drained its queue and flushed its buffer.
	pub fn flush(&self) {
		let mut acks = Vec::with_capacity(self.sinks.len());
		for tx in &self.sinks {
			let (ack_tx, ack_rx) = mpsc::sync_channel(1);
			if tx.send(Msg::Flush(ack_tx)).is_ok() {
				acks.push(ack_rx);
			}
		}
		for ack_rx in acks {
			let _ = ack_rx.recv();
		}
	}
}

pub struct StdoutTransport(BufWriter<io::Stdout>);
impl StdoutTransport {
	pub fn new() -> Self {
		Self(BufWriter::with_capacity(64 * 1024, io::stdout()))
	}
}

impl Default for StdoutTransport {
	fn default() -> Self {
		Self::new()
	}
}

pub struct FileTransport(BufWriter<std::fs::File>);
impl FileTransport {
	pub fn new(path: &str) -> io::Result<Self> {
		let file = OpenOptions::new().create(true).append(true).open(path)?;
		Ok(Self(BufWriter::with_capacity(128 * 1024, file)))
	}
}

impl Transport for FileTransport {
	fn write_batch(&mut self, batch: &[Bytes]) {
		for line in batch {
			let _ = self.0.write_all(line);
		}
		let _ = self.0.flush();
	}

	fn flush(&mut self) {
		let _ = self.0.flush();
	}
}

impl Transport for StdoutTransport {
	fn write_batch(&mut self, batch: &[Bytes]) {
		for line in batch {
			let _ = self.0.write_all(line);
		}
		let _ = self.0.flush();
	}

	fn flush(&mut self) {
		let _ = self.0.flush();
	}
}