//! Port of test/extras.cpp
//! Prints how many notifications, store badges and media players RustyBar can see. Counts only, changes nothing.
#![allow(non_snake_case)]
use rb::common::*;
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
    // The texts of a notification, and an icon with nothing in it
    for x in ["<toast launch='a'><visual><binding template='ToastGeneric'><text id=\"1\">Fish &amp; chips &#x142;</text><text/><text>two\n  lines</text><text placement='attribution'>via</text></binding></visual></toast>", "<toast/>"] {
        let utf16: Vec<u8> = x.encode_utf16().flat_map(|c| c.to_le_bytes()).collect();
        let line = |b: &[u8]| toastTexts(b).iter().map(|t| t.text()).collect::<Vec<_>>().join("|").replace('\u{142}', "l");
        println!("texts [{}] [{}]", line(x.as_bytes()), line(&utf16));
    }
    unsafe {
        let none = CreateIcon(None, 32, 32, 1, 1, [0xFFu8; 128].as_ptr(), [0u8; 128].as_ptr()).unwrap_or_default();
        let some = CreateIcon(None, 32, 32, 1, 1, [0u8; 128].as_ptr(), [0xF0u8; 128].as_ptr()).unwrap_or_default();
        println!("empty icon {}, real icon {}", iconToBitmap(none).is_some() as i32, iconToBitmap(some).is_some() as i32);
    }
    let mut m = Vec::new();
    let ok = readMedia(&mut m, &[]);
    print!("media readable {}, players {}", ok as i32, m.len());
    for p in &m { print!(" [playing {} previous {} toggle {} next {}]", p.playing as i32, p.previous as i32, p.toggle as i32, p.next as i32); }
    println!();
    let _ = std::io::stdout().flush();
    unsafe { ExitProcess(0) }
}
