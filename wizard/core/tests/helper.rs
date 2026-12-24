//! The real helper program, started without administrator rights and for a drive that does not exist.
#![cfg(target_os = "linux")]
use sha2::{Digest, Sha256};
use std::io::{Read, Write};
use std::os::{fd::OwnedFd, unix::net::UnixStream};
use std::process::{Command, Stdio};

fn talk(word: &str) -> (String, Option<i32>) {
    let (mut mine, theirs) = UnixStream::pair().unwrap(); let sum = wizard_core::hex(&Sha256::digest("right"));
    let mut p = Command::new(env!("CARGO_BIN_EXE_ddayos-stick")).args(["--helper", "erase-whole-stick", "/dev/sdzz", "serial=1=20", "bytes=512", "stdin", &sum]).stdin(Stdio::from(OwnedFd::from(theirs))).spawn().unwrap();
    writeln!(mine, "{{\"word\":\"{word}\"}}").unwrap(); let mut all = String::new(); mine.read_to_string(&mut all).unwrap(); (all, p.wait().unwrap().code())
}
#[test]
fn it_answers_only_its_window() {
    let (said, code) = talk("wrong"); assert_eq!((said.as_str(), code), ("{\"helper\":2}\n", Some(5)));
    let (said, code) = talk("right"); let l: Vec<&str> = said.lines().collect(); assert_eq!((l.len(), l[0], code), (2, "{\"helper\":2}", Some(4))); assert!(l[1].starts_with("{\"error\":"), "{said}");
}
