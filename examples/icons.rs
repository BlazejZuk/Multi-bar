//! Port of test/icons.cpp
//! Saves what the icon code produces, plain and scaled, to look at.
#![allow(non_snake_case, non_upper_case_globals)]
use mb::common::*;
use windows::Win32::System::Com::CoInitialize;
const InterpolationModeBilinear: i32 = 3; // gdip.rs has only what the program uses
fn main() {
    unsafe { let _ = CoInitialize(None); }
    gdip::startup();
    let png = GUID::from_values(0x557cf406, 0x1a04, 0x11d3, [0x9a, 0x73, 0, 0, 0xf8, 0x1e, 0xf3, 0x2e]);
    let mut a = App::default();
    a.target = w("C:\\windows\\system32\\notepad.exe");
    let b = appIcon(&a, 32);
    println!("{:016X}", b.as_ref().map_or(0, |b| Arc::as_ptr(b) as usize));
    let Some(b) = b else { std::process::exit(1) };
    b.Save(&w("icon_raw.png"), &png);
    let out = Bitmap::new(200, 60, PixelFormat32bppRGB);
    let g = Graphics::fromImage(&out);
    g.Clear(Color::rgb(90, 90, 90));
    let mut x = 5;
    for m in [InterpolationModeHighQualityBicubic, InterpolationModeHighQualityBilinear, InterpolationModeBilinear, InterpolationModeNearestNeighbor] {
        g.SetInterpolationMode(m);
        g.DrawImageF(&b, RectF::new(x, 10, 24, 24));
        x += 48;
    }
    out.Save(&w("icon_out.png"), &png);
}
