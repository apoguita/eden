//! The client's network status light in the world
//! (`eden_ui::game::net_status`), fed each frame with the session's ping (the
//! ping times), the last join's game server address and the frame rate. The
//! light's cell and the tip are re-read on the client's one-second tick (the net
//! status's frame timer, 1 s); the download icon each frame.
//!
//! The download feed is the Live session's background fill
//! (`eden_client::setup::download::background_feed`): with no archive the
//! icon shows while it fetches
//! and the tip carries its bytes. With an archive there is no downloader
//! and the icon never shows.

use std::time::Instant;

use eden_client::qol::net_status::{
    DownloadWatch, FrameRate, TIP_PERIOD_S, TipInputs, light, tip_lines,
};
use eden_ui::game::Tree;
use eden_ui::game::net_status::{NetStatus, NetStatusLight};

use super::super::WorldUi;

/// The light and its clocks.
#[derive(Debug, Default)]
pub struct NetStatusHost {
    light: Option<NetStatus>,
    watch: DownloadWatch,
    frames: FrameRate,
    /// Seconds since the last tick; `None` before the first (the client
    /// reads the ping at create).
    since_tick: Option<f32>,
    last: Option<Instant>,
}

impl WorldUi {
    /// One frame of the network status light: `ping` is the session's (current,
    /// average), `None` with no session (no light).
    pub fn qol_net_status_frame(&mut self, tree: &mut Tree, ping: Option<(u32, u32)>) {
        self.script_ping = ping;
        let address = self.hud.qol.server_host;
        self.hud.qol.net_status.frame(tree, ping, address);
    }
}

impl NetStatusHost {
    /// One window frame: [`Self::step`] by the time since the last.
    pub fn frame(
        &mut self,
        tree: &mut Tree,
        ping: Option<(u32, u32)>,
        address: Option<eden_client::qol::server_info::ServerHost>,
    ) {
        let now = Instant::now();
        let dt = self
            .last
            .replace(now)
            .map_or(0.0, |l| now.duration_since(l).as_secs_f32());
        let feed = eden_client::setup::download::background_feed();
        self.step(tree, dt, ping, feed, address);
    }

    /// `dt` seconds on: count the frame, follow the download `feed`, and on
    /// the tick (or a download change) re-read the light and the tip.
    pub fn step(
        &mut self,
        tree: &mut Tree,
        dt: f32,
        ping: Option<(u32, u32)>,
        feed: Option<eden_client::qol::net_status::DownloadFeed>,
        address: Option<eden_client::qol::server_info::ServerHost>,
    ) {
        self.frames.frame(dt);
        let moved = self.watch.advance(dt, feed);
        let since = self.since_tick.map_or(TIP_PERIOD_S, |s| s + dt);
        let tick = since >= TIP_PERIOD_S;
        self.since_tick = Some(if tick { 0.0 } else { since });
        // A pregame screen switch rebuilds the tree: open again (and read
        // at once, as the client's create does).
        let gone = self
            .light
            .as_ref()
            .is_some_and(|l| tree.control_mut::<NetStatusLight>(l.frame).is_none());
        if gone {
            self.light = None;
        }
        let fresh = self.light.is_none();
        let root = tree.root();
        let open = self
            .light
            .get_or_insert_with(|| NetStatus::open(tree, root));
        above_created_before(tree, open.frame);
        if !(tick || moved || fresh) {
            return;
        }
        let (current, average) = ping.unwrap_or_default();
        let tip = tip_lines(TipInputs {
            frame_rate: self.frames.rate(),
            ping: (current, average),
            address,
            download_bytes: self.watch.bytes(),
        });
        open.set(tree, light(current, average), self.watch.shown(), tip);
    }

    /// The light's frame (a probe for tests).
    #[cfg(test)]
    pub fn light_frame(&self) -> Option<eden_ui::game::FrameId> {
        self.light.as_ref().map(|l| l.frame)
    }
}

/// The game view's children created before the light that overlap it:
/// `WeaponBar`. Its default rect covers the light's lower 12 units.
const CREATED_BEFORE: [u32; 1] = [0x7f];

