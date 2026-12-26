macro_rules! eprintln {
    ($($arg:tt)*) => {{
        use std::io::Write as _;
        let _ = writeln!(std::io::stderr(), $($arg)*);
    }};
}

mod core;
mod dsperate;
mod ffi;
mod libretro;
mod link;
mod mock;
pub mod rtc;
mod rumble;
mod two_screens;

pub use core::{
    mask_for, AvInfo, ButtonMask, CoreError, RetroCore, TouchPoint, GBA_H, GBA_W, HUD_PRESS,
    MENU_PRESS, QUICK_MENU_PRESS,
};
pub use dsperate::{DsperateCore, DS_H, DS_W};
pub use ffi::{NETPACKET_BROADCAST, NETPACKET_RELIABLE};
pub use libretro::LibretroCore;
pub use link::{Link, LinkChannel, LoopbackLink};
pub use mock::MockCore;
pub use rumble::Rumble;
pub use two_screens::{unpack as two_screens, TwoScreens, View};
