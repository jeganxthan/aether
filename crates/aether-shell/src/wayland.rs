use std::collections::HashMap;
use std::hash::{Hash, Hasher};

use aether_services::services::battery::model::BatteryInfo;
use calloop::EventLoop;
use calloop::channel::{self, Event as ChannelEvent};
use calloop_wayland_source::WaylandSource;
use smithay_client_toolkit::{
    compositor::{CompositorHandler, CompositorState, Region},
    delegate_compositor, delegate_layer, delegate_output, delegate_pointer, delegate_registry,
    delegate_seat, delegate_shm,
    output::{OutputHandler, OutputState},
    registry::{ProvidesRegistryState, RegistryState},
    registry_handlers,
    seat::{
        Capability, SeatHandler, SeatState,
        pointer::{PointerEvent, PointerEventKind, PointerHandler},
    },
    shell::WaylandSurface,
    shell::wlr_layer::{
        Anchor, KeyboardInteractivity, Layer, LayerShell, LayerShellHandler, LayerSurface,
        LayerSurfaceConfigure,
    },
    shm::{Shm, ShmHandler, slot::SlotPool},
};
use wayland_client::{
    Connection, Dispatch, Proxy, QueueHandle,
    globals::registry_queue_init,
    protocol::{wl_output, wl_pointer, wl_seat, wl_shm, wl_surface},
};
use wayland_protocols::ext::background_effect::v1::client::{
    ext_background_effect_manager_v1::ExtBackgroundEffectManagerV1,
    ext_background_effect_surface_v1::ExtBackgroundEffectSurfaceV1,
};
use wayland_protocols::wp::fractional_scale::v1::client::{
    wp_fractional_scale_manager_v1::WpFractionalScaleManagerV1,
    wp_fractional_scale_v1::{self, WpFractionalScaleV1},
};
use wayland_protocols::wp::viewporter::client::{
    wp_viewport::WpViewport, wp_viewporter::WpViewporter,
};

use crate::bar::topbar::{self, BAR_HEIGHT, HoverTarget};
use aether_ui::font::Fonts;
use aether_ui::gfx::{Canvas, Color, Rect, SvgCache};

pub struct BarSurface {
    pub output: wl_output::WlOutput,
    pub layer: LayerSurface,
    pub viewport: Option<WpViewport>,
    pub frac_scale: Option<WpFractionalScaleV1>,
    pub fx: Option<ExtBackgroundEffectSurfaceV1>,
    pub pool: Option<SlotPool>,
    pub w: i32,
    pub h: i32,
    pub scale: f64,
    pub configured: bool,
    pub dirty: bool,
    pub drawn_hash: u64,
    pub blur_set: Vec<Rect>,
}

pub struct ShellApp {
    pub conn: Connection,
    pub qh: QueueHandle<Self>,
    pub registry: RegistryState,
    pub compositor: CompositorState,
    pub outputs: OutputState,
    pub seats: SeatState,
    pub shm: Shm,
    pub layer_shell: LayerShell,
    pub viewporter: Option<WpViewporter>,
    pub frac_mgr: Option<WpFractionalScaleManagerV1>,
    pub fx_mgr: Option<ExtBackgroundEffectManagerV1>,
    pub bars: HashMap<u32, BarSurface>,
    pub next_id: u32,
    pub fonts: Fonts,
    pub svgs: SvgCache,
    pub battery: Option<BatteryInfo>,
    pub bar_hovered: HoverTarget,
    pub pointer: Option<wl_pointer::WlPointer>,
}

