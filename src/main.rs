#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]
mod gta;
mod optimise;
mod paint;
mod render;
mod rsc;

use eframe::{egui, egui_glow, glow};
use egui::{Align2, Color32, CornerRadius, FontId, Margin, Pos2, Rect, RichText, Sense, Stroke, Vec2};
use glam::{Vec2 as GVec2, Vec3};
use paint::{COLOURS, Colour, Finish};
use render::Renderer;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

const BG: Color32 = Color32::from_rgb(0xF5, 0xF5, 0xF7);
const CARD: Color32 = Color32::WHITE;
const LINE: Color32 = Color32::from_rgb(0xE5, 0xE5, 0xEA);
const TEXT: Color32 = Color32::from_rgb(0x1D, 0x1D, 0x1F);
const MUTED: Color32 = Color32::from_rgb(0x86, 0x86, 0x8B);
const FAINT: Color32 = Color32::from_rgb(0xC7, 0xC7, 0xCC);
const ACCENT: Color32 = Color32::from_rgb(0x00, 0x7A, 0xFF);
const DANGER: Color32 = Color32::from_rgb(0xD7, 0x00, 0x15);
/// Neutral paint layer id (see `Colour::NEUTRAL`).
const N: u16 = u16::MAX;
const ICON: &[u8] = include_bytes!("../assets/icon-256.png");
const LAYER_NAMES: [&str; 8] =
    ["Custom", "Primary", "Secondary", "Pearlescent", "Wheel", "Default", "Interior trim", "Dashboard"];
const LOD_NAMES: [&str; 4] = ["High", "Med", "Low", "VLow"];

fn main() -> eframe::Result {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().is_some_and(|a| a == "--info") {
        args[1..].iter().for_each(|p| info(Path::new(p)));
        return Ok(());
    }
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("GTA Model Viewer")
            .with_inner_size([1320.0, 820.0])
            .with_min_inner_size([760.0, 480.0])
            .with_drag_and_drop(true)
            .with_icon(eframe::icon_data::from_png_bytes(ICON).unwrap_or_default()),
        renderer: eframe::Renderer::Glow,
        depth_buffer: 24,
        multisampling: 4,
        ..Default::default()
    };
    eframe::run_native("GTA Model Viewer", options, Box::new(|cc| Ok(Box::new(App::new(cc, args)?))))
}

/// `--info` mode: print what the parser finds, without a window.
fn info(p: &Path) {
    let name = file_name(p);
    match std::fs::read(p).map_err(|e| e.to_string()).and_then(|b| gta::load(&name, &b)) {
        Err(e) => println!("{name}: ERROR {e}"),
        Ok(a) => {
            println!("{name}: {} drawable(s), {} texture(s)", a.drawables.len(), a.textures.len());
            for d in &a.drawables {
                for (l, meshes) in d.lods.iter().enumerate().filter(|(_, m)| !m.is_empty()) {
                    let (v, t) = counts(meshes);
                    let (lo, hi) = bounds(meshes);
                    let named: Vec<_> = meshes.iter().filter_map(|m| m.tex.as_ref()).collect();
                    let found =
                        named.iter().filter(|n| a.textures.iter().any(|t| t.name.as_str() == n.as_str())).count();
                    let paint = meshes.iter().filter(|m| matches!(m.mat, gta::Mat::Paint | gta::Mat::Livery)).count();
                    if std::env::var_os("GTAV_DEBUG").is_some() {
                        let mut mats: Vec<String> =
                            meshes.iter().map(|m| format!("{:?}:{}", m.mat, m.tex.as_deref().unwrap_or("-"))).collect();
                        mats.sort();
                        mats.dedup();
                        println!("    {}", mats.join("  "));
                    }
                    println!(
                        "  {} {}: {} meshes, {v} verts, {t} tris, bounds {:.2?}..{:.2?}, tex refs {} (embedded {found}), paint {paint}",
                        d.name,
                        LOD_NAMES[l],
                        meshes.len(),
                        lo.to_array(),
                        hi.to_array(),
                        named.len()
                    );
                }
            }
            for t in &a.textures {
                println!("  tex {} {}x{} {} mips={}", t.name, t.w, t.h, t.format, t.levels);
            }
        }
    }
}

fn file_name(p: &Path) -> String {
    p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
}

fn counts(meshes: &[gta::Mesh]) -> (usize, usize) {
    meshes.iter().fold((0, 0), |(v, t), m| (v + m.verts.len() / gta::STRIDE, t + m.idx.len() / 3))
}

fn bounds(meshes: &[gta::Mesh]) -> (Vec3, Vec3) {
    let (mut lo, mut hi) = (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN));
    // only referenced vertices: some LOD buffers carry unused garbage vertices
    for (m, &i) in meshes.iter().flat_map(|m| m.idx.iter().map(move |i| (m, i))) {
        let v = &m.verts[i as usize * gta::STRIDE..];
        let p = Vec3::new(v[0], v[1], v[2]);
        if p.is_finite() {
            lo = lo.min(p);
            hi = hi.max(p);
        }
    }
    if lo.x > hi.x { (Vec3::splat(-1.0), Vec3::splat(1.0)) } else { (lo, hi) }
}

