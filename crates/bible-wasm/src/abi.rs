//! Raw WebAssembly ABI exports for the JSON-over-linear-memory protocol.
//!
//! The JavaScript wrapper must treat `bible_call` and `bible_free` as owning
//! allocations created by `bible_alloc` / `bible_call`.

use crate::api::call_json;

fn pack(ptr: *const u8, len: usize) -> u64 {
    let ptr_bits = ptr as usize as u32 as u64;
    ((len as u64) << 32) | ptr_bits
}

/// Allocates `len` bytes of wasm linear memory and returns their address.
///
/// The JavaScript wrapper writes a UTF-8 JSON request into the returned range
/// and then passes `(ptr, len)` to [`bible_call`], which takes ownership.
#[no_mangle]
pub extern "C" fn bible_alloc(len: usize) -> *mut u8 {
    let mut buffer: Vec<u8> = Vec::with_capacity(len);
    let ptr = buffer.as_mut_ptr();
    std::mem::forget(buffer);
    ptr
}

/// Consumes a UTF-8 JSON request and returns a packed response buffer.
///
/// The low 32 bits of the returned `u64` hold the response pointer; the high
/// 32 bits hold the response length in bytes. The caller must copy the
/// response and release it with [`bible_free`].
///
/// # Safety
///
/// `ptr` must either be null or have been returned by [`bible_alloc`] with
/// the same `len`, and the memory range must contain initialized bytes. The
/// caller must not use the allocation again after this call.
#[no_mangle]
pub unsafe extern "C" fn bible_call(ptr: *mut u8, len: usize) -> u64 {
    let input = if ptr.is_null() {
        String::new()
    } else if len == 0 {
        // SAFETY: the caller promises a zero-length allocation from
        // `bible_alloc(0)`, which still needs to be released.
        // Reconstructing an empty vector with the original capacity (0) is
        // valid; the pointer itself is not dereferenced.
        drop(unsafe { Vec::<u8>::from_raw_parts(ptr, 0, 0) });
        String::new()
    } else {
        // SAFETY: `ptr`/`len` came from `bible_alloc(len)` and holds `len`
        // initialized UTF-8 bytes written by the caller.
        let bytes = unsafe { Vec::from_raw_parts(ptr, len, len) };
        String::from_utf8_lossy(&bytes).into_owned()
    };

    let response = call_json(&input);
    let boxed: Box<[u8]> = response.into_bytes().into_boxed_slice();
    let response_len = boxed.len();
    let response_ptr = Box::into_raw(boxed) as *mut u8;
    pack(response_ptr, response_len)
}

/// Releases a response buffer previously returned by [`bible_call`].
///
/// # Safety
///
/// `ptr` and `len` must be exactly the pointer and length returned by
/// [`bible_call`], and the buffer must not have been freed before.
#[no_mangle]
pub unsafe extern "C" fn bible_free(ptr: *mut u8, len: usize) {
    if ptr.is_null() || len == 0 {
        return;
    }
    // SAFETY: `ptr`/`len` came from `Box<[u8]>::into_raw` (via `bible_call`),
    // so reconstructing the boxed slice with the same length is valid.
    let slice = std::ptr::slice_from_raw_parts_mut(ptr, len);
    drop(unsafe { Box::from_raw(slice) });
}
