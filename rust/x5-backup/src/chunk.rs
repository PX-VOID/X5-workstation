//! Content-defined chunking (Gear hash) for delta-friendly storage.
//!
//! Average chunk ~64 KiB, min 16 KiB, max 256 KiB. Small edits only change
//! the chunks around the edit instead of rewriting the whole file.

use crate::sha256::Sha256;
use std::io::{self, Read};

const MIN_CHUNK: usize = 16 * 1024;
const MAX_CHUNK: usize = 256 * 1024;
const MASK: u64 = 0xffff; // average 64 KiB boundary

fn table() -> [u64; 256] {
    let mut t = [0u64; 256];
    let mut x = 0x9e3779b97f4a7c15u64;
    for i in 0..256 {
        x = x.wrapping_add(0x9e3779b97f4a7c15);
        let mut z = x;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d049bb133111eb);
        t[i] = z ^ (z >> 31);
    }
    t
}

/// Read all chunks from `reader`, invoking `on_chunk` with each chunk's bytes.
/// Returns total bytes read.
pub fn chunk_reader<R: Read, F: FnMut(&[u8]) -> io::Result<()>>(
    reader: &mut R,
    mut on_chunk: F,
) -> io::Result<u64> {
    let table = table();
    let mut chunk: Vec<u8> = Vec::with_capacity(MAX_CHUNK);
    let mut hash: u64 = 0;
    let mut total: u64 = 0;
    let mut inbuf = [0u8; 16 * 1024];

    loop {
        let n = reader.read(&mut inbuf)?;
        if n == 0 {
            if !chunk.is_empty() {
                on_chunk(&chunk)?;
                chunk.clear();
            }
            break;
        }
        total += n as u64;
        for &b in &inbuf[..n] {
            chunk.push(b);
            hash = (hash << 1).wrapping_add(table[b as usize]);
            let at_min = chunk.len() >= MIN_CHUNK;
            let boundary = at_min && (hash & MASK) == 0;
            if boundary || chunk.len() >= MAX_CHUNK {
                on_chunk(&chunk)?;
                chunk.clear();
                hash = 0;
            }
        }
    }
    Ok(total)
}

pub fn chunk_hash(data: &[u8]) -> String {
    let mut h = Sha256::new();
    h.update(data);
    crate::sha256::hex(&h.finish())
}