fn thousands(n: usize) -> String {
    let s = n.to_string();
    let mut out = String::with_capacity(s.len() + s.len() / 3);
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

struct LoadedFile {
    name: String,
    path: PathBuf,
    /// part of the shared texture library (e.g. vehshare.ytd), loaded on every start
    shared: bool,
    asset: gta::Asset,
    collapsed: bool,
}

struct Loaded {
    name: String,
    path: PathBuf,
    result: Result<gta::Asset, String>,
}

#[derive(Clone, Copy, PartialEq)]
enum Sel {
    None,
    Model(usize, usize),
    Tex(usize, usize),
}

#[derive(Clone, Copy, PartialEq)]
struct Cam {
    yaw: f32,
    pitch: f32,
    dist: f32,
    target: Vec3,
}

impl Cam {
    fn axes(&self) -> (Vec3, Vec3, Vec3) {
        let fwd = -Vec3::new(self.pitch.cos() * self.yaw.cos(), self.pitch.cos() * self.yaw.sin(), self.pitch.sin());
        let right = fwd.cross(Vec3::Z).normalize_or(Vec3::X);
        (fwd, right, right.cross(fwd))
    }
    /// Exponential approach towards `goal`; returns true while still moving.
    fn approach(&mut self, goal: &Cam, k: f32) -> bool {
        let mix = |a: f32, b: f32| a + (b - a) * k;
        self.yaw = mix(self.yaw, goal.yaw);
        self.pitch = mix(self.pitch, goal.pitch);
        self.dist = mix(self.dist, goal.dist);
        self.target = self.target.lerp(goal.target, k);
        (self.yaw - goal.yaw).abs() > 1e-4
            || (self.dist - goal.dist).abs() > goal.dist * 1e-4
            || self.target.distance(goal.target) > goal.dist * 1e-4
            || (self.pitch - goal.pitch).abs() > 1e-4
    }
}

struct App {
    files: Vec<LoadedFile>,
    sel: Sel,
    lod: usize,
    uploaded: Option<(usize, usize, usize)>,
    renderer: Arc<Mutex<Renderer>>,
    cam: Cam,
    goal: Cam,
    home: Cam,
    radius: f32,
    floor: f32,
    footprint: (GVec2, GVec2),
    stats: (usize, usize, usize),
    /// paint layers used by the current model (GTA matDiffuseColor layers, excluding fixed layer 5)
    layers: Vec<u8>,
    /// carcols colour id per paint layer (index = layer)
    paint: [u16; 8],
    picker: Option<usize>,
    turntable: bool,
    wire: bool,
    grid: bool,
    search: String,
    tex_zoom: f32,
    tex_pan: Vec2,
    preview: Option<(Sel, egui::TextureHandle)>,
    toast: Option<(String, f64)>,
    loading: usize,
    opt: OptimiseState,
    logo: egui::TextureHandle,
    tx: Sender<Loaded>,
    rx: Receiver<Loaded>,
}

impl App {
    fn new(cc: &eframe::CreationContext<'_>, args: Vec<String>) -> Result<Self, String> {
        style(&cc.egui_ctx);
        let gl = cc.gl.as_ref().ok_or("OpenGL context unavailable")?;
        let cam = Cam { yaw: -0.9, pitch: 0.3, dist: 6.0, target: Vec3::ZERO };
        let (tx, rx) = channel();
        let mut app = App {
            files: vec![],
            sel: Sel::None,
            lod: 0,
            uploaded: None,
            renderer: Arc::new(Mutex::new(Renderer::new(gl)?)),
            cam,
            goal: cam,
            home: cam,
            radius: 1.0,
            floor: 0.0,
            footprint: (GVec2::ZERO, GVec2::ONE),
            stats: (0, 0, 0),
            layers: vec![],
            paint: [N, 28, 0, N, 156, N, N, N],
            picker: None,
            turntable: false,
            wire: false,
            grid: true,
            search: String::new(),
            tex_zoom: 1.0,
            tex_pan: Vec2::ZERO,
            preview: None,
            toast: None,
            loading: 0,
            opt: OptimiseState::default(),
            logo: {
                let icon = eframe::icon_data::from_png_bytes(ICON).map_err(|e| e.to_string())?;
                let img =
                    egui::ColorImage::from_rgba_unmultiplied([icon.width as usize, icon.height as usize], &icon.rgba);
                cc.egui_ctx.load_texture("logo", img, egui::TextureOptions::LINEAR)
            },
            tx,
            rx,
        };
        // textures first so models opened in the same batch resolve them immediately
        let mut paths: Vec<PathBuf> = shared_library().into_iter().filter(|p| p.exists()).collect();
        let mut opened: Vec<PathBuf> = args.into_iter().map(PathBuf::from).collect();
        opened.sort_by_key(|p| !p.extension().is_some_and(|e| e.eq_ignore_ascii_case("ytd")));
        paths.extend(opened);
        app.spawn_loads(paths, &cc.egui_ctx);
        Ok(app)
    }

    fn renderer(&self) -> MutexGuard<'_, Renderer> {
        lock(&self.renderer)
    }

    /// Parse files off the UI thread; results arrive on `rx` in completion order.
    fn spawn_loads(&mut self, paths: Vec<PathBuf>, ctx: &egui::Context) {
        for path in paths {
            self.loading += 1;
            let (tx, ctx) = (self.tx.clone(), ctx.clone());
            std::thread::spawn(move || {
                let name = file_name(&path);
                let result = std::fs::read(&path).map_err(|e| e.to_string()).and_then(|b| gta::load(&name, &b));
                let _ = tx.send(Loaded { name, path, result }); // receiver gone = app closing
                ctx.request_repaint();
            });
        }
    }

    fn receive(&mut self, gl: &glow::Context, now: f64) {
        while let Ok(Loaded { name, path, result }) = self.rx.try_recv() {
            self.loading -= 1;
            match result {
                Ok(asset) => {
                    let shared = shared_library().contains(&path);
                    let uploaded = self.renderer().add_textures(gl, &asset.textures);
                    if let Err(e) = uploaded {
                        self.toast = Some((format!("{name}: {e}"), now));
                    }
                    if shared {
                        // a model's own textures win over shared ones with the same name
                        for f in self.files.iter().filter(|f| !f.shared) {
                            let _ = self.renderer().add_textures(gl, &f.asset.textures);
                        }
                    }
                    let i = self.files.len();
                    let has_model = asset.drawables.iter().any(|d| d.lods.iter().any(|l| !l.is_empty()));
                    self.files.push(LoadedFile { name, path, asset, collapsed: shared, shared });
                    if has_model {
                        self.sel = Sel::Model(i, 0);
                    } else if self.sel == Sel::None && !shared {
                        self.sel = Sel::Tex(i, 0);
                    }
                }
                Err(e) => self.toast = Some((format!("{name}: {e}"), now)),
            }
        }
    }

    fn remove_file(&mut self, gl: &glow::Context, fi: usize) {
        let f = self.files.remove(fi);
        self.renderer().remove_textures(gl, &f.asset.textures);
        // other files may provide textures with the same names
        for other in &self.files {
            let _ = self.renderer().add_textures(gl, &other.asset.textures);
        }
        let _ = self.renderer().set_meshes(gl, &[], 1.0);
        self.sel = Sel::None;
        self.uploaded = None;
        self.preview = None;
    }

    fn sync_model(&mut self, gl: &glow::Context, now: f64) {
        let Sel::Model(f, d) = self.sel else { return };
        let lods = &self.files[f].asset.drawables[d].lods;
        if lods[self.lod].is_empty() {
            self.lod = lods.iter().position(|l| !l.is_empty()).unwrap_or(0);
        }
        if self.uploaded == Some((f, d, self.lod)) {
            return;
        }
        let new_model = self.uploaded.is_none_or(|u| (u.0, u.1) != (f, d));
        let meshes = &lods[self.lod];
        if new_model {
            // frame on the most detailed LOD so switching LODs keeps the camera still
            let (lo, hi) = bounds(lods.iter().find(|l| !l.is_empty()).unwrap_or(meshes));
            self.radius = ((hi - lo).length() * 0.5).max(0.05);
            self.floor = lo.z;
            let c = (lo + hi) * 0.5;
            self.footprint = (GVec2::new(c.x, c.y), GVec2::new(hi.x - lo.x, hi.y - lo.y) * 0.62 + self.radius * 0.08);
            self.home = Cam { yaw: -0.85, pitch: 0.28, dist: self.radius * 2.7, target: c };
            self.goal = self.home;
            self.cam = Cam { yaw: self.home.yaw - 0.5, dist: self.home.dist * 1.25, ..self.home };
        }
        let step = 10f32.powf((self.radius * 0.5).log10().floor()).max(0.01);
        let uploaded = self.renderer().set_meshes(gl, meshes, step);
        if let Err(e) = uploaded {
            self.toast = Some((e, now));
        }
        let (v, t) = counts(meshes);
        self.stats = (meshes.len(), v, t);
        let mut layers: Vec<u8> = meshes
            .iter()
            .filter(|m| matches!(m.mat, gta::Mat::Paint | gta::Mat::Livery) && m.shading.layer != 5)
            .map(|m| m.shading.layer)
            .collect();
        layers.sort_unstable();
        layers.dedup();
        self.layers = layers;
        self.uploaded = Some((f, d, self.lod));
    }

    fn shortcuts(&mut self, ctx: &egui::Context) {
        if ctx.egui_wants_keyboard_input() {
            return;
        }
        ctx.input(|i| {
            use egui::Key;
            if i.key_pressed(Key::F) || i.key_pressed(Key::Home) {
                self.goal = self.home;
            }
            if i.key_pressed(Key::W) {
                self.wire = !self.wire;
            }
            if i.key_pressed(Key::G) {
                self.grid = !self.grid;
            }
            if i.key_pressed(Key::T) || i.key_pressed(Key::Space) {
                self.turntable = !self.turntable;
            }
            for (k, l) in [(Key::Num1, 0), (Key::Num2, 1), (Key::Num3, 2), (Key::Num4, 3)] {
                if i.key_pressed(k) {
                    self.lod = l;
                }
            }
        });
    }

    fn sidebar(&mut self, ui: &mut egui::Ui, gl: &glow::Context) {
        ui.add_space(12.0);
        ui.add(
            egui::TextEdit::singleline(&mut self.search)
                .hint_text("Search")
                .desired_width(f32::INFINITY)
                .margin(Margin::symmetric(10, 6)),
        );
        ui.add_space(10.0);
        let q = self.search.to_ascii_lowercase();
        let mut remove = None;
        egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
            if self.files.is_empty() {
                ui.add_space(6.0);
                ui.label(RichText::new("No files open").color(MUTED));
            }
            for (fi, f) in self.files.iter_mut().enumerate() {
                let kind = if f.shared {
                    "SHARED".to_string()
                } else {
                    f.name.rsplit('.').next().unwrap_or("").to_ascii_uppercase()
                };
                let total = f.asset.drawables.len() + f.asset.textures.len();
                let (rect, head) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 26.0), Sense::click());
                let p = ui.painter();
                let chevron = rect.left_center() + Vec2::new(6.0, 0.0);
                let pts = if f.collapsed {
                    vec![chevron + Vec2::new(-2.0, -4.0), chevron + Vec2::new(2.0, 0.0), chevron + Vec2::new(-2.0, 4.0)]
                } else {
                    vec![chevron + Vec2::new(-4.0, -2.0), chevron + Vec2::new(0.0, 2.0), chevron + Vec2::new(4.0, -2.0)]
                };
                p.add(egui::Shape::line(pts, Stroke::new(1.4, MUTED)));
                let name_clip =
                    p.with_clip_rect(Rect::from_min_max(rect.min, Pos2::new(rect.right() - 80.0, rect.bottom())));
                name_clip.text(
                    rect.left_center() + Vec2::new(18.0, 0.0),
                    Align2::LEFT_CENTER,
                    &f.name,
                    FontId::proportional(13.0),
                    TEXT,
                );
                let badge = p.layout_no_wrap(kind, FontId::proportional(10.0), MUTED);
                let br = Rect::from_center_size(
                    rect.right_center() - Vec2::new(44.0, 0.0),
                    badge.size() + Vec2::new(10.0, 4.0),
                );
                p.rect(br, 5.0, Color32::TRANSPARENT, Stroke::new(1.0, LINE), egui::StrokeKind::Inside);
                p.galley(br.center() - badge.size() * 0.5, badge, MUTED);
                p.text(
                    rect.right_center() - Vec2::new(8.0, 0.0),
                    Align2::RIGHT_CENTER,
                    total.to_string(),
                    FontId::proportional(11.0),
                    FAINT,
                );
                if head.clicked() {
                    f.collapsed = !f.collapsed;
                }
                head.context_menu(|ui| {
                    if f.name.to_ascii_lowercase().ends_with(".ytd") {
                        let label =
                            if f.shared { "Stop loading on start" } else { "Use as shared textures (load on start)" };
                        if ui.button(label).clicked() {
                            f.shared = !f.shared;
                            set_shared(&f.path, f.shared);
                            ui.close();
                        }
                    }
                    if ui.button("Close file").clicked() {
                        remove = Some(fi);
                        ui.close();
                    }
                });
                if !f.collapsed {
                    for (di, d) in f.asset.drawables.iter().enumerate() {
                        if !q.is_empty() && !d.name.to_ascii_lowercase().contains(&q) {
                            continue;
                        }
                        let tris: usize = d.lods.iter().find(|l| !l.is_empty()).map_or(0, |l| counts(l).1);
                        if row(ui, self.sel == Sel::Model(fi, di), &d.name, &format!("{} tris", thousands(tris)), true)
                            .clicked()
                        {
                            self.sel = Sel::Model(fi, di);
                        }
                    }
                    for (ti, t) in f.asset.textures.iter().enumerate() {
                        if !q.is_empty() && !t.name.contains(&q) {
                            continue;
                        }
                        if row(ui, self.sel == Sel::Tex(fi, ti), &t.name, &format!("{}×{}", t.w, t.h), false).clicked()
                        {
                            self.sel = Sel::Tex(fi, ti);
                            self.tex_zoom = 1.0;
                            self.tex_pan = Vec2::ZERO;
                        }
                    }
                }
                ui.add_space(8.0);
            }
        });
        if let Some(fi) = remove {
            self.remove_file(gl, fi);
        }
    }

    fn viewport(&mut self, ui: &mut egui::Ui, dt: f32) {
        let rect = ui.max_rect();
        let resp = ui.allocate_rect(rect, Sense::click_and_drag());
        gradient(ui.painter(), rect);
        match self.sel {
            Sel::None => empty_state(ui, rect, self.loading),
            Sel::Tex(f, t) => self.texture_view(ui, rect, &resp, f, t),
            Sel::Model(f, d) => {
                let (dx, dy) = (resp.drag_delta().x, resp.drag_delta().y);
                let g = &mut self.goal;
                if resp.dragged_by(egui::PointerButton::Primary) && !ui.input(|i| i.modifiers.shift) {
                    g.yaw -= dx * 0.008;
                    g.pitch = (g.pitch + dy * 0.008).clamp(-1.5, 1.5);
                    self.turntable = false;
                }
                let (_, right, up) = self.cam.axes();
                if resp.dragged_by(egui::PointerButton::Secondary)
                    || resp.dragged_by(egui::PointerButton::Middle)
                    || (resp.dragged_by(egui::PointerButton::Primary) && ui.input(|i| i.modifiers.shift))
                {
                    let k = g.dist * 0.0016;
                    g.target += -right * dx * k + up * dy * k;
                }
                if resp.hovered() {
                    let (scroll, zoom) = ui.input(|i| (i.smooth_scroll_delta.y, i.zoom_delta()));
                    g.dist = (g.dist * (-scroll * 0.0022).exp() / zoom).clamp(self.radius * 0.08, self.radius * 40.0);
                }
                if resp.double_clicked() {
                    *g = self.home;
                }
                if self.turntable {
                    g.yaw += dt * 0.35;
                }
                let moving = self.cam.approach(&self.goal, 1.0 - (-dt * 16.0).exp());
                if moving || self.turntable {
                    ui.ctx().request_repaint();
                }

                let (fwd, _, _) = self.cam.axes();
                let c = &self.cam;
                let eye = c.target - fwd * c.dist;
                let aspect = rect.width() / rect.height().max(1.0);
                let proj = glam::camera::rh::proj::opengl::perspective(
                    36f32.to_radians(),
                    aspect,
                    c.dist * 0.02,
                    c.dist * 60.0,
                );
                let layer = |i: usize| Colour::by_id(self.paint[i]);
                let frame = render::Frame {
                    mvp: proj * glam::camera::rh::view::look_at_mat4(eye, c.target, Vec3::Z),
                    eye,
                    paints: std::array::from_fn(|i| if i == 5 { Vec3::splat(0.5) } else { srgb(layer(i).rgb) }),
                    finishes: std::array::from_fn(|i| if i == 5 { Finish::Metallic } else { layer(i).finish }),
                    floor: self.floor,
                    grid_fade: self.radius * 7.0,
                    center: self.footprint.0,
                    extent: self.footprint.1,
                    grid: self.grid,
                    wire: self.wire,
                };
                let renderer = self.renderer.clone();
                let cb = egui_glow::CallbackFn::new(move |_info, painter| lock(&renderer).paint(painter.gl(), &frame));
                ui.painter().add(egui::PaintCallback { rect, callback: Arc::new(cb) });

                let name = &self.files[f].asset.drawables[d].name;
                let (m, v, t) = self.stats;
                let p = ui.painter();
                p.text(
                    rect.left_top() + Vec2::new(20.0, 18.0),
                    Align2::LEFT_TOP,
                    name,
                    FontId::proportional(20.0),
                    TEXT,
                );
                p.text(
                    rect.left_top() + Vec2::new(20.0, 46.0),
                    Align2::LEFT_TOP,
                    format!("{} triangles   {} vertices   {m} meshes", thousands(t), thousands(v)),
                    FontId::proportional(12.0),
                    MUTED,
                );
                let toolbar = self.toolbar(ui, rect);
                self.palette(ui, rect, toolbar);
            }
        }
    }

    fn toolbar(&mut self, ui: &mut egui::Ui, rect: Rect) -> Rect {
        egui::Area::new(egui::Id::unique("toolbar"))
            .fixed_pos(Pos2::new(rect.center().x, rect.bottom() - 26.0))
            .pivot(Align2::CENTER_BOTTOM)
            .order(egui::Order::Foreground)
            .show(ui.ctx(), |ui| {
                pill().show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 4.0;
                        toggle(ui, &mut self.turntable, "Turntable", "T");
                        toggle(ui, &mut self.wire, "Wireframe", "W");
                        toggle(ui, &mut self.grid, "Grid", "G");
                        if ui.add(tool_button("Reset", false)).on_hover_text("Reset view  (F)").clicked() {
                            self.goal = self.home;
                        }
                        if !self.layers.is_empty() {
                            ui.add_space(6.0);
                            let (r, _) = ui.allocate_exact_size(Vec2::new(1.0, 20.0), Sense::hover());
                            ui.painter().rect_filled(r, 0.0, LINE);
                            ui.add_space(6.0);
                            for slot in self.layers.clone().into_iter().map(usize::from) {
                                let label = LAYER_NAMES[slot];
                                let c = Colour::by_id(self.paint[slot]);
                                let resp = paint_chip(ui, c, label, self.picker == Some(slot));
                                if resp.clicked() {
                                    self.picker = if self.picker == Some(slot) { None } else { Some(slot) };
                                }
                            }
                        }
                    });
                });
            })
            .response
            .rect
    }

    /// GTA carcols palette, grouped by finish like the in-game paint shop.
    fn palette(&mut self, ui: &mut egui::Ui, rect: Rect, toolbar: Rect) {
        let Some(slot) = self.picker else { return };
        let area = egui::Area::new(egui::Id::unique("palette"))
            .fixed_pos(Pos2::new(rect.center().x, rect.bottom() - 82.0))
            .pivot(Align2::CENTER_BOTTOM)
            .order(egui::Order::Foreground)
            .show(ui.ctx(), |ui| {
                pill().inner_margin(Margin::same(14)).show(ui, |ui| {
                    ui.set_width(452.0);
                    let cur = Colour::by_id(self.paint[slot]);
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(LAYER_NAMES[slot]).strong());
                        ui.label(RichText::new(colour_label(cur)).color(MUTED));
                    });
                    ui.add_space(6.0);
                    if ui.add(tool_button("Default (untinted)", self.paint[slot] == N)).clicked() {
                        self.paint[slot] = N;
                    }
                    ui.add_space(4.0);
                    for (finish, title) in [
                        (Finish::Metallic, "Metallic"),
                        (Finish::Matte, "Matte"),
                        (Finish::Metal, "Metals"),
                        (Finish::Chrome, "Chrome"),
                    ] {
                        ui.label(RichText::new(title).size(11.0).color(MUTED));
                        ui.horizontal_wrapped(|ui| {
                            ui.spacing_mut().item_spacing = Vec2::splat(3.0);
                            for c in COLOURS.iter().filter(|c| c.finish == finish) {
                                let (r, resp) = ui.allocate_exact_size(Vec2::splat(19.0), Sense::click());
                                let p = ui.painter();
                                if c.id == self.paint[slot] {
                                    p.circle_stroke(r.center(), 9.2, Stroke::new(1.6, ACCENT));
                                }
                                p.circle(
                                    r.center(),
                                    7.0,
                                    Color32::from_rgb(c.rgb[0], c.rgb[1], c.rgb[2]),
                                    Stroke::new(1.0, Color32::from_black_alpha(28)),
                                );
                                if resp.on_hover_text(format!("{}  #{}", c.name, c.id)).clicked() {
                                    self.paint[slot] = c.id;
                                }
                            }
                        });
                        ui.add_space(4.0);
                    }
                });
            });
        let at = ui.input(|i| i.pointer.interact_pos()).unwrap_or_default();
        let clicked_outside =
            ui.input(|i| i.pointer.any_pressed()) && !area.response.rect.contains(at) && !toolbar.contains(at);
        if clicked_outside || ui.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.picker = None;
        }
    }

    fn texture_view(&mut self, ui: &mut egui::Ui, rect: Rect, resp: &egui::Response, f: usize, t: usize) {
        let tex = &self.files[f].asset.textures[t];
        if self.preview.as_ref().is_none_or(|p| p.0 != self.sel) {
            self.preview = None;
        }
        let sel = self.sel;
        let (_, handle) = self.preview.get_or_insert_with(|| {
            let img = egui::ColorImage::from_rgba_unmultiplied([tex.w as usize, tex.h as usize], &tex.rgba);
            (sel, ui.ctx().load_texture(&tex.name, img, egui::TextureOptions::LINEAR))
        });
        if resp.hovered() {
            let (scroll, zoom) = ui.input(|i| (i.smooth_scroll_delta.y, i.zoom_delta()));
            self.tex_zoom = (self.tex_zoom * (scroll * 0.003).exp() * zoom).clamp(0.1, 32.0);
        }
        if resp.dragged() {
            self.tex_pan += resp.drag_delta();
        }
        if resp.double_clicked() {
            self.tex_zoom = 1.0;
            self.tex_pan = Vec2::ZERO;
        }
        let avail = rect.shrink(64.0);
        let fit = (avail.width() / tex.w as f32).min(avail.height() / tex.h as f32).min(4.0);
        let size = Vec2::new(tex.w as f32, tex.h as f32) * fit * self.tex_zoom;
        let img_rect = Rect::from_center_size(rect.center() + self.tex_pan, size);
        let p = ui.painter().with_clip_rect(rect);
        p.rect_filled(img_rect.expand(1.0).translate(Vec2::new(0.0, 6.0)), 4.0, Color32::from_black_alpha(14));
        checker(&p, img_rect);
        p.image(handle.id(), img_rect, Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), Color32::WHITE);
        p.rect_stroke(img_rect, 0.0, Stroke::new(1.0, LINE), egui::StrokeKind::Outside);
        p.text(rect.left_top() + Vec2::new(20.0, 18.0), Align2::LEFT_TOP, &tex.name, FontId::proportional(20.0), TEXT);
        p.text(
            rect.left_top() + Vec2::new(20.0, 46.0),
            Align2::LEFT_TOP,
            format!(
                "{} × {}   {}   {} mips   {:.0}%",
                tex.w,
                tex.h,
                tex.format,
                tex.levels,
                fit * self.tex_zoom * 100.0
            ),
            FontId::proportional(12.0),
            MUTED,
        );
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        let (now, dt) = ctx.input(|i| (i.time, i.stable_dt.min(0.1)));
        let gl = frame.gl().cloned().expect("renderer is forced to Glow in main()");
        let mut dropped: Vec<PathBuf> =
            ctx.input(|i| i.raw.dropped_files.iter().map(|f| f.path().to_path_buf()).collect());
        if !dropped.is_empty() {
            dropped.sort_by_key(|p| !p.extension().is_some_and(|e| e.eq_ignore_ascii_case("ytd")));
            self.spawn_loads(dropped, &ctx);
        }
        self.receive(&gl, now);
        self.sync_model(&gl, now);
        self.shortcuts(&ctx);

        egui::Panel::top("top")
            .exact_size(52.0)
            .frame(egui::Frame::new().fill(CARD).inner_margin(Margin::symmetric(16, 0)).stroke(Stroke::new(1.0, LINE)))
            .show(ui, |ui| {
                ui.horizontal_centered(|ui| {
                    logo(ui, &self.logo);
                    ui.label(RichText::new("Model Viewer").size(15.0).strong().color(TEXT));
                    ui.add_space(14.0);
                    if ui.add(tool_button("Open…", false)).on_hover_text("Open .ydr .yft .ydd .ytd").clicked()
                        && let Some(paths) = rfd::FileDialog::new()
                            .add_filter("GTA V resources", &["ydr", "yft", "ydd", "ytd"])
                            .pick_files()
                    {
                        self.spawn_loads(paths, &ctx);
                    }
                    if !self.files.is_empty()
                        && ui
                            .add(tool_button("Optimise", self.opt.open))
                            .on_hover_text("Shrink oversized textures for FiveM")
                            .clicked()
                    {
                        self.opt.open = !self.opt.open;
                    }
                    if self.loading > 0 {
                        ui.add_space(6.0);
                        ui.add(egui::Spinner::new().size(14.0).color(MUTED));
                        ui.label(RichText::new(format!("Loading {}", self.loading)).size(12.0).color(MUTED));
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if let Sel::Model(f, d) = self.sel {
                            segmented(ui, &mut self.lod, &self.files[f].asset.drawables[d].lods);
                        }
                    });
                });
            });

        egui::Panel::left("files")
            .default_size(272.0)
            .size_range(210.0..=440.0)
            .frame(egui::Frame::new().fill(BG).inner_margin(Margin::symmetric(12, 0)).stroke(Stroke::new(1.0, LINE)))
            .show(ui, |ui| {
                let footer = 30.0;
                let body = Rect::from_min_max(
                    ui.max_rect().min,
                    Pos2::new(ui.max_rect().right(), ui.max_rect().bottom() - footer),
                );
                ui.scope_builder(egui::UiBuilder::new().max_rect(body), |ui| self.sidebar(ui, &gl));
                let fr = Rect::from_min_max(
                    Pos2::new(ui.max_rect().left(), ui.max_rect().bottom() - footer),
                    ui.max_rect().max,
                );
                ui.scope_builder(egui::UiBuilder::new().max_rect(fr), |ui| {
                    ui.horizontal_centered(|ui| {
                        ui.label(RichText::new("built by").size(11.0).color(FAINT));
                        ui.hyperlink_to(RichText::new("nitech").size(11.0).color(MUTED), "https://nitech.dev");
                    });
                });
            });

        egui::CentralPanel::no_frame().show(ui, |ui| self.viewport(ui, dt));
        self.optimise_window(&ctx);

        if let Some((msg, t)) = &self.toast {
            if now - t > 6.0 {
                self.toast = None;
            } else {
                egui::Area::new(egui::Id::unique("toast"))
                    .anchor(Align2::CENTER_TOP, Vec2::new(0.0, 68.0))
                    .order(egui::Order::Tooltip)
                    .show(&ctx, |ui| {
                        pill().show(ui, |ui| ui.label(RichText::new(msg.as_str()).color(DANGER)));
                    });
                ctx.request_repaint_after(std::time::Duration::from_millis(500));
            }
        }
    }
}

