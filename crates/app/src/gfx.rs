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

use rune::compose::{Compositor, DeviceKey, Frame, is_glyph};
use rune::render::{EffectPhase, EffectSite, KIND_EFFECT};
use rune::{Color, El};
use rune_fx::{
    ElectricParams, ElectricStyle, FireParams, FireStyle, Fx, FxFrame, FxLayer, FxOptions, FxRenderer, FxSlot, GlowParams, GlowStyle,
    GrainParams, LiquidMetalParams, MeshGradientParams, PlasticParams, Rgb, Shape, SparkleParams, Stops,
};

use rune_light::{Gi, Light, LightRenderer, Prim, Scene as LightScene, Settings};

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

/// A moulded plastic surface filling the slot: `[r, g, b, roughness]`.
pub const PLASTIC: u32 = 6;

/// A lamp hanging over the page at the slot, lighting everything under it with `rune-light`:
/// `[r, g, b, intensity]`. While a lamp is on screen the whole frame is drawn through the
/// lighting pass instead of the effect layers.
pub const LAMP: u32 = 7;

/// A slow mesh gradient in the theme's colours filling the slot: `[heat, 0, 0, 0]`.
pub const MESH: u32 = 8;
/// Liquid gold filling the slot, flowing for a few seconds from a start time: `[_, _, _, start]`.
pub const METAL: u32 = 9;

/// An `El::mark` for correctly typed letters. Under the lamp they are emitters: each typed
/// line lights the page around it.
pub const TYPED: u32 = 1;

/// How long liquid metal keeps flowing after it appears, before it sets.
const METAL_FLOWS_FOR: f32 = 3.5;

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

/// A plastic keycap surface in `color`: glossy at low `roughness`, matte near 1.
pub fn plastic(color: Color, roughness: f32) -> El {
    slot(PLASTIC, color, roughness)
}

/// A mesh-gradient background slot, livelier as `heat` rises.
pub fn mesh(heat: f32) -> El {
    rune::effect(MESH).effect_data([heat, 0.0, 0.0, 0.0]).inert()
}

/// A liquid-gold surface that started flowing at `t0` on the frame clock.
pub fn metal(t0: f64) -> El {
    rune::effect(METAL).effect_data([0.0, 0.0, 0.0, t0 as f32]).inert()
}

/// A lamp slot in `color` at `intensity`. Place it where the light should hang (the caret).
pub fn lamp(color: Color, intensity: f32) -> El {
    slot(LAMP, color, intensity)
}

/// Whether this build can draw [`lamp`]: `rune-light` traces its shadow field in a compute
/// pass, which the browser's WebGL2 fallback doesn't have, so the web build keeps the glow.
pub const fn lamp_supported() -> bool {
    cfg!(not(target_arch = "wasm32"))
}

/// The slot's layer, or `None` for a mark this build doesn't know or an effect that would
/// draw nothing.
fn layer(mark: u32, d: [f32; 4], shape: Shape, cx: &Scene) -> Option<FxLayer> {
    let t = cx.t;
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
        // Ambient layers run on the ambient clock, which only advances while a test is typed.
        GRAIN if d[0] > 0.0 => {
            return Some(Fx::grain(GrainParams { amount: d[0], fps: 12.0, ..Default::default() }).on(shape).at(cx.ambient));
        }
        MESH => {
            let heat = d[0].clamp(0.0, 1.0);
            let mix = |to: Rgb, k: f32| Rgb(std::array::from_fn(|i| cx.bg.0[i] + (to.0[i] - cx.bg.0[i]) * k));
            // Quiet on purpose: the text on top must stay as readable as on a flat page.
            let colors = Stops::new(&[cx.bg, mix(cx.accent, 0.13 + 0.10 * heat), mix(cx.text, 0.035), cx.bg, mix(cx.accent, 0.07)]);
            let params = MeshGradientParams { colors, speed: 0.22, drift: 0.10 + 0.08 * heat, ..MeshGradientParams::dusk() };
            return Some(Fx::fill(params).on(shape).at(cx.ambient));
        }
        // Flows, then sets: the time stops advancing a few seconds after it appeared.
        METAL => {
            // Tuned for a small badge with text on it: broad, calm reflections and a shallow
            // bevel, where the preset's are sized for a card.
            let params =
                LiquidMetalParams { scale: 240.0, flow: 0.35, bevel: 3.0, dome: 0.25, contrast: 0.62, ..LiquidMetalParams::gold() };
            return Some(Fx::fill(params).on(shape).at(t.min(d[3] + METAL_FLOWS_FOR)));
        }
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
        PLASTIC => Fx::fill(PlasticParams { color, roughness: d[3], dome: 0.35, bevel: 5.0, angle: -0.6 }),
        _ => return None,
    };
    Some(fx.on(shape).at(t))
}

