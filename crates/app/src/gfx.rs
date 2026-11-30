//! The effects compositor: GPU effects from `rune-fx` drawn inside Rune's own frame.
//!
//! A view places an *effect slot* (`rune::effect(mark)`), an element that draws nothing but
//! keeps its place, rect and clip in the paint order. Each frame this compositor turns every
//! slot into one `rune-fx` layer and paints it exactly there, so a glow sits under the text
//! that follows it and inside whatever clips or fades the slot. The slot's mark says which
//! effect; its four `effect_data` floats carry the effect's live numbers (a colour, an
//! intensity, a start time).
//!
//! Views only emit slots at the `Full` and `Unhinged` effects levels. With no slots on screen
//! this is Rune's default pass and nothing animates, so the app still draws nothing at rest.

use rune::compose::{Compositor, DeviceKey, Frame};
use rune::render::{EffectPhase, EffectSite, KIND_EFFECT};
use rune::{Color, El};
use rune_fx::{
    ElectricParams, ElectricStyle, FireParams, FireStyle, Fx, FxFrame, FxLayer, FxOptions, FxRenderer, FxSlot, GlowParams, GlowStyle,
    GrainParams, Rgb, Shape, SparkleParams,
};

use crate::state::State;

/// A soft glow around the slot: `[r, g, b, intensity]`.
pub const GLOW: u32 = 1;
/// A one-shot electric zap on the slot's border: `[r, g, b, start time]`.
pub const ZAP: u32 = 2;
/// A one-shot burst of sparkles around the slot: `[r, g, b, start time]`.
pub const SPARKLES: u32 = 3;
/// Film grain over the slot: `[amount, 0, 0, 0]`.
pub const GRAIN: u32 = 4;
/// A flame rising from the slot's top edge: `[r, g, b, intensity]`.
pub const FIRE: u32 = 5;

/// How long a zap lasts, so views know when to remove its slot.
pub const ZAP_LIFE: f64 = ElectricParams::ZAP_LIFE as f64;

fn slot(mark: u32, color: Color, last: f32) -> El {
    rune::effect(mark).effect_data([color.r, color.g, color.b, last]).inert()
}

/// A glow slot in `color` at `intensity`. Size and place it like any element.
pub fn glow(color: Color, intensity: f32) -> El {
    slot(GLOW, color, intensity).effect_bleed(40.0)
}

/// A zap slot that started at `t0` on the frame clock.
pub fn zap(color: Color, t0: f64) -> El {
    slot(ZAP, color, t0 as f32).effect_bleed(24.0)
}

/// A sparkle-burst slot that started at `t0` on the frame clock.
pub fn sparkles(color: Color, t0: f64) -> El {
    slot(SPARKLES, color, t0 as f32).effect_bleed(60.0)
}

/// A grain slot.
pub fn grain(amount: f32) -> El {
    rune::effect(GRAIN).effect_data([amount, 0.0, 0.0, 0.0]).inert()
}

/// A flame slot in `color` at `intensity`.
pub fn fire(color: Color, intensity: f32) -> El {
    slot(FIRE, color, intensity).effect_bleed(60.0)
}

/// The slot's layer, or `None` for a mark this build doesn't know or an effect that would
/// draw nothing.
fn layer(mark: u32, d: [f32; 4], shape: Shape, t: f32) -> Option<FxLayer> {
    // Rune's colours and rune-fx's are both linear-light RGB.
    let color = Rgb([d[0], d[1], d[2]]);
    let white = Rgb([1.0, 1.0, 1.0]);
    let fx = match mark {
        // No occlusion: the light pools under the text instead of ringing a dark hole.
        GLOW if d[3] > 0.005 => Fx::glow(GlowParams {
            style: GlowStyle::Soft,
            color,
            core: color,
            intensity: d[3],
            radius: 20.0,
            occlusion: 0.0,
            ..Default::default()
        }),
        ZAP => Fx::electric(ElectricParams {
            style: ElectricStyle::Border,
            color,
            core: white,
            cool: color,
            amplitude: 3.0,
            glow: 6.0,
            intensity: 1.3,
            zap: Some(d[3]),
            ..Default::default()
        }),
        SPARKLES => {
            Fx::sparkles(SparkleParams { color, count: 18, size: 6.0, margin: 46.0, life: 1.1, burst: Some(d[3]), ..Default::default() })
        }
        GRAIN if d[0] > 0.0 => return Some(Fx::grain(GrainParams { amount: d[0], fps: 12.0, ..Default::default() }).on(shape).at(t)),
        FIRE if d[3] > 0.01 => Fx::fire(FireParams {
            style: FireStyle::Top,
            low: color,
            height: 26.0,
            scale: 9.0,
            intensity: d[3],
            embers: 6,
            smoke: 0.0,
            ..FireParams::default()
        }),
        _ => return None,
    };
    Some(fx.on(shape).at(t))
}

struct Cache {
    device_key: DeviceKey,
    format: wgpu::TextureFormat,
    fx: FxRenderer,
}

/// The compositor. One per window; it owns the `rune-fx` renderer for that window's device.
#[derive(Default)]
pub struct Gfx {
    cache: Option<Cache>,
    /// Whether the last frame drew an effect that moves on its own, so frames must keep coming.
    moving: bool,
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
        let mut at: Vec<u32> = Vec::new();
        let mut layers: Vec<FxLayer> = Vec::new();
        let mut slots: Vec<FxSlot> = Vec::new();
        for (n, i) in f.rt.instances.iter().enumerate() {
            if i.params[1] != KIND_EFFECT {
                continue;
            }
            let mark = i.effect_mark().unwrap_or(0);
            let k = i.params[3];
            let [x, y, w, h] = i.rect.map(|v| v / k);
            let radius = i.radii.iter().fold(0.0f32, |a, v| a.max(v.abs())) / k;
            let Some(layer) = layer(mark, i.uv, Shape::rounded(x, y, w, h, radius), t) else { continue };
            at.push(n as u32);
            layers.push(layer);
            slots.push(FxSlot::default().scale(k).clip(i.clip, i.fade));
        }
        self.moving = layers.iter().any(FxLayer::is_animating);

        let clear = f.rt.clear_color();
        f.ui.prepare(device, queue, &mut f.rt.text.atlas, &f.rt.instances, size);
        if layers.is_empty() {
            // Nothing to composite: the same pass Rune draws without a compositor, and no
            // rune-fx renderer is built until an effect first appears.
            f.ui.draw_with_backdrop(f.encoder, f.target, clear, &mut |_, _: &EffectSite<'_>| {});
            return;
        }

        let device_key = f.device_key();
        if self.cache.as_ref().is_none_or(|c| c.device_key != device_key || c.format != f.format) {
            let mut fx = FxRenderer::new(device, f.format, FxOptions { dither: true });
            // A slot under a fading or scaled ancestor paints into that layer's float target.
            fx.add_format(device, wgpu::TextureFormat::Rgba16Float);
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
