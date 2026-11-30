#![no_main]

libfuzzer_sys::fuzz_target!(|data: &[u8]| ceteris_fuzz::interventions(data));