const HDR: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;

/// What the lighting pass needs, kept for as long as the window's device, size and format hold.
struct Lit {
    device_key: DeviceKey,
    size: (u32, u32),
    format: wgpu::TextureFormat,
    /// The frame without its text: what the light falls on.
    base: wgpu::TextureView,
    /// The glyphs alone: lit like the surface under them, but never crushed or washed out.
    text: wgpu::TextureView,
    /// The correctly typed glyphs alone: what glows.
    emission: wgpu::TextureView,
    /// The lit frame, before it is copied to the window.
    lit: wgpu::TextureView,
    light: LightRenderer,
    copy: wgpu::RenderPipeline,
    copy_bind: wgpu::BindGroup,
}

/// Copies the lit frame to the window as it is, with a little noise against banding in the
/// dark, smooth falloff of a light pool.
///
/// The window blends in sRGB, so the colours Rune hands the lighting pass are already
/// sRGB-encoded. `rune-light` writes a float target without encoding and an 8-bit one with an
/// sRGB encode; lighting into a float target and copying it here keeps the frame from being
/// encoded twice (which turns a near-black page grey).
const COPY_WGSL: &str = r#"
@group(0) @binding(0) var src: texture_2d<f32>;

struct V { @builtin(position) pos: vec4f }

@vertex
fn vs(@builtin(vertex_index) vi: u32) -> V {
    let p = vec2f(f32((vi << 1u) & 2u), f32(vi & 2u));
    var o: V;
    o.pos = vec4f(p * 2.0 - 1.0, 0.0, 1.0);
    return o;
}

@fragment
fn fs(in: V) -> @location(0) vec4f {
    let c = textureLoad(src, vec2i(in.pos.xy), 0);
    // Interleaved gradient noise, one 8-bit step wide: a fixed pattern, so nothing crawls.
    let n = fract(52.9829189 * fract(dot(in.pos.xy, vec2f(0.06711056, 0.00583715)))) - 0.5;
    return vec4f(clamp(c.rgb + vec3f(n / 255.0), vec3f(0.0), vec3f(1.0)), 1.0);
}
"#;

fn copy_pipeline(device: &wgpu::Device, format: wgpu::TextureFormat, lit: &wgpu::TextureView) -> (wgpu::RenderPipeline, wgpu::BindGroup) {
    let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("runetype lit copy"),
        source: wgpu::ShaderSource::Wgsl(COPY_WGSL.into()),
    });
    let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("runetype lit copy"),
        entries: &[wgpu::BindGroupLayoutEntry {
            binding: 0,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Texture {
                sample_type: wgpu::TextureSampleType::Float { filterable: false },
                view_dimension: wgpu::TextureViewDimension::D2,
                multisampled: false,
            },
            count: None,
        }],
    });
    let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("runetype lit copy"),
        bind_group_layouts: &[Some(&layout)],
        immediate_size: 0,
    });
    let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("runetype lit copy"),
        layout: Some(&pipeline_layout),
        vertex: wgpu::VertexState { module: &module, entry_point: Some("vs"), compilation_options: Default::default(), buffers: &[] },
        primitive: Default::default(),
        depth_stencil: None,
        multisample: Default::default(),
        fragment: Some(wgpu::FragmentState {
            module: &module,
            entry_point: Some("fs"),
            compilation_options: Default::default(),
            targets: &[Some(wgpu::ColorTargetState { format, blend: None, write_mask: wgpu::ColorWrites::ALL })],
        }),
        multiview_mask: None,
        cache: None,
    });
    let bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("runetype lit copy"),
        layout: &layout,
        entries: &[wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(lit) }],
    });
    (pipeline, bind)
}

