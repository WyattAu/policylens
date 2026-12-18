#![no_main]
//! Estate invariant: a parser either accepts or returns Err — never
//! panics, never aborts (THREAT-MODEL T1 / REQ-D-001). PolicyDoc JSON
//! arrives from untrusted sources (public scrape, external exports), so
//! the serde boundary is the fuzz surface.

use libfuzzer_sys::fuzz_target;
use policylens_core::PolicyDoc;

fuzz_target!(|data: &[u8]| {
    if let Ok(s) = std::str::from_utf8(data) {
        let _: Result<PolicyDoc, _> = serde_json::from_str(s);
    }
});
