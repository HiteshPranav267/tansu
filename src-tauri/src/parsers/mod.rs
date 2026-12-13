//! Parsers for engineering file formats. Rust does the heavy parsing; the
//! frontend only draws the result.

pub mod pcap;
mod pcap_decode;
pub mod spice_raw;
pub mod touchstone;
pub mod vcd;