fn target(device: &wgpu::Device, label: &str, size: (u32, u32)) -> wgpu::TextureView {
    device
        .create_texture(&wgpu::TextureDescriptor {
            label: Some(label),
            size: wgpu::Extent3d { width: size.0.max(1), height: size.1.max(1), depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: HDR,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        })
        .create_view(&Default::default())
}

fn pass<'e>(encoder: &'e mut wgpu::CommandEncoder, view: &'e wgpu::TextureView, clear: [f32; 4]) -> wgpu::RenderPass<'e> {
    let [r, g, b, a] = clear.map(f64::from);
    encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some("runetype lit"),
        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
            view,
            depth_slice: None,
            resolve_target: None,
            ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color { r, g, b, a }), store: wgpu::StoreOp::Store },
        })],
        ..Default::default()
    })
}

/// What a layer needs from the frame besides its own slot.
struct Scene {
    /// The frame clock.
    t: f32,
    /// A clock that only runs while a test is being typed: ambient layers (grain, the mesh
    /// background) move with it and hold still otherwise, so the app rests when you do.
    ambient: f32,
    bg: Rgb,
    text: Rgb,
    accent: Rgb,
}

/// Whether a layer's own animation should keep frames coming this frame.
fn keeps_moving(mark: u32, d: [f32; 4], layer: &FxLayer, live: bool, t: f32) -> bool {
    match mark {
        GRAIN | MESH => live,
        METAL => t < d[3] + METAL_FLOWS_FOR,
        _ => layer.is_animating(),
    }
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
    /// The ambient clock (see [`Scene::ambient`]).
    ambient: f32,
    lit: Option<Lit>,
    /// When the last frame with effects was drawn, and how the pace has been since.
    last_frame: Option<rune::time::Instant>,
    budget: crate::fx::FrameBudget,
}

