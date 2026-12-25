//! The effects compositor: GPU effects from `rune-fx` drawn inside Rune's own frame.
//!
//! A view places an *effect slot* (`rune::effect(mark)`), an element that draws nothing but
//! keeps its place, rect and clip in the paint order. Each frame this compositor turns every
//! slot into one `rune-fx` layer and paints it exactly there, so a glow sits under the text
//! that follows it and inside whatever clips or fades the slot. The slot's mark says which
//! effect; its four `effect_data` floats carry the effect's live numbers (a colour, an
//! intensity, a start time).
//!
//! Views only emit slots for what the theme turns on (a grain or gradient background, plastic
//! keycaps, sparks on a personal best). With no slots on screen
//! this is Rune's default pass and nothing animates, so the app still draws nothing at rest.
//! Backgrounds are drawn still: nothing behind the text moves while you read it.

use rune::compose::{Compositor, DeviceKey, Frame};
use rune::render::{EffectPhase, EffectSite, KIND_EFFECT};
use rune::{Color, El};
use rune_fx::{
    Fx, FxFrame, FxLayer, FxOptions, FxRenderer, FxSlot, GrainParams, MeshGradientParams, PlasticParams, Rgb, Shape, SparkleParams, Stops,
};

use crate::state::State;

/// A one-shot burst of sparkles around the slot: `[r, g, b, start time]`.
pub const SPARKLES: u32 = 3;
/// Film grain over the slot: `[amount, 0, 0, 0]`.
pub const GRAIN: u32 = 4;
/// A moulded plastic surface filling the slot: `[r, g, b, roughness]`.
pub const PLASTIC: u32 = 6;
/// A mesh gradient in the theme's colours filling the slot.
pub const MESH: u32 = 8;

fn slot(mark: u32, color: Color, last: f32) -> El {
    rune::effect(mark).effect_data([color.r, color.g, color.b, last]).inert()
}

/// A sparkle-burst slot that started at `t0` on the frame clock.
pub fn sparkles(color: Color, t0: f64) -> El {
    slot(SPARKLES, color, t0 as f32).effect_bleed(60.0)
}

/// A grain slot.
pub fn grain(amount: f32) -> El {
    rune::effect(GRAIN).effect_data([amount, 0.0, 0.0, 0.0]).inert()
}

/// A plastic keycap surface in `color`: glossy at low `roughness`, matte near 1.
pub fn plastic(color: Color, roughness: f32) -> El {
    slot(PLASTIC, color, roughness)
}

/// A mesh-gradient background slot.
pub fn mesh() -> El {
    rune::effect(MESH).effect_data([0.0; 4]).inert()
}

/// The slot's layer, or `None` for a mark this build doesn't know or an effect that would
/// draw nothing.
fn layer(mark: u32, d: [f32; 4], shape: Shape, cx: &Scene) -> Option<FxLayer> {
    // Rune's colours and rune-fx's are both linear-light RGB.
    let color = Rgb([d[0], d[1], d[2]]);
    let fx = match mark {
        SPARKLES => {
            Fx::sparkles(SparkleParams { color, count: 18, size: 6.0, margin: 46.0, life: 1.1, burst: Some(d[3]), ..Default::default() })
        }
        // Backgrounds are drawn at one fixed moment, so they never move.
        GRAIN if d[0] > 0.0 => return Some(Fx::grain(GrainParams { amount: d[0], fps: 12.0, ..Default::default() }).on(shape).at(0.0)),
        MESH => {
            let mix = |to: Rgb, k: f32| Rgb(std::array::from_fn(|i| cx.bg.0[i] + (to.0[i] - cx.bg.0[i]) * k));
            // Quiet on purpose: the text on top must stay as readable as on a flat page.
            let colors = Stops::new(&[cx.bg, mix(cx.accent, 0.13), mix(cx.text, 0.035), cx.bg, mix(cx.accent, 0.07)]);
            let params = MeshGradientParams { colors, speed: 0.22, drift: 0.10, ..MeshGradientParams::dusk() };
            return Some(Fx::fill(params).on(shape).at(0.0));
        }
        PLASTIC => Fx::fill(PlasticParams { color, roughness: d[3], dome: 0.35, bevel: 5.0, angle: -0.6 }),
        _ => return None,
    };
    Some(fx.on(shape).at(cx.t))
}