/// (file name, Ok(Some(summary)) | Ok(None) = already optimal | Err(reason))
type OptResult = (String, Result<Option<String>, String>);

#[derive(Default)]
struct OptimiseState {
    open: bool,
    max_size: u32,
    keep_liveries: bool,
    initialised: bool,
    results: Vec<OptResult>,
    rx: Option<Receiver<OptResult>>,
    pending: usize,
}

fn mb(n: usize) -> String {
    if n >= 1 << 20 { format!("{:.1} MB", n as f64 / 1048576.0) } else { format!("{} KB", n.div_ceil(1024)) }
}

impl App {
    fn optimise_window(&mut self, ctx: &egui::Context) {
        let o = &mut self.opt;
        if !o.initialised {
            (o.max_size, o.keep_liveries, o.initialised) = (1024, true, true);
        }
        if let Some(rx) = &o.rx {
            while let Ok(r) = rx.try_recv() {
                o.pending -= 1;
                o.results.push(r);
            }
            if o.pending == 0 {
                o.rx = None;
            }
        }
        if !o.open {
            return;
        }
        let mut open = true;
        egui::Window::new("Optimise for FiveM")
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
            .frame(pill().inner_margin(Margin::same(18)).corner_radius(16))
            .show(ctx, |ui| {
                ui.set_width(420.0);
                ui.label(
                    RichText::new(
                        "Oversized textures lose their largest mip levels; nothing is re-encoded. Geometry stays \
                         bit-identical and every file is re-read and verified before it is saved. Originals are \
                         never overwritten.",
                    )
                    .color(MUTED)
                    .size(12.0),
                );
                ui.add_space(12.0);
                ui.horizontal(|ui| {
                    ui.label("Max texture size");
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        for size in [2048, 1024, 512] {
                            if ui.add(tool_button(&size.to_string(), o.max_size == size)).clicked() {
                                o.max_size = size;
                            }
                        }
                    });
                });
                ui.add_space(4.0);
                ui.checkbox(&mut o.keep_liveries, "Keep livery and sign textures at full resolution");
                ui.add_space(12.0);
                for f in &self.files {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(&f.name).color(TEXT));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            match o.results.iter().rev().find(|r| r.0 == f.name).map(|r| &r.1) {
                                Some(Ok(Some(msg))) => ui.label(RichText::new(msg).size(12.0).color(ACCENT)),
                                Some(Ok(None)) => ui.label(RichText::new("already optimal").size(12.0).color(MUTED)),
                                Some(Err(e)) => ui.label(RichText::new(e).size(12.0).color(DANGER)),
                                None => ui.label(
                                    RichText::new(
                                        std::fs::metadata(&f.path).map(|m| mb(m.len() as usize)).unwrap_or_default(),
                                    )
                                    .size(12.0)
                                    .color(FAINT),
                                ),
                            };
                        });
                    });
                }
                ui.add_space(14.0);
                ui.horizontal(|ui| {
                    if o.pending > 0 {
                        ui.add(egui::Spinner::new().size(14.0).color(MUTED));
                        ui.label(RichText::new(format!("Optimising {}", o.pending)).size(12.0).color(MUTED));
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let go = ui.add_enabled(o.pending == 0, tool_button("Save optimised copies…", true));
                        if go.clicked()
                            && let Some(dir) = rfd::FileDialog::new().set_title("Output folder").pick_folder()
                        {
                            let (tx, rx) = channel();
                            o.results.clear();
                            o.pending = self.files.len();
                            o.rx = Some(rx);
                            let opts = optimise::Options { max_size: o.max_size, keep_liveries: o.keep_liveries };
                            let jobs: Vec<(String, PathBuf)> =
                                self.files.iter().map(|f| (f.name.clone(), f.path.clone())).collect();
                            let ctx = ctx.clone();
                            std::thread::spawn(move || {
                                for (name, path) in jobs {
                                    let res = optimise_file(&name, &path, &dir, &opts);
                                    let _ = tx.send((name, res));
                                    ctx.request_repaint();
                                }
                            });
                        }
                    });
                });
            });
        o.open &= open;
    }
}

