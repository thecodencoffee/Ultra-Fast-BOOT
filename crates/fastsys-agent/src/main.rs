//! Guest-agent executable entry point.
//!
//! This binary currently exposes a health/version response for packaging
//! verification. Host command transport and application management are not
//! enabled until the guest vsock protocol is implemented.

use std::io::{self, Write};

fn main() -> io::Result<()> {
    let mut output = io::stdout().lock();
    output.write_all(b"fastsys-agent protocol=unavailable version=0.1.0\n")?;
    output.flush()
}
