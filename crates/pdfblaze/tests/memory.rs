//! The heap a render takes at its peak, counted by a global allocator. A long table: a guard
//! against layout changes that hold more of the document at once. The peak is 12.7 MiB; it was
//! 14.3 with the table cache kept through the passes after the page loop, 17.1 with the lists of
//! fragments left with room to spare, and 18.8 with both. Documents that take far more memory
//! than their size: the memory budget is to bound them. The fonts of a directory: read as they
//! are used.
#![allow(unsafe_code)] // ponytail: the counting allocator only; dhat stays out of the workspace

use std::alloc::{GlobalAlloc, Layout, System};
use std::fmt::Write as _;
use std::io::Write as _;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

use pdfblaze::{Date, Document, Engine, Error, Limits};

struct Counting;

static HELD: AtomicUsize = AtomicUsize::new(0);
static PEAK: AtomicUsize = AtomicUsize::new(0);

// SAFETY: every call goes to the system allocator unchanged; the counts only add and subtract.
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let held = HELD.fetch_add(layout.size(), Ordering::Relaxed) + layout.size();
        PEAK.fetch_max(held, Ordering::Relaxed);
        unsafe { System.alloc(layout) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        HELD.fetch_sub(layout.size(), Ordering::Relaxed);
        unsafe { System.dealloc(ptr, layout) }
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        if new_size > layout.size() {
            let held =
                HELD.fetch_add(new_size - layout.size(), Ordering::Relaxed) + (new_size - layout.size());
            PEAK.fetch_max(held, Ordering::Relaxed);
        } else {
            HELD.fetch_sub(layout.size() - new_size, Ordering::Relaxed);
        }
        unsafe { System.realloc(ptr, layout, new_size) }
    }
}

#[global_allocator]
static ALLOCATOR: Counting = Counting;

const MIB: usize = 1 << 20;

/// The tests count the heap of the process: one at a time.
static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());

fn fonts() -> &'static str {
    concat!(env!("CARGO_MANIFEST_DIR"), "/../../tests/fonts")
}

#[test]
fn a_long_collapsed_table_peaks_within_its_bound() {
    let _one = ONE_AT_A_TIME
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let mut html = String::from(
        "<style>body{font:10px Inter} table{border-collapse:collapse;width:100%}
         td,th{border:1px solid #ccc;padding:2px 4px}</style>
         <table><thead><tr><th>#</th><th>Item</th><th>Qty</th><th>Price</th><th>Total</th></tr></thead><tbody>",
    );
    for row in 0..600 {
        write!(
            html,
            "<tr><td>{row}</td><td>Line item number {row}, with a description</td>\
             <td>{}</td><td>12.50</td><td>{}.00</td></tr>",
            row % 7 + 1,
            (row % 7 + 1) * 12
        )
        .unwrap();
    }
    html.push_str("</tbody></table>");
    let mut engine = Engine::new();
    engine.add_font_dir(fonts()).unwrap();
    let document = Document::html(html).created(Date::from_unix(1_793_620_800));
    // The faces are parsed as they are first used: before the table.
    engine
        .render(&Document::html("<p style='font: 10px Inter'>x</p>"))
        .unwrap();
    let before = HELD.load(Ordering::Relaxed);
    PEAK.store(before, Ordering::Relaxed);
    let output = engine.render(&document).unwrap();
    let peak = PEAK.load(Ordering::Relaxed) - before;
    eprintln!(
        "{} pages, heap peak {:.1} MiB",
        output.pages,
        peak as f64 / MIB as f64
    );
    assert!(
        peak < 27 * MIB / 2,
        "heap peak {:.1} MiB",
        peak as f64 / MIB as f64
    );
}

/// A PNG of `width` × `height` pixels of one color, a few kilobytes however large.
fn png(width: u32, height: u32) -> Vec<u8> {
    fn chunk(out: &mut Vec<u8>, kind: &[u8; 4], data: &[u8]) {
        out.extend_from_slice(&(data.len() as u32).to_be_bytes());
        let start = out.len();
        out.extend_from_slice(kind);
        out.extend_from_slice(data);
        let mut crc = !0u32;
        for &byte in &out[start..] {
            crc ^= u32::from(byte);
            for _ in 0..8 {
                crc = if crc & 1 == 1 {
                    (crc >> 1) ^ 0xEDB8_8320
                } else {
                    crc >> 1
                };
            }
        }
        out.extend_from_slice(&(!crc).to_be_bytes());
    }
    let row = [vec![0], [0, 90, 200].repeat(width as usize)].concat();
    let mut encoder = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::best());
    for _ in 0..height {
        encoder.write_all(&row).expect("compressed");
    }
    let mut header = [width.to_be_bytes(), height.to_be_bytes()].concat();
    header.extend_from_slice(&[8, 2, 0, 0, 0]);
    let mut out = b"\x89PNG\r\n\x1a\n".to_vec();
    chunk(&mut out, b"IHDR", &header);
    chunk(&mut out, b"IDAT", &encoder.finish().expect("compressed"));
    chunk(&mut out, b"IEND", &[]);
    out
}

