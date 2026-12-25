#![windows_subsystem = "windows"]
use windows::Win32::Foundation::HINSTANCE;
use windows::Win32::System::{Environment::GetCommandLineW, LibraryLoader::GetModuleHandleW};
fn main() {
    unsafe {
        // wWinMain's third argument is the command line without the program's own name
        let mut p = GetCommandLineW().0 as *mut u16;
        let mut quoted = false;
        while *p != 0 && (quoted || *p > 32) { if *p == b'"' as u16 { quoted = !quoted; } p = p.add(1); }
        while *p != 0 && *p <= 32 { p = p.add(1); }
        let inst = HINSTANCE(GetModuleHandleW(None).unwrap_or_default().0);
        std::process::exit(mb::app::wWinMain(inst, windows::core::PWSTR(p)));
    }
}