/// The light stays linked above the frames the client creates before
/// it (siblings hit topmost first, in link order). Eden opens the weapon bar
/// when the sets are known, after the light: the light is raised over it.
fn above_created_before(tree: &mut Tree, light: eden_ui::game::FrameId) {
    let root = tree.root();
    let at = |tree: &Tree, f| tree.children(root).iter().position(|&c| c == f);
    let Some(mine) = at(tree, light) else {
        return;
    };
    let under = CREATED_BEFORE
        .iter()
        .filter_map(|&code| tree.child(root, code))
        .filter_map(|f| at(tree, f))
        .any(|other| other > mine);
    if under {
        tree.raise_top_level(light);
    }
}

/// The `hud_qol_net_status` shot page: the light orange (an invented 312 ms,
/// average 280) with the download icon up (an invented 3.6 MB) and its tip
/// hovered (an invented 60 FPS, a TEST-NET-1 address); beside it, for the
/// colours only, a green (120 ms), an orange (312 ms) and a red (900 ms) light
/// 24, 48 and 72 units to its left. Returns the frames, the hovered one first.
pub fn shot_open(tree: &mut Tree) -> Vec<NetStatus> {
    use eden_client::qol::net_status::Light;
    use eden_ui::game::{FrameSpec, GameInput};
    const STEP: f32 = 24.0;
    let root = tree.root();
    let main = NetStatus::open(tree, root);
    let tip = tip_lines(TipInputs {
        frame_rate: 60,
        ping: (312, 280),
        address: Some(eden_client::qol::server_info::ServerHost([192, 0, 2, 10])),
        download_bytes: 3_686_400,
    });
    main.set(tree, light(312, 280), true, tip);
    let mut out = Vec::new();
    let at = tree.rect(main.frame).unwrap_or_default();
    for (k, (current, want)) in [(120, Light::Good), (312, Light::Slow), (900, Light::Bad)]
        .into_iter()
        .enumerate()
    {
        #[allow(clippy::cast_precision_loss, reason = "two lights")]
        let x = at.x - STEP * k.saturating_add(1) as f32;
        let rect = eden_ui::game::Rect::new(x, at.y, at.w, at.h);
        let frame = tree.add(
            root,
            FrameSpec::new(rect, Box::new(NetStatusLight::default())),
        );
        let other = NetStatus { frame };
        other.set(tree, light(current, current), false, Vec::new());
        debug_assert_eq!(light(current, current), Some(want));
        out.push(other);
    }
    let k = tree.scale().px_per_unit;
    let _ = tree.input(GameInput::PointerMoved([
        (at.x + at.w / 2.0) * k,
        (at.y + at.h / 2.0) * k,
    ]));
    out.insert(0, main);
    out
}

#[cfg(test)]
mod tests {
    use eden_client::qol::net_status::{Light, TipLine, text};
    use eden_client::qol::server_info::ServerHost;
    use eden_client::ui_strings::StringKey;
    use eden_ui::game::net_status::NetStatusLight;
    use eden_ui::game::{FaceHeights, ScaleInputs, Tree, UiScale, UiScaleLevel};

    use super::NetStatusHost;
    use crate::world_ui::test_support::stepped_1280x800 as tree;

    /// The light opens with the world UI's first frame and is re-read on
    /// the one-second tick: the cell by the current ping, the tip with the
    /// frame rate, the ping and the join's address; between ticks nothing
    /// changes. Fails when the tick is ignored (re-read every frame).
    #[test]
    fn the_light_follows_the_ping_on_the_one_second_tick() {
        let mut tree = tree();
        let mut host = NetStatusHost::default();
        let host_ip = ServerHost([192, 0, 2, 10]);
        host.step(&mut tree, 0.0, Some((120, 130)), None, Some(host_ip));
        let frame = host.light_frame().expect("opened");
        let read = |tree: &mut Tree| {
            let c = tree
                .control_mut::<NetStatusLight>(frame)
                .expect("the light");
            (c.light(), c.tip().to_vec())
        };
        let (cell, tip) = read(&mut tree);
        assert_eq!(cell, Some(Light::Good));
        assert!(tip.contains(&TipLine::Address(host_ip)), "{tip:?}");
        assert!(
            tip.contains(&TipLine::Key(
                StringKey::numbered(text::PING, &[120, 130]).expect("a key")
            )),
            "{tip:?}"
        );
        host.step(&mut tree, 0.5, Some((800, 300)), None, Some(host_ip));
        assert_eq!(read(&mut tree).0, Some(Light::Good), "between ticks");
        host.step(&mut tree, 0.5, Some((800, 300)), None, Some(host_ip));
        assert_eq!(read(&mut tree).0, Some(Light::Bad), "on the tick");
        host.step(&mut tree, 1.0, None, None, None);
        let (cell, tip) = read(&mut tree);
        assert_eq!(cell, None, "no session: no light");
        assert_eq!(tip.len(), 1, "the frame rate alone: {tip:?}");
    }