impl ShellApp {
    fn sync_outputs(&mut self) {
        let current_outputs: Vec<wl_output::WlOutput> = self.outputs.outputs().collect();

        // Remove bars for destroyed outputs.
        let to_remove: Vec<u32> = self
            .bars
            .iter()
            .filter(|(_, b)| !current_outputs.iter().any(|o| o.id() == b.output.id()))
            .map(|(id, _)| *id)
            .collect();
        for id in to_remove {
            if let Some(b) = self.bars.remove(&id) {
                if let Some(fx) = b.fx {
                    fx.destroy();
                }
                if let Some(fs) = b.frac_scale {
                    fs.destroy();
                }
                if let Some(vp) = b.viewport {
                    vp.destroy();
                }
            }
        }

        // Create bars for newly appeared outputs.
        for output in current_outputs {
            if self.bars.values().any(|b| b.output.id() == output.id()) {
                continue;
            }
            let id = self.next_id;
            self.next_id += 1;

            let wl_surface = self.compositor.create_surface(&self.qh);
            let layer = self.layer_shell.create_layer_surface(
                &self.qh,
                wl_surface,
                Layer::Top,
                Some("aether-shell"),
                Some(&output),
            );
            layer.set_anchor(Anchor::TOP | Anchor::LEFT | Anchor::RIGHT);
            layer.set_size(0, BAR_HEIGHT);
            layer.set_exclusive_zone(BAR_HEIGHT as i32);
            layer.set_keyboard_interactivity(KeyboardInteractivity::None);
            layer.commit();

            let surf = layer.wl_surface();
            let viewport = self
                .viewporter
                .as_ref()
                .map(|vp| vp.get_viewport(surf, &self.qh, ()));
            let frac_scale = self
                .frac_mgr
                .as_ref()
                .map(|fm| fm.get_fractional_scale(surf, &self.qh, id));
            let fx = self
                .fx_mgr
                .as_ref()
                .map(|mgr| mgr.get_background_effect(surf, &self.qh, ()));

            self.bars.insert(
                id,
                BarSurface {
                    output,
                    layer,
                    viewport,
                    frac_scale,
                    fx,
                    pool: None,
                    w: 0,
                    h: BAR_HEIGHT as i32,
                    scale: 1.0,
                    configured: false,
                    dirty: false,
                    drawn_hash: 0,
                    blur_set: Vec::new(),
                },
            );
        }
    }

    fn mark_all_dirty(&mut self) {
        for bar in self.bars.values_mut() {
            if bar.configured {
                bar.dirty = true;
            }
        }
    }

    fn flush_bars(&mut self) {
        let ids: Vec<u32> = self
            .bars
            .iter()
            .filter(|(_, b)| b.dirty && b.configured && b.w > 0 && b.h > 0)
            .map(|(id, _)| *id)
            .collect();

        for id in ids {
            self.draw_bar(id);
        }
        let _ = self.conn.flush();
    }

    fn draw_bar(&mut self, id: u32) {
        let Some(mut bar) = self.bars.remove(&id) else {
            return;
        };
        bar.dirty = false;

        let scale = bar.scale.max(1.0);
        let pw = ((bar.w as f64) * scale).round().max(1.0) as i32;
        let ph = ((bar.h as f64) * scale).round().max(1.0) as i32;
        let need = (pw * ph * 4) as usize;

        if bar.pool.as_ref().is_none_or(|p| p.len() < need) {
            bar.pool = SlotPool::new(need * 2, &self.shm).ok();
        }
        let Some(pool) = bar.pool.as_mut() else {
            self.bars.insert(id, bar);
            return;
        };

        let Ok((buffer, bytes)) = pool.create_buffer(pw, ph, pw * 4, wl_shm::Format::Argb8888)
        else {
            self.bars.insert(id, bar);
            return;
        };

        let buf = unsafe {
            std::slice::from_raw_parts_mut(bytes.as_mut_ptr() as *mut u32, bytes.len() / 4)
        };

        let blur_rects = {
            let mut cv = Canvas::with_scale(buf, pw, ph, scale as f32);
            cv.clear(Color::TRANSPARENT);
            topbar::draw(
                &mut cv,
                &mut self.fonts,
                &mut self.svgs,
                self.battery.as_ref(),
                scale as f32,
                self.bar_hovered,
            );
            std::mem::take(&mut cv.blur_rects)
        };

        let hash = frame_hash(buf, [bar.w, bar.h, pw, ph]);
        if hash != 0 && hash == bar.drawn_hash && blur_rects == bar.blur_set {
            drop(buffer);
            self.bars.insert(id, bar);
            return;
        }
        bar.drawn_hash = hash;

        let surf = bar.layer.wl_surface();
        if let Some(vp) = &bar.viewport {
            vp.set_destination(bar.w.max(1), bar.h.max(1));
        }
        if blur_rects != bar.blur_set {
            if let Some(fx) = &bar.fx {
                if blur_rects.is_empty() {
                    fx.set_blur_region(None);
                } else if let Ok(region) = Region::new(&self.compositor) {
                    for r in &blur_rects {
                        region.add(r.x, r.y, r.w, r.h);
                    }
                    fx.set_blur_region(Some(region.wl_region()));
                }
            }
            bar.blur_set = blur_rects;
        }

        surf.damage_buffer(0, 0, pw, ph);
        if let Err(err) = buffer.attach_to(surf) {
            eprintln!("aether-shell: failed to attach buffer: {err}");
        }
        bar.layer.commit();

        self.bars.insert(id, bar);
    }
}