/// Optimise one file into `dir` (never over the source). `Ok(None)`: nothing to do.
fn optimise_file(name: &str, src: &Path, dir: &Path, opts: &optimise::Options) -> Result<Option<String>, String> {
    let out = dir.join(name);
    if std::fs::canonicalize(&out).ok() == std::fs::canonicalize(src).ok() {
        return Err("choose a different folder; originals are never overwritten".into());
    }
    let bytes = std::fs::read(src).map_err(|e| e.to_string())?;
    let Some((data, report)) = optimise::optimise(name, &bytes, opts)? else { return Ok(None) };
    std::fs::write(&out, &data).map_err(|e| e.to_string())?;
    Ok(Some(format!("{} → {}   {} textures", mb(report.before), mb(report.after), report.changes.len())))
}

fn config_dir() -> Option<PathBuf> {
    let env = |k: &str| std::env::var_os(k).map(PathBuf::from);
    let base = if cfg!(windows) {
        env("APPDATA")
    } else if cfg!(target_os = "macos") {
        env("HOME").map(|h| h.join("Library/Application Support"))
    } else {
        env("XDG_CONFIG_HOME").or_else(|| env("HOME").map(|h| h.join(".config")))
    };
    base.map(|b| b.join("gta-model-viewer"))
}

/// Paths of texture dictionaries loaded on every start (one per line in `shared.txt`).
fn shared_library() -> Vec<PathBuf> {
    config_dir()
        .and_then(|d| std::fs::read_to_string(d.join("shared.txt")).ok())
        .map(|s| s.lines().filter(|l| !l.trim().is_empty()).map(PathBuf::from).collect())
        .unwrap_or_default()
}

