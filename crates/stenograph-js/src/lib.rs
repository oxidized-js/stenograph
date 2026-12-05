#[global_allocator]
static GLOBAL: mimalloc::MiMalloc = mimalloc::MiMalloc;

use bumpalo::Bump;
use napi::bindgen_prelude::*;
use napi::sys;
use napi_derive::napi;
use serde::ser::{Serialize, SerializeMap, SerializeSeq, Serializer};
use std::cell::RefCell;
use bytes::{Bytes, BytesMut};
use std::ptr;
use std::sync::Arc;
use stenograph::{FileTransport, LoggerEngine, StdoutTransport, Transport};

thread_local! {
	/// 64 KB contiguous slab per caller thread; reused across hundreds of log calls
  static ARENA: RefCell<Bump> = RefCell::new(Bump::with_capacity(64 * 1024));
}

#[napi(object)]
pub struct TransportConfig {
	pub stdout: Option<bool>,
	pub file: Option<String>,
}

#[napi]
pub struct Stenograph {
	engine: Arc<LoggerEngine>,
	prefix: Option<Bytes>
}
#[napi]
impl Stenograph {
	#[napi(constructor)]
	pub fn new(config: TransportConfig) -> Result<Self> {
		let mut transports: Vec<Box<dyn Transport>> = Vec::new();

		if config.stdout.unwrap_or(true) {
			transports.push(Box::new(StdoutTransport::new()));
		}
		if let Some(path) = config.file {
			let ft = FileTransport::new(&path)
				.map_err(|e| Error::from_reason(format!("Failed to open log file: {e}")))?;
			transports.push(Box::new(ft));
		}

		Ok(Self {
			engine: Arc::new(LoggerEngine::new(transports)),
			prefix: None
		})
	}

	#[napi]
	pub fn log(&self, env: Env, level_weight: u8, msg: Unknown, meta: Option<Unknown>) {
		ARENA.with(|cell| {
			let mut bump = cell.borrow_mut();
			let msg_str = read_js_str_bump(env.raw(), msg.raw(), &bump);
			let wrapped = meta.map(|m| BumpJsValue {
				env: env.raw(),
				val: m.raw(),
				bump: &bump,
				depth: 0,
			});

			self.engine.log(
				level_weight,
				msg_str,
				wrapped.as_ref(),
				self.prefix.as_deref(),
			);
			bump.reset();
		});
	}

	#[napi]
	pub fn child(&self, env: Env, bindings: Unknown) -> Result<Self> {
		ARENA.with(|cell| {
			let mut bump = cell.borrow_mut();
			let wrapped = BumpJsValue {
				env: env.raw(),
				val: bindings.raw(),
				bump: &bump,
				depth: 0,
			};

			// Serialize `{...}` once, then strip outer `{` and `}` so it splices cleanly
			let mut encoded = serde_json::to_vec(&wrapped)
				.map_err(|e| Error::from_reason(e.to_string()))?;
			bump.reset();

			let inner = if encoded.len() >= 2 && encoded[0] == b'{' && encoded[encoded.len() - 1] == b'}' {
				encoded.pop();
				encoded.remove(0);
				Bytes::from(encoded)
			} else {
				Bytes::new()
			};

			// Combine with parent prefix if creating a child of a child
			let combined = match &self.prefix {
				Some(parent) if !parent.is_empty() && !inner.is_empty() => {
					let mut buf = BytesMut::with_capacity(parent.len() + 1 + inner.len());
					buf.extend_from_slice(parent);
					buf.extend_from_slice(b",");
					buf.extend_from_slice(&inner);
					buf.freeze()
				}
				Some(parent) if !parent.is_empty() => parent.clone(),
				_ => inner,
			};

			Ok(Self {
				engine: Arc::clone(&self.engine),
				prefix: Some(combined),
			})
		})
	}

	#[napi]
	pub fn flush(&self) {
		self.engine.flush();
	}
}

struct BumpJsValue<'a> {
	env: sys::napi_env,
	val: sys::napi_value,
	bump: &'a Bump,
	depth: u8,
}

impl<'a> Serialize for BumpJsValue<'a> {
	fn serialize<S: Serializer>(&self, serializer: S) -> std::result::Result<S::Ok, S::Error> {
		if self.depth > 16 {
			return serializer.serialize_str("[MaxDepth]");
		}

		let mut val_type = sys::ValueType::napi_undefined;
		unsafe { sys::napi_typeof(self.env, self.val, &mut val_type) };

		match val_type {
			sys::ValueType::napi_boolean => {
				let mut b = false;
				unsafe { sys::napi_get_value_bool(self.env, self.val, &mut b) };
				serializer.serialize_bool(b)
			}
			sys::ValueType::napi_number => {
				let mut n = 0.0;
				unsafe { sys::napi_get_value_double(self.env, self.val, &mut n) };
				if n.is_finite() {
					serializer.serialize_f64(n)
				} else {
					serializer.serialize_none()
				}
			}
			sys::ValueType::napi_string => {
				serializer.serialize_str(read_js_str_bump(self.env, self.val, self.bump))
			}
			sys::ValueType::napi_object => {
				let mut is_array = false;
				unsafe { sys::napi_is_array(self.env, self.val, &mut is_array) };

				if is_array {
					let mut len = 0;
					unsafe { sys::napi_get_array_length(self.env, self.val, &mut len) };
					let mut seq = serializer.serialize_seq(Some(len as usize))?;

					for i in 0..len {
						let mut elem = ptr::null_mut();
						unsafe { sys::napi_get_element(self.env, self.val, i, &mut elem) };
						seq.serialize_element(&BumpJsValue {
							env: self.env,
							val: elem,
							bump: self.bump,
							depth: self.depth + 1,
						})?;
					}
					seq.end()
				} else {
					let mut keys_arr = ptr::null_mut();
					unsafe { sys::napi_get_property_names(self.env, self.val, &mut keys_arr) };

					let mut len = 0;
					unsafe { sys::napi_get_array_length(self.env, keys_arr, &mut len) };
					let mut map = serializer.serialize_map(Some(len as usize))?;

					for i in 0..len {
						let mut key_val = ptr::null_mut();
						unsafe { sys::napi_get_element(self.env, keys_arr, i, &mut key_val) };
						let key_str = read_js_str_bump(self.env, key_val, self.bump);

						let mut prop_val = ptr::null_mut();
						unsafe { sys::napi_get_property(self.env, self.val, key_val, &mut prop_val) };

						let mut prop_type = sys::ValueType::napi_undefined;
						unsafe { sys::napi_typeof(self.env, prop_val, &mut prop_type) };
						if prop_type == sys::ValueType::napi_undefined
							|| prop_type == sys::ValueType::napi_function
						{
							continue;
						}

						map.serialize_entry(
							key_str,
							&BumpJsValue {
								env: self.env,
								val: prop_val,
								bump: self.bump,
								depth: self.depth + 1,
							},
						)?;
					}
					map.end()
				}
			}
			_ => serializer.serialize_none(),
		}
	}
}

#[inline]
fn read_js_str_bump(env: sys::napi_env, val: sys::napi_value, bump: &Bump) -> &str {
	let mut len = 0;
	unsafe { sys::napi_get_value_string_utf8(env, val, ptr::null_mut(), 0, &mut len) };

	let buf = bump.alloc_slice_fill_default(len + 1);
	let mut written = 0;
	unsafe {
		sys::napi_get_value_string_utf8(
			env,
			val,
			buf.as_mut_ptr() as *mut std::ffi::c_char,
			len + 1,
			&mut written,
		);
		std::str::from_utf8_unchecked(&buf[..written])
	}
}
