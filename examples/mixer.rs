//! Port of test/mixer.cpp
//! What the panel for sound would show, without names, and whether choosing speakers works: it chooses the
//! ones that are in use already, so nothing changes. mixer.rs is compiled in here once more, so that its log lines come out on the screen.
#![allow(non_snake_case, non_upper_case_globals, dead_code, unused, unexpected_cfgs)]
#[path = "../src/mixer.rs"] mod mixer;
mod common {
    pub use rb::common::*;
    macro_rules! logf { ($($t:tt)*) => { println!($($t)*) } }
    pub(crate) use logf;
}
use common::*;
use mixer::readSound;
use std::io::Write;
use windows::Win32::System::Com::{CoInitializeEx, COINIT_MULTITHREADED};
use windows::Win32::System::SystemInformation::GetTickCount64;
use windows::Win32::System::Threading::ExitProcess;
fn main() {
    unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); }
    let mut s = SoundState::default();
    let t = unsafe { GetTickCount64() };
    let ok = readSound(&mut s, &[]);
    println!("read {} in {} ms: volume {}, muted {}, {} apps, {} speakers", ok as i32, unsafe { GetTickCount64() } - t, s.volume, s.muted as i32, s.apps.len(), s.outs.len());
    for a in &s.apps { println!("app: volume {}, muted {}, playing {}", a.volume, a.muted as i32, a.active as i32); }
    for o in &s.outs { println!("speakers: in use {}, name of {} letters", o.on as i32, o.name.size()); }
    for o in s.outs.clone() { if o.on { println!("choosing the same again: {}", if readSound(&mut s, &[SoundOrder { what: SoundWhat::Output, target: o.id.clone(), value: 0 }]) { "done" } else { "no" }); } }
    let _ = std::io::stdout().flush();
    unsafe { ExitProcess(0) }
}
