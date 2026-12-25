//! The core of the Android app without a phone, for `scripts/phone-drive.mjs`:
//! a line with a method and its JSON comes in, a line with the answer, the error
//! and the change goes out. One that begins with "!" is news, see [`mobile::EAR`].

#[allow(dead_code)]
#[path = "../src/lib.rs"]
mod mobile;

use std::io::{stdin, stdout, BufRead, Write};

fn main() {
    let dir = std::env::args().nth(1).expect("a folder for the data");
    let _ = mobile::EAR.set(Box::new(|event, value| println!("!{event}\t{value}")));
    mobile::open(&dir, false, "Phone").expect("the database opens");
    for line in stdin().lock().lines().map_while(Result::ok) {
        let (method, params) = line.split_once(' ').expect("a method and its parameters");
        let answer = match mobile::call(method, params) {
            Ok((value, change)) => serde_json::json!([value, null, change]),
            Err(e) => serde_json::json!([null, e, null]),
        };
        println!("{answer}");
        stdout().flush().expect("somebody listens");
    }
}
