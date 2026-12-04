//! Fetches one URL with ureq + rustls and prints its size: measures binary size and proxy use.

use std::io::Read;
use std::time::{Duration, Instant};

fn main() {
    let url = std::env::args().nth(1).expect("usage: fetch-ureq URL");
    let config = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(20)))
        .http_status_as_error(false)
        .build();
    let agent: ureq::Agent = config.into();
    let start = Instant::now();
    let mut response = agent.get(&url).call().expect("request");
    let status = response.status();
    let mut bytes = Vec::new();
    response.body_mut().as_reader().read_to_end(&mut bytes).expect("body");
    println!("{status} {} bytes in {:?}", bytes.len(), start.elapsed());
}