fn set_shared(path: &Path, on: bool) {
    let Some(dir) = config_dir() else { return };
    let mut list = shared_library();
    list.retain(|p| p != path);
    if on {
        list.push(path.to_path_buf());
    }
    let text: String = list.iter().map(|p| format!("{}\n", p.display())).collect();
    // shortcut: a failed write only loses the preference, never user data
    let _ = std::fs::create_dir_all(&dir).and_then(|_| std::fs::write(dir.join("shared.txt"), text));
}

/// A panic while painting must not take the whole viewer down with a poisoned lock.
fn lock(m: &Mutex<Renderer>) -> MutexGuard<'_, Renderer> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

fn srgb(c: [u8; 3]) -> Vec3 {
    Vec3::new(c[0] as f32, c[1] as f32, c[2] as f32) / 255.0
}

fn pill() -> egui::Frame {
    egui::Frame::new()
        .fill(Color32::from_white_alpha(235))
        .stroke(Stroke::new(1.0, Color32::from_black_alpha(18)))
        .corner_radius(14)
        .inner_margin(Margin::symmetric(8, 6))
        .shadow(egui::Shadow { offset: [0, 6], blur: 24, spread: 0, color: Color32::from_black_alpha(22) })
}

fn tool_button(text: &str, on: bool) -> egui::Button<'_> {
    egui::Button::new(RichText::new(text).size(12.5).color(if on { Color32::WHITE } else { TEXT }))
        .fill(if on { ACCENT } else { Color32::TRANSPARENT })
        .stroke(Stroke::NONE)
        .corner_radius(9)
        .min_size(Vec2::new(0.0, 26.0))
}

