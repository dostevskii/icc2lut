#![no_main]
use libfuzzer_sys::fuzz_target;
use std::path::Path;

// 아무 바이트나 넣어도 멈추거나(panic) 무한 반복하지 않고 Ok 또는 Err로 끝나야 한다.
fuzz_target!(|data: &[u8]| {
    let _ = icc2lut::profile::MonitorProfile::from_bytes(data.to_vec(), Path::new("fuzz.icc"));
});