#[test]
fn documents_that_take_much_memory_stay_within_their_budget() {
    const BUDGET: usize = 24 * MIB;
    let _one = ONE_AT_A_TIME
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let names: Vec<String> = (0..700).map(|counter| format!("c{counter}")).collect();
    let counters = format!(
        "<style>p {{ counter-increment: {} }} p::before {{ content: {} }}</style>{}",
        names.join(" "),
        names
            .iter()
            .take(100)
            .map(|name| format!("counters({name}, '.')"))
            .collect::<Vec<_>>()
            .join(" "),
        "<p>x</p>".repeat(700)
    );
    let documents = [
        (
            "a long word",
            Document::html(format!("<p>{}</p>", "A".repeat(400_000))),
        ),
        (
            "a long line",
            Document::html(format!("<pre>{}</pre>", "A ".repeat(60_000))),
        ),
        ("long counter lists", Document::html(counters)),
        (
            "a large filtered image",
            Document::html("<img src='big.png' style='width: 50px; filter: blur(2px)'>")
                .resource("big.png", png(2500, 2500)),
        ),
    ];
    let mut engine = Engine::new();
    engine.add_font_dir(fonts()).unwrap();
    for (what, document) in documents {
        let document = document
            .limits(Limits::new().memory(Some(BUDGET as u64)))
            .created(Date::from_unix(1_793_620_800));
        let before = HELD.load(Ordering::Relaxed);
        PEAK.store(before, Ordering::Relaxed);
        let result = engine.render(&document);
        let peak = PEAK.load(Ordering::Relaxed) - before;
        let ended = matches!(result, Err(Error::MemoryBudget { .. }));
        eprintln!(
            "{what}: heap peak {:.1} MiB, ended: {ended}",
            peak as f64 / MIB as f64
        );
        assert!(ended || result.is_ok(), "{what}: {result:?}");
        assert!(
            peak < BUDGET * 5 / 4,
            "{what}: heap peak {:.1} MiB",
            peak as f64 / MIB as f64
        );
    }
}

#[test]
fn reads_the_fonts_of_a_directory_as_they_are_used() {
    let _one = ONE_AT_A_TIME
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let mut engine = Engine::new();
    let before = HELD.load(Ordering::Relaxed);
    assert_eq!(engine.add_font_dir(fonts()).unwrap(), 4);
    let held = HELD.load(Ordering::Relaxed) - before;
    // Four faces of 400 KB each, kept only once they are used.
    assert!(
        held < MIB / 8,
        "the faces hold {:.2} MiB",
        held as f64 / MIB as f64
    );
    let output = engine
        .render(&Document::html("<p style='font: bold 12px Inter'>Hallo</p>"))
        .unwrap();
    assert_eq!(output.pages, 1);
}