fn toggle(ui: &mut egui::Ui, v: &mut bool, text: &str, key: &str) {
    if ui.add(tool_button(text, *v)).on_hover_text(format!("{text}  ({key})")).clicked() {
        *v = !*v;
    }
}

fn colour_label(c: &Colour) -> String {
    if c.id == N { c.name.to_string() } else { format!("{}  #{}", c.name, c.id) }
}

fn paint_chip(ui: &mut egui::Ui, c: &Colour, label: &str, open: bool) -> egui::Response {
    let text = ui.painter().layout_no_wrap(c.name.to_string(), FontId::proportional(12.5), TEXT);
    let size = Vec2::new(text.size().x + 34.0, 26.0);
    let (r, resp) = ui.allocate_exact_size(size, Sense::click());
    let p = ui.painter();
    if open || resp.hovered() {
        p.rect_filled(r, 9.0, Color32::from_black_alpha(if open { 16 } else { 9 }));
    }
    let dot = r.left_center() + Vec2::new(14.0, 0.0);
    p.circle(
        dot,
        6.5,
        Color32::from_rgb(c.rgb[0], c.rgb[1], c.rgb[2]),
        Stroke::new(1.0, Color32::from_black_alpha(30)),
    );
    p.galley(Pos2::new(r.left() + 26.0, r.center().y - text.size().y * 0.5), text, TEXT);
    resp.on_hover_text(format!("{label} paint: {}", colour_label(c))).on_hover_cursor(egui::CursorIcon::PointingHand)
}

