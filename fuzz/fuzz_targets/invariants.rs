//! Renders arbitrary markup as `render` does, twice, and checks what holds for the layout of
//! every document (crates/pdfblaze-invariants): finite numbers, no negative sizes, no placeholders
//! left, a consistent page count and reported layout, and the same output both times. A target
//! of its own, as rendering twice halves the speed of `render`.
#![no_main]

use pdfblaze::Document;
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    let markup = pdfblaze_fuzz::text(data).into_owned();
    let document = if markup.starts_with("<?xml") {
        Document::xhtml(markup)
    } else {
        Document::html(markup)
    };
    pdfblaze_fuzz::check(&document);
});
