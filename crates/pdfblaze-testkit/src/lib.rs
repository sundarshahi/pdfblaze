//! Conformance tests for Pdfblaze: the reftests of web-platform-tests rendered by Pdfblaze on both
//! sides ([`wpt`]), and the corpus against Chrome ([`corpus`]). `tools/wpt/run.sh` and
//! `tools/chrome-corpus.sh` run them through the binary `pdfblaze-conformance`.

#![forbid(unsafe_code)]

pub mod corpus;
pub mod process;
pub mod raster;
pub mod wpt;