fn row(ui: &mut egui::Ui, selected: bool, name: &str, detail: &str, model: bool) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 28.0), Sense::click());
    let fill = if selected {
        ACCENT
    } else if resp.hovered() {
        Color32::from_black_alpha(9)
    } else {
        Color32::TRANSPARENT
    };
    let p = ui.painter();
    p.rect_filled(rect, 7.0, fill);
    let (fg, sub) = if selected { (Color32::WHITE, Color32::from_white_alpha(200)) } else { (TEXT, MUTED) };
    // glyph: filled dot for models, hollow square for textures
    let g = rect.left_center() + Vec2::new(20.0, 0.0);
    if model {
        p.circle_filled(g, 3.0, sub);
    } else {
        p.rect_stroke(
            Rect::from_center_size(g, Vec2::splat(6.0)),
            1.0,
            Stroke::new(1.0, sub),
            egui::StrokeKind::Inside,
        );
    }
    let sub_w = p.layout_no_wrap(detail.into(), FontId::proportional(11.0), sub).size().x;
    p.with_clip_rect(Rect::from_min_max(rect.min, Pos2::new(rect.right() - sub_w - 16.0, rect.bottom()))).text(
        rect.left_center() + Vec2::new(32.0, 0.0),
        Align2::LEFT_CENTER,
        name,
        FontId::proportional(13.0),
        fg,
    );
    p.text(rect.right_center() - Vec2::new(10.0, 0.0), Align2::RIGHT_CENTER, detail, FontId::proportional(11.0), sub);
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

fn segmented(ui: &mut egui::Ui, lod: &mut usize, lods: &[Vec<gta::Mesh>; 4]) {
    egui::Frame::new().fill(BG).corner_radius(9).inner_margin(Margin::same(2)).show(ui, |ui| {
        ui.spacing_mut().item_spacing.x = 2.0;
        // right_to_left layout: add in reverse so they read High..VLow
        for l in (0..4).rev() {
            let enabled = !lods[l].is_empty();
            let on = *lod == l;
            let text = RichText::new(LOD_NAMES[l]).size(12.0).color(if !enabled {
                FAINT
            } else if on {
                TEXT
            } else {
                MUTED
            });
            let btn = egui::Button::new(text)
                .fill(if on { CARD } else { Color32::TRANSPARENT })
                .stroke(if on { Stroke::new(1.0, LINE) } else { Stroke::NONE })
                .corner_radius(7)
                .min_size(Vec2::new(48.0, 24.0));
            if ui.add_enabled(enabled, btn).on_hover_text(format!("LOD {}  ({})", LOD_NAMES[l], l + 1)).clicked() {
                *lod = l;
            }
        }
    });
}

fn logo(ui: &mut egui::Ui, tex: &egui::TextureHandle) {
    ui.add(egui::Image::new((tex.id(), Vec2::splat(26.0))));
}

