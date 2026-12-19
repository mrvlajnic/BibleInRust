//! WebAssembly bindings for the `bible` crate.
//!
//! On `wasm32` targets this crate exports a small JSON-over-linear-memory ABI:
//!
//! - `bible_alloc(len) -> ptr` reserves `len` bytes for a UTF-8 JSON request.
//! - `bible_call(ptr, len) -> packed` consumes that request and returns a
//!   packed `u64` containing the response pointer in the low 32 bits and the
//!   response length in the high 32 bits.
//! - `bible_free(ptr, len)` releases a response buffer.
//!
//! The friendly JavaScript wrapper lives in `wasm/` at the repository root.
//! The JSON protocol is implemented in `api` and works identically on native
//! targets, where it is covered by unit tests.

#![deny(unsafe_op_in_unsafe_fn)]

// On native targets only the unit tests call into the protocol module; on
// wasm32 the `abi` module uses it from the exported C ABI functions.
#[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
mod api;

#[cfg(target_arch = "wasm32")]
mod abi;
