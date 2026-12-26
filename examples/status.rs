//! Port of test/status.cpp
//! Prints what the network, sound and battery icons would show. Changes nothing.
#![allow(non_snake_case)]
use rb::common::*;
use std::io::Write;
use windows::Win32::System::Com::{CoInitializeEx, COINIT_MULTITHREADED};
use windows::Win32::System::Threading::ExitProcess;
fn main() {
    unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); }
    let q = readQuickStatus(0);
    print!("net {} internet {} bars {} volume {} muted {} battery {} charging {}\n{}\nglyphs", q.net as i32, q.internet as i32, q.bars, q.volume, q.muted as i32,
        q.battery, q.charging as i32, quickText(&q));
    for g in quickGlyphs(&q) { print!(" {:04x}/{:04x}", g.main, g.faint); }
    println!();
    let _ = std::io::stdout().flush();
    unsafe { ExitProcess(0) } // audio drivers can hold up a normal exit
}