impl Gfx {
    /// Draws the frame lit by a lamp at `lamp`'s slot: the UI without its text into one
    /// target, the text into another, and `rune-light` shades the two into the window.
    /// Returns false (having drawn nothing) if the lighting pass had nothing to do.
    fn render_lit(&mut self, f: &mut Frame<'_, State>, lamp: &rune::render::Instance) -> bool {
        let (device, queue) = (f.device, f.queue);
        let device_key = f.device_key();
        if self.lit.as_ref().is_none_or(|l| l.device_key != device_key || l.size != f.size || l.format != f.format) {
            f.ui.add_format(device, HDR);
            let lit = target(device, "runetype lit frame", f.size);
            let (copy, copy_bind) = copy_pipeline(device, f.format, &lit);
            self.lit = Some(Lit {
                device_key,
                size: f.size,
                format: f.format,
                base: target(device, "runetype lit base", f.size),
                text: target(device, "runetype lit text", f.size),
                emission: target(device, "runetype lit emission", f.size),
                lit,
                light: LightRenderer::new(device, queue, f.size.0, f.size.1, HDR),
                copy,
                copy_bind,
            });
        }
        let lit = self.lit.as_mut().expect("built above");

        let mut base = Vec::new();
        let mut text = Vec::new();
        // Correctly typed letters (marked `TYPED` by the view) are emitters: drawn once more
        // into their own target, they enter the GI pass as glowing ink and light the page
        // around each typed line.
        let mut typed = Vec::new();
        for (n, i) in f.rt.instances.iter().enumerate().filter(|(_, i)| i.params[1] != KIND_EFFECT) {
            if !is_glyph(i) {
                base.push(*i);
                continue;
            }
            text.push(*i);
            if f.rt.marks.get(n).copied() == Some(TYPED) {
                typed.push(*i);
            }
        }
        let ranges = f.ui.prepare_lists(device, queue, &mut f.rt.text.atlas, &[&base, &text, &typed], f.size);
        let clear = f.rt.clear_color();
        let a = clear[3].max(1e-4);
        {
            let mut p = pass(f.encoder, &lit.base, [clear[0] / a, clear[1] / a, clear[2] / a, 1.0]);
            f.ui.draw_range(&mut p, HDR, ranges[0].clone());
        }
        {
            let mut p = pass(f.encoder, &lit.text, [0.0; 4]);
            f.ui.draw_range(&mut p, HDR, ranges[1].clone());
        }
        {
            let mut p = pass(f.encoder, &lit.emission, [0.0; 4]);
            f.ui.draw_range(&mut p, HDR, ranges[2].clone());
        }

        // The slot's rect is in device pixels; `k` is device pixels per point there.
        let k = lamp.params[3].max(0.5);
        let [x, y, w, h] = lamp.rect;
        let [r, g, b, intensity] = lamp.uv;
        let light = Light::point(x + w / 2.0, y + h / 2.0, 66.0 * k)
            .color([r, g, b])
            .intensity(intensity)
            .radius(12.0 * k)
            .range(620.0 * k)
            .bulb(0.0);
        // Ambient 1.0 is "exactly as designed": away from the lamp the page looks as it does
        // without lighting, so nothing jumps when the lamp comes and goes.
        // One hint rect per typed line tells the GI tracer where the glowing ink can be, so it
        // steps finely there instead of jumping over thin letters.
        let line_height = (h * 1.3).max(1.0);
        let mut strips: Vec<[f32; 4]> = Vec::new();
        for i in &typed {
            let [gx, gy, gw, gh] = i.rect;
            let top = y + ((gy + gh / 2.0 - y) / line_height).round() * line_height;
            match strips.iter_mut().find(|s| (s[1] - top).abs() < 1.0) {
                Some(strip) => {
                    strip[0] = strip[0].min(gx);
                    strip[2] = strip[2].max(gx + gw);
                }
                None => strips.push([gx, top, gx + gw, h]),
            }
        }
        let prims: Vec<Prim> =
            strips.iter().map(|&[x0, top, x1, height]| Prim::from_rune([x0, top, x1 - x0, height], [0.0; 4]).gi_hint()).collect();
        // The lamp's intensity carries the heat (see `typing::light`): hotter typing glows more.
        let heat = ((intensity - 0.6) / 1.1).clamp(0.0, 1.0);
        let gi = (!typed.is_empty()).then(|| Gi { strength: 1.0, air: 0.10, bounce: 0.0, emission: 0.45 + 0.9 * heat, ..Gi::default() });
        let emission = gi.is_some().then_some(&lit.emission);
        let settings = Settings { ambient: [1.0; 3], contact_ao: 0.0, rim: 0.0, gi, time: f.rt.t as f32, ..Settings::default() };
        let scene = LightScene { prims: &prims, lights: &[light], settings, emission };
        // The lamp's own motion comes from the caret's spring: nothing here moves by itself.
        self.moving = false;
        self.last_frame = None;
        if !lit.light.render(device, queue, f.encoder, &scene, &lit.base, &lit.text, &lit.lit) {
            return false;
        }
        let mut p = pass(f.encoder, f.target, [0.0, 0.0, 0.0, 1.0]);
        p.set_pipeline(&lit.copy);
        p.set_bind_group(0, &lit.copy_bind, &[]);
        p.draw(0..3, 0..1);
        true
    }
}

impl Compositor<State> for Gfx {
    fn animating(&self) -> bool {
        self.moving
    }

    fn release_gpu(&mut self) {
        self.cache = None;
        self.lit = None;
    }

    fn render(&mut self, f: &mut Frame<'_, State>) {
        let (device, queue, size) = (f.device, f.queue, f.size);
        let t = f.rt.t as f32;
        let lamp = f.rt.instances.iter().find(|i| i.params[1] == KIND_EFFECT && i.effect_mark() == Some(LAMP)).copied();
        if let Some(lamp) = lamp.filter(|_| lamp_supported())
            && self.render_lit(f, &lamp)
        {
            return;
        }

        let live = f.rt.state.typing_live();
        if live {
            self.ambient += f.dt.clamp(0.0, 0.1) as f32;
        }
        let theme = f.rt.state.theme();
        let rgb = |c: Color| Rgb([c.r, c.g, c.b]);
        let cx = Scene { t, ambient: self.ambient, bg: rgb(theme.bg), text: rgb(theme.text), accent: rgb(theme.accent) };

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
            moving |= keeps_moving(mark, i.uv, &layer, live, t);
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
            f.rt.state.limit_effects();
            f.rt.invalidate();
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