fn frame_hash(buf: &[u32], dims: [i32; 4]) -> u64 {
    let mut h = std::collections::hash_map::DefaultHasher::new();
    dims.hash(&mut h);
    for &px in buf {
        px.hash(&mut h);
    }
    h.finish()
}

pub fn run(battery_rx: channel::Channel<Option<BatteryInfo>>) {
    let conn = Connection::connect_to_env().expect("failed to connect to Wayland display");
    let (globals, event_queue) =
        registry_queue_init::<ShellApp>(&conn).expect("failed to initialize Wayland registry");
    let qh = event_queue.handle();

    let registry = RegistryState::new(&globals);
    let compositor = CompositorState::bind(&globals, &qh).expect("wl_compositor is not available");
    let outputs = OutputState::new(&globals, &qh);
    let shm = Shm::bind(&globals, &qh).expect("wl_shm is not available");
    let layer_shell =
        LayerShell::bind(&globals, &qh).expect("zwlr_layer_shell_v1 is not available");
    let viewporter = globals.bind::<WpViewporter, _, _>(&qh, 1..=1, ()).ok();
    let frac_mgr = globals
        .bind::<WpFractionalScaleManagerV1, _, _>(&qh, 1..=1, ())
        .ok();
    let fx_mgr = globals
        .bind::<ExtBackgroundEffectManagerV1, _, _>(&qh, 1..=1, ())
        .ok();
    let seats = SeatState::new(&globals, &qh);

    let mut app = ShellApp {
        conn: conn.clone(),
        qh,
        registry,
        compositor,
        outputs,
        seats,
        shm,
        layer_shell,
        viewporter,
        frac_mgr,
        fx_mgr,
        bars: HashMap::new(),
        next_id: 1,
        fonts: Fonts::new(),
        svgs: SvgCache::default(),
        battery: None,
        bar_hovered: HoverTarget::None,
        pointer: None,
    };

    app.sync_outputs();

    let mut event_loop: EventLoop<ShellApp> =
        EventLoop::try_new().expect("failed to create calloop event loop");
    let loop_handle = event_loop.handle();

    WaylandSource::new(conn, event_queue)
        .insert(loop_handle.clone())
        .expect("failed to insert WaylandSource into calloop");

    loop_handle
        .insert_source(battery_rx, |event, _, app| {
            if let ChannelEvent::Msg(info) = event {
                app.battery = info;
                app.mark_all_dirty();
            }
        })
        .expect("failed to insert battery channel into calloop");

    loop {
        app.flush_bars();
        event_loop
            .dispatch(None, &mut app)
            .expect("calloop dispatch failed");
    }
}

impl CompositorHandler for ShellApp {
    fn scale_factor_changed(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_surface::WlSurface,
        _: i32,
    ) {
    }
    fn transform_changed(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_surface::WlSurface,
        _: wl_output::Transform,
    ) {
    }
    fn frame(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_surface::WlSurface, _: u32) {}
    fn surface_enter(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_surface::WlSurface,
        _: &wl_output::WlOutput,
    ) {
    }
    fn surface_leave(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_surface::WlSurface,
        _: &wl_output::WlOutput,
    ) {
    }
}

impl OutputHandler for ShellApp {
    fn output_state(&mut self) -> &mut OutputState {
        &mut self.outputs
    }
    fn new_output(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_output::WlOutput) {
        self.sync_outputs();
    }
    fn update_output(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_output::WlOutput) {
        self.sync_outputs();
    }
    fn output_destroyed(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_output::WlOutput) {
        self.sync_outputs();
    }
}

impl LayerShellHandler for ShellApp {
    fn closed(&mut self, _: &Connection, _: &QueueHandle<Self>, layer: &LayerSurface) {
        let id = self
            .bars
            .iter()
            .find(|(_, b)| &b.layer == layer)
            .map(|(id, _)| *id);
        if let Some(id) = id {
            self.bars.remove(&id);
        }
    }

    fn configure(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        layer: &LayerSurface,
        configure: LayerSurfaceConfigure,
        _: u32,
    ) {
        if let Some(bar) = self.bars.values_mut().find(|b| &b.layer == layer) {
            let (w, h) = configure.new_size;
            if w > 0 {
                bar.w = w as i32;
            }
            if h > 0 {
                bar.h = h as i32;
            }
            bar.configured = true;
            bar.dirty = true;
            bar.drawn_hash = 0;
            bar.blur_set.clear();
        }
    }
}