/// What a layer needs from the frame besides its own slot.
struct Scene {
    /// The frame clock.
    t: f32,
    bg: Rgb,
    text: Rgb,
    accent: Rgb,
}

struct Cache {
    device_key: DeviceKey,
    format: rune::wgpu::TextureFormat,
    fx: FxRenderer,
}

/// The compositor. One per window; it owns the `rune-fx` renderer for that window's device.
#[derive(Default)]
pub struct Gfx {
    cache: Option<Cache>,
    /// Whether the last frame drew an effect that moves on its own, so frames must keep coming.
    moving: bool,
    /// When the last frame with effects was drawn, and how the pace has been since.
    last_frame: Option<rune::time::Instant>,
    budget: crate::fx::FrameBudget,
}

impl Compositor<State> for Gfx {
    fn animating(&self) -> bool {
        self.moving
    }

    fn release_gpu(&mut self) {
        self.cache = None;
    }

    fn render(&mut self, f: &mut Frame<'_, State>) {
        let (device, queue, size) = (f.device, f.queue, f.size);
        let t = f.rt.t as f32;
        let theme = f.rt.state.shown_theme();
        let rgb = |c: Color| Rgb([c.r, c.g, c.b]);
        let cx = Scene { t, bg: rgb(theme.bg), text: rgb(theme.text), accent: rgb(theme.accent) };

        let mut at: Vec<u32> = Vec::new();
        let mut layers: Vec<FxLayer> = Vec::new();
        let mut slots: Vec<FxSlot> = Vec::new();
        let mut moving = false;
        for (n, i) in f.rt.instances.iter().enumerate() {
            if i.params[1] != KIND_EFFECT {
                continue;
            }
            let mark = i.effect_mark().unwrap_or(0);
            let k = i.params[3];
            let [x, y, w, h] = i.rect.map(|v| v / k);
            let radius = i.radii.iter().fold(0.0f32, |a, v| a.max(v.abs())) / k;
            let Some(layer) = layer(mark, i.uv, Shape::rounded(x, y, w, h, radius), &cx) else { continue };
            moving |= layer.is_animating();
            at.push(n as u32);
            layers.push(layer);
            slots.push(FxSlot::default().scale(k).clip(i.clip, i.fade));
        }
        self.moving = moving;

        let clear = f.rt.clear_color();
        f.ui.prepare(device, queue, &mut f.rt.text.atlas, &f.rt.instances, size);
        if layers.is_empty() {
            self.last_frame = None;
            // Nothing to composite: the same pass Rune draws without a compositor, and no
            // rune-fx renderer is built until an effect first appears.
            f.ui.draw_with_backdrop(f.encoder, f.target, clear, &mut |_, _: &EffectSite<'_>| {});
            return;
        }

        // Time the frames that carry effects. If they keep coming late, the effects are too
        // heavy for this machine right now: ask the app to step them down.
        let now = rune::time::now();
        let gap = self.last_frame.replace(now).map(|before| now.duration_since(before).as_secs_f64());
        if gap.is_some_and(|gap| self.budget.observe(gap)) {
            f.rt.state.pause_gpu_effects();
            f.rt.invalidate();
        }

        let device_key = f.device_key();
        if self.cache.as_ref().is_none_or(|c| c.device_key != device_key || c.format != f.format) {
            let mut fx = FxRenderer::new(device, f.format, FxOptions { dither: true });
            // A slot under a fading or scaled ancestor paints into that layer's float target.
            fx.add_format(device, rune::wgpu::TextureFormat::Rgba16Float);
            self.cache = Some(Cache { device_key, format: f.format, fx });
        }
        let fx = &mut self.cache.as_mut().expect("built above").fx;
        fx.set_srgb_blend(f.srgb_blend());
        fx.prepare_with_encoder(
            device,
            queue,
            f.encoder,
            &FxFrame { viewport: [size.0, size.1], scale: 1.0, layers: &layers, backdrop: None, sources: &[] },
            &slots,
        );
        f.ui.draw_with_backdrop(f.encoder, f.target, clear, &mut |phase, site: &EffectSite<'_>| {
            let Some(k) = at.iter().position(|n| *n == site.index) else { return };
            if let EffectPhase::Draw(pass) = phase {
                fx.draw_layer_in(pass, site.format, site.origin, k);
            }
        });
    }
}
