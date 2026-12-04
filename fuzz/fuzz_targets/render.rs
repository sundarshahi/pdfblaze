//! Renders arbitrary markup: HTML, or XHTML when it starts with an XML declaration.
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
    pdfblaze_fuzz::render(&document);
});