impl ShmHandler for ShellApp {
    fn shm_state(&mut self) -> &mut Shm {
        &mut self.shm
    }
}

impl ProvidesRegistryState for ShellApp {
    fn registry(&mut self) -> &mut RegistryState {
        &mut self.registry
    }
    registry_handlers![OutputState];
}

impl SeatHandler for ShellApp {
    fn seat_state(&mut self) -> &mut SeatState {
        &mut self.seats
    }

    fn new_seat(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_seat::WlSeat) {}

    fn new_capability(
        &mut self,
        _: &Connection,
        qh: &QueueHandle<Self>,
        seat: wl_seat::WlSeat,
        capability: Capability,
    ) {
        if capability == Capability::Pointer && self.pointer.is_none() {
            match self.seats.get_pointer(qh, &seat) {
                Ok(pointer) => self.pointer = Some(pointer),
                Err(error) => eprintln!("aether-shell: failed to create Wayland pointer: {error}"),
            }
        }
    }

    fn remove_capability(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: wl_seat::WlSeat,
        capability: Capability,
    ) {
        if capability == Capability::Pointer {
            if let Some(pointer) = self.pointer.take() {
                pointer.release();
            }
            if self.bar_hovered != HoverTarget::None {
                self.bar_hovered = HoverTarget::None;
                self.mark_all_dirty();
            }
        }
    }

    fn remove_seat(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_seat::WlSeat) {}
}

impl PointerHandler for ShellApp {
    fn pointer_frame(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_pointer::WlPointer,
        events: &[PointerEvent],
    ) {
        let mut hovered = self.bar_hovered;
        for event in events {
            let Some(bar) = self
                .bars
                .values()
                .find(|bar| bar.layer.wl_surface() == &event.surface)
            else {
                continue;
            };

            match &event.kind {
                PointerEventKind::Enter { .. } | PointerEventKind::Motion { .. } => {
                    hovered = topbar::hover_target(
                        event.position.0 * bar.scale,
                        event.position.1 * bar.scale,
                        (bar.w as f64 * bar.scale).round() as i32,
                        (bar.h as f64 * bar.scale).round() as i32,
                        &mut self.fonts,
                        self.battery.as_ref(),
                        bar.scale as f32,
                    );
                }
                PointerEventKind::Leave { .. } => hovered = HoverTarget::None,
                _ => {}
            }
        }

        if self.bar_hovered != hovered {
            self.bar_hovered = hovered;
            self.mark_all_dirty();
        }
    }
}

impl Dispatch<WpViewporter, ()> for ShellApp {
    fn event(
        _: &mut Self,
        _: &WpViewporter,
        _: <WpViewporter as Proxy>::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<WpViewport, ()> for ShellApp {
    fn event(
        _: &mut Self,
        _: &WpViewport,
        _: <WpViewport as Proxy>::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<WpFractionalScaleManagerV1, ()> for ShellApp {
    fn event(
        _: &mut Self,
        _: &WpFractionalScaleManagerV1,
        _: <WpFractionalScaleManagerV1 as Proxy>::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<WpFractionalScaleV1, u32> for ShellApp {
    fn event(
        app: &mut Self,
        _: &WpFractionalScaleV1,
        event: wp_fractional_scale_v1::Event,
        id: &u32,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let wp_fractional_scale_v1::Event::PreferredScale { scale } = event {
            if let Some(bar) = app.bars.get_mut(id) {
                let s = (scale as f64) / 120.0;
                if (bar.scale - s).abs() > 1e-4 {
                    bar.scale = s;
                    bar.dirty = true;
                }
            }
        }
    }
}

impl Dispatch<ExtBackgroundEffectManagerV1, ()> for ShellApp {
    fn event(
        _: &mut Self,
        _: &ExtBackgroundEffectManagerV1,
        _: <ExtBackgroundEffectManagerV1 as Proxy>::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<ExtBackgroundEffectSurfaceV1, ()> for ShellApp {
    fn event(
        _: &mut Self,
        _: &ExtBackgroundEffectSurfaceV1,
        _: <ExtBackgroundEffectSurfaceV1 as Proxy>::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

delegate_compositor!(ShellApp);
delegate_output!(ShellApp);
delegate_layer!(ShellApp);
delegate_seat!(ShellApp);
delegate_pointer!(ShellApp);
delegate_shm!(ShellApp);
delegate_registry!(ShellApp);
