//! ui.h: the window with the settings and the designer (designer.cpp): what its pages are made of. A page is a function that draws from y down,
//! inside r, and returns how high it is. It runs once for the input and for every picture, so "if button(...)" is all there is to a button.
pub use crate::common::*;
pub use crate::settings::*;

#[derive(Clone)]
pub struct Input { pub p: POINT, pub down: bool, pub pressed: bool, pub released: bool, pub right: bool, pub wheel: i32, pub key: i32, pub ctrl: bool, pub shift: bool, pub chars: WString } // ctrl, shift: down with that key
impl Input { pub const fn new() -> Self { Input { p: pt(-1, -1), down: false, pressed: false, released: false, right: false, wheel: 0, key: 0, ctrl: false, shift: false, chars: WString::new() } } }
impl Default for Input { fn default() -> Self { Self::new() } }
#[derive(Clone, Copy)]
pub struct Look { pub bg: Color, pub side: Color, pub card: Color, pub cardHot: Color, pub line: Color, pub text: Color, pub dim: Color, pub accent: Color, pub onAccent: Color, pub field: Color, pub light: bool }
impl Look { pub const fn new() -> Self { const B: Color = Color(0xFF000000); Look { bg: B, side: B, card: B, cardHot: B, line: B, text: B, dim: B, accent: B, onAccent: B, field: B, light: false } } }
#[derive(Clone, Default)] pub struct Monitor { pub id: WString, pub label: WString, pub h: HMONITOR, pub rc: RECT, pub dpi: u32 }
// The sections of the window
#[derive(Clone, Copy, PartialEq, Eq, Debug)] pub enum Section { Home, Monitors, Apps, Behaviour, Designer, General }