    /// The Live session's background fill reaches
    /// the light: the icon shows once the fill runs, the tip carries the
    /// bytes since it began (kilobytes, then megabytes), and the icon goes 3 s
    /// after the fill stops. Fails when the feed is not passed on.
    #[test]
    fn the_background_download_shows_its_icon_and_bytes() {
        use eden_client::qol::net_status::DownloadFeed;
        let mut tree = tree();
        let mut host = NetStatusHost::default();
        let feed = |outstanding, bytes| Some(DownloadFeed { outstanding, bytes });
        let ping = Some((120, 130));
        host.step(&mut tree, 0.0, ping, feed(true, 1_000), None);
        let frame = host.light_frame().expect("opened");
        let read = |tree: &mut Tree| {
            let c = tree
                .control_mut::<NetStatusLight>(frame)
                .expect("the light");
            (c.download_shown(), c.tip().last().copied())
        };
        assert!(read(&mut tree).0, "the fill runs: the icon shows");
        host.step(&mut tree, 0.1, ping, feed(true, 1_000 + 512_000), None);
        let kb = |n| TipLine::Key(StringKey::numbered(text::KILOBYTES, &[n]).expect("a key"));
        assert_eq!(read(&mut tree), (true, Some(kb(500))));
        host.step(&mut tree, 0.1, ping, feed(true, 1_000 + 3_686_400), None);
        let mb = TipLine::Key(StringKey::numbered(text::MEGABYTES, &[3, 6]).expect("a key"));
        assert_eq!(read(&mut tree), (true, Some(mb)));
        host.step(&mut tree, 2.0, ping, feed(false, 1_000 + 3_686_400), None);
        assert!(read(&mut tree).0, "within 3 s of the last byte");
        host.step(&mut tree, 1.5, ping, feed(false, 1_000 + 3_686_400), None);
        assert!(!read(&mut tree).0, "3 s after the fill stopped");
    }

    /// The weapon bar, opened after the light (when the sets are
    /// known), covers the light's lower 12 units; the client creates the bar
    /// first, so the light is hovered at each of its corners and one unit
    /// outside it is not, at every interface size. Fails when the light is not
    /// re-linked above the bar.
    #[test]
    fn the_light_is_hovered_over_the_weapon_bar_at_every_size() {
        use eden_ui::game::GameInput;
        use eden_ui::game::weapon_bar::WeaponBarWindow;
        let heights = FaceHeights {
            per_step: vec![12, 14, 16, 22, 26],
            base: 12,
        };
        for level in UiScaleLevel::ALL {
            for device in [[1280, 800], [2560, 1440]] {
                let mut tree =
                    Tree::new(UiScale::new(ScaleInputs::desktop(level), &heights, device));
                let mut host = NetStatusHost::default();
                host.step(&mut tree, 0.0, Some((120, 130)), None, None);
                let light = host.light_frame().expect("opened");
                let _bar = WeaponBarWindow::open(&mut tree);
                host.step(&mut tree, 0.1, Some((120, 130)), None, None);
                let r = tree.rect(light).expect("placed");
                let k = tree.scale().px_per_unit;
                let at = format!("{level:?} {device:?}");
                let inset = 0.25;
                for p in [
                    [r.x + inset, r.y + inset],
                    [r.x + r.w - inset, r.y + inset],
                    [r.x + inset, r.y + r.h - inset],
                    [r.x + r.w - inset, r.y + r.h - inset],
                ] {
                    let _ = tree.input(GameInput::PointerMoved([p[0] * k, p[1] * k]));
                    assert_eq!(tree.hovered(), Some(light), "{at}: {p:?}");
                }
                let mid = [r.x + r.w / 2.0, r.y + r.h / 2.0];
                for p in [
                    [r.x - 1.0, mid[1]],
                    [r.x + r.w + 1.0, mid[1]],
                    [mid[0], r.y - 1.0],
                    [mid[0], r.y + r.h + 1.0],
                ] {
                    let _ = tree.input(GameInput::PointerMoved([p[0] * k, p[1] * k]));
                    assert_ne!(tree.hovered(), Some(light), "{at}: {p:?} outside");
                }
            }
        }
    }
}
