//! The heap a long table takes at its peak, counted by a global allocator: a guard against layout
//! changes that hold more of the document at once. The peak is 12.7 MiB; it was 14.3 with the
//! table cache kept through the passes after the page loop, 17.1 with the lists of fragments
//! left with room to spare, and 18.8 with both.
#![allow(unsafe_code)] // ponytail: the counting allocator only; dhat stays out of the workspace

use std::alloc::{GlobalAlloc, Layout, System};
use std::fmt::Write as _;
use std::sync::atomic::{AtomicUsize, Ordering};

use pdfblaze::{Date, Document, Engine};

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

#[test]
fn a_long_collapsed_table_peaks_within_its_bound() {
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
    engine
        .add_font_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/../../tests/fonts"))
        .unwrap();
    let document = Document::html(html).created(Date::from_unix(1_793_620_800));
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
