//! Port of test/extras.cpp
//! Prints how many notifications, store badges and media players Multi-bar can see. Counts only, changes nothing.
#![allow(non_snake_case)]
use mb::common::*;
use std::io::Write;
use windows::Win32::System::Com::{CoInitializeEx, COINIT_MULTITHREADED};
use windows::Win32::System::Threading::ExitProcess;
fn main() {
    unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); }
    let mut s = NotifyState::default();
    let mut badges = Vec::new();
    let ok = readNotifications(0, &mut s, &mut badges);
    let mut shown = 0;
    for b in &badges { shown += !b.1.empty() as i32; }
    println!("notifications readable {}, waiting {}, badges {} of {} shown", ok as i32, s.fresh, shown, badges.len());
    let mut m = Vec::new();
    let ok = readMedia(&mut m, &[]);
    print!("media readable {}, players {}", ok as i32, m.len());
    for p in &m { print!(" [playing {} previous {} toggle {} next {}]", p.playing as i32, p.previous as i32, p.toggle as i32, p.next as i32); }
    println!();
    let _ = std::io::stdout().flush();
    unsafe { ExitProcess(0) }
}