fn gradient(p: &egui::Painter, r: Rect) {
    let (top, bottom) = (Color32::from_rgb(0xFB, 0xFB, 0xFC), Color32::from_rgb(0xE6, 0xE7, 0xEB));
    let mut m = egui::Mesh::default();
    m.colored_vertex(r.left_top(), top);
    m.colored_vertex(r.right_top(), top);
    m.colored_vertex(r.right_bottom(), bottom);
    m.colored_vertex(r.left_bottom(), bottom);
    m.add_triangle(0, 1, 2);
    m.add_triangle(0, 2, 3);
    p.add(m);
}

fn empty_state(ui: &egui::Ui, rect: Rect, loading: usize) {
    let p = ui.painter();
    let c = rect.center() - Vec2::new(0.0, 30.0);
    let box_rect = Rect::from_center_size(c, Vec2::new(380.0, 200.0));
    p.rect(box_rect, 20.0, Color32::from_white_alpha(150), Stroke::new(1.0, LINE), egui::StrokeKind::Inside);
    let g = c - Vec2::new(0.0, 42.0);
    let s = 16.0;
    let hex: Vec<Pos2> = (0..6)
        .map(|i| {
            let a = std::f32::consts::FRAC_PI_3 * i as f32 - std::f32::consts::FRAC_PI_2;
            g + Vec2::new(a.cos(), a.sin()) * s
        })
        .collect();
    let st = Stroke::new(1.5, MUTED);
    p.add(egui::Shape::closed_line(hex.clone(), st));
    for i in [1, 3, 5] {
        p.line_segment([g, hex[i]], st);
    }
    let title = if loading > 0 { "Loading…" } else { "Drop GTA V files here" };
    p.text(c + Vec2::new(0.0, 6.0), Align2::CENTER_CENTER, title, FontId::proportional(18.0), TEXT);
    p.text(
        c + Vec2::new(0.0, 34.0),
        Align2::CENTER_CENTER,
        ".ydr   .yft   .ydd   .ytd",
        FontId::proportional(13.0),
        MUTED,
    );
    p.text(
        c + Vec2::new(0.0, 58.0),
        Align2::CENTER_CENTER,
        "Drop a .ytd with a model to apply its textures",
        FontId::proportional(11.5),
        FAINT,
    );
}

fn checker(p: &egui::Painter, r: Rect) {
    let n = 12.0;
    let clip = p.with_clip_rect(r.intersect(p.clip_rect()));
    clip.rect_filled(r, 0.0, Color32::WHITE);
    let vis = r.intersect(p.clip_rect());
    let (x0, y0) = (
        r.left() + ((vis.left() - r.left()) / (2.0 * n)).floor() * 2.0 * n,
        r.top() + ((vis.top() - r.top()) / n).floor() * n,
    );
    let mut y = y0;
    while y < vis.bottom() {
        let row = ((y - r.top()) / n).round() as i32;
        let mut x = x0 + if row % 2 == 0 { 0.0 } else { n };
        while x < vis.right() {
            clip.rect_filled(Rect::from_min_size(Pos2::new(x, y), Vec2::splat(n)), 0.0, Color32::from_gray(238));
            x += 2.0 * n;
        }
        y += n;
    }
}

fn style(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    let candidates = [
        "/System/Library/Fonts/SFNS.ttf",
        "C:\\Windows\\Fonts\\segoeui.ttf",
        "/usr/share/fonts/truetype/inter/Inter-Regular.ttf",
        "/usr/share/fonts/opentype/inter/Inter-Regular.otf",
        "/usr/share/fonts/inter/Inter-Regular.otf",
        "/usr/share/fonts/truetype/cantarell/Cantarell-Regular.otf",
    ];
    if let Some(data) = candidates.iter().find_map(|p| std::fs::read(p).ok()) {
        fonts.font_data.insert("ui".into(), Arc::new(egui::FontData::from_owned(data)));
        fonts.families.entry(egui::FontFamily::Proportional).or_default().insert(0, "ui".into());
    }
    ctx.set_fonts(fonts);

    ctx.set_theme(egui::Theme::Light);
    ctx.all_styles_mut(|s| {
        let v = &mut s.visuals;
        v.panel_fill = BG;
        v.window_fill = CARD;
        v.extreme_bg_color = CARD;
        v.override_text_color = Some(TEXT);
        v.selection.bg_fill = ACCENT.gamma_multiply(0.25);
        v.selection.stroke = Stroke::new(1.0, ACCENT);
        v.hyperlink_color = MUTED;
        v.text_cursor.stroke = Stroke::new(1.5, ACCENT);
        for w in [&mut v.widgets.inactive, &mut v.widgets.hovered, &mut v.widgets.active, &mut v.widgets.noninteractive]
        {
            w.corner_radius = CornerRadius::same(8);
        }
        v.widgets.inactive.weak_bg_fill = CARD;
        v.widgets.inactive.bg_fill = CARD;
        v.widgets.inactive.bg_stroke = Stroke::new(1.0, LINE);
        v.widgets.inactive.fg_stroke = Stroke::new(1.0, TEXT);
        v.widgets.hovered.weak_bg_fill = Color32::from_rgb(0xEE, 0xEE, 0xF1);
        v.widgets.hovered.bg_stroke = Stroke::NONE;
        v.widgets.hovered.fg_stroke = Stroke::new(1.0, TEXT);
        v.widgets.hovered.expansion = 0.0;
        v.widgets.active.weak_bg_fill = Color32::from_rgb(0xE5, 0xE5, 0xEA);
        v.widgets.active.fg_stroke = Stroke::new(1.0, TEXT);
        v.widgets.active.expansion = 0.0;
        v.widgets.noninteractive.bg_stroke = Stroke::new(1.0, LINE);
        v.popup_shadow = egui::Shadow { offset: [0, 6], blur: 20, spread: 0, color: Color32::from_black_alpha(25) };
        s.spacing.button_padding = Vec2::new(11.0, 5.0);
        s.spacing.item_spacing = Vec2::new(8.0, 2.0);
        s.text_styles.insert(egui::TextStyle::Body, FontId::proportional(13.0));
        s.text_styles.insert(egui::TextStyle::Button, FontId::proportional(13.0));
    });
}

#[cfg(test)]
mod tests {
    #[test]
    fn thousands_separator() {
        assert_eq!(super::thousands(81638), "81,638");
        assert_eq!(super::thousands(999), "999");
        assert_eq!(super::thousands(1_000_000), "1,000,000");
    }
}
