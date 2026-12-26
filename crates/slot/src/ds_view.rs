use slot_gfx::{Compositor, Draw, TexId, DS_SCREEN_H, DS_SCREEN_W};

use crate::frames::FrameRef;
use crate::session::Session;

#[derive(Default)]
pub struct DsView {
    still: Option<TexId>,
    rgba: Vec<u8>,
    last: Vec<u8>,
    top: bool,
    companion: Companion,
}

#[derive(Default)]
struct Companion {
    frame: Vec<u8>,
    still: Option<TexId>,
    stale: bool,
}

pub fn playing(session: &Session) -> bool {
    #[cfg(feature = "nds")]
    {
        let app = session.app();
        matches!(app.phase(), crate::app::Phase::Playing { .. })
            && app.playing_platform() == slot_store::Platform::Nds
            && session.emu().is_some()
    }
    #[cfg(not(feature = "nds"))]
    {
        let _ = session;
        false
    }
}

pub fn seated(session: &Session) -> bool {
    #[cfg(feature = "nds")]
    {
        session
            .app()
            .seated_cart()
            .is_some_and(|c| c.platform == slot_store::Platform::Nds)
    }
    #[cfg(not(feature = "nds"))]
    {
        let _ = session;
        false
    }
}

fn frame(session: &Session) -> Option<FrameRef> {
    let frame = session.frame().filter(|_| playing(session))?;
    (frame.len() >= (DS_SCREEN_W * DS_SCREEN_H * 2 * 4) as usize).then_some(frame)
}

pub fn direct(session: &Session) -> bool {
    let app = session.app();
    playing(session) && !app.game_menu_open() && app.in_game_menu().is_none()
}

impl DsView {
    pub fn keep_companion(&mut self, session: &Session, frame: &[u8]) -> Option<(u32, u32)> {
        if !session.app().pokedaisy_seated() {
            return None;
        }
        let two = slot_retro::two_screens(frame)?;
        self.companion.frame.clear();
        self.companion.frame.extend_from_slice(frame);
        self.companion.stale = true;
        Some((two.game.w, two.game.h))
    }

    pub fn drop_companion(&mut self) {
        self.companion.frame.clear();
    }

    pub fn companion(&self) -> Option<slot_retro::View<'_>> {
        slot_retro::two_screens(&self.companion.frame)
            .map(|two| two.companion)
            .filter(|v| v.w > 0 && v.h > 0)
    }

    fn swap_companion(&mut self, draws: &mut [Draw], compositor: &mut Compositor) -> bool {
        let Some(two) = slot_retro::two_screens(&self.companion.frame) else {
            return false;
        };
        if std::mem::take(&mut self.companion.stale) || self.companion.still.is_none() {
            let game = two.game;
            self.rgba.clear();
            self.rgba.reserve(game.px.len());
            for px in game.px.chunks_exact(4) {
                self.rgba.extend_from_slice(&[px[2], px[1], px[0], 0xff]);
            }
            match self.companion.still {
                Some(id) => compositor.update_texture(id, game.w, game.h, &self.rgba),
                None => {
                    self.companion.still =
                        Some(compositor.create_texture_nearest(game.w, game.h, &self.rgba));
                }
            }
        }
        if let Some(tex) = self.companion.still {
            show(draws, tex);
        }
        true
    }

    pub fn swap_game(
        &mut self,
        draws: &mut [Draw],
        session: &Session,
        compositor: &mut Compositor,
        screen: crate::screen::Screen,
    ) {
        if session.app().own_picture() && self.swap_companion(draws, compositor) {
            self.last.clear();
            return;
        }
        if !seated(session) {
            self.last.clear();
            return;
        }
        let top = screen == crate::screen::Screen::Top;
        if let Some(frame) = frame(session) {
            self.last.clear();
            self.last.extend_from_slice(&frame);
            self.top = top;
            self.still = Some(self.take(top, self.still, compositor));
        } else if top != self.top && !self.last.is_empty() {
            self.top = top;
            self.still = Some(self.take(top, self.still, compositor));
        }
        let Some(tex) = self.still else {
            return;
        };
        show(draws, tex);
    }

    pub fn showing_top(&self) -> bool {
        self.top
    }

    pub fn last_frame(&self) -> Option<&[u8]> {
        (!self.last.is_empty()).then_some(&self.last[..])
    }

    fn take(&mut self, top: bool, into: Option<TexId>, compositor: &mut Compositor) -> TexId {
        let n = (DS_SCREEN_W * DS_SCREEN_H) as usize;
        let from = if top { 0 } else { n * 4 };
        self.rgba.clear();
        self.rgba.reserve(n * 4);
        for px in self.last[from..from + n * 4].chunks_exact(4) {
            self.rgba.extend_from_slice(&[px[2], px[1], px[0], 0xff]);
        }
        match into {
            Some(id) => {
                compositor.update_texture(id, DS_SCREEN_W, DS_SCREEN_H, &self.rgba);
                id
            }
            None => compositor.create_texture_nearest(DS_SCREEN_W, DS_SCREEN_H, &self.rgba),
        }
    }
}

fn show(draws: &mut [Draw], tex: TexId) {
    for d in draws.iter_mut() {
        if matches!(d, Draw::Game) {
            *d = Draw::Shot { tex };
        }
    }
}

pub fn set_touch(session: &Session, at: Option<slot_retro::TouchPoint>) {
    let app = session.app();
    if app.companion_seated() {
        let shown = app.bottom_source() == crate::app::BottomSource::Companion;
        if let Some(emu) = session.emu() {
            emu.set_touch(at.filter(|_| shown));
        }
        return;
    }
    if app.pokedaisy_seated() {
        let shown = matches!(app.phase(), crate::app::Phase::Playing { .. })
            && !app.game_menu_open()
            && app.in_game_menu().is_none();
        if let Some(emu) = session.emu() {
            emu.set_touch(at.filter(|_| shown));
        }
        return;
    }
    if let Some(emu) = session.emu().filter(|_| playing(session)) {
        emu.set_touch(at);
    }
}
