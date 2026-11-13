//! GTA V (gen8 / legacy + FiveM) drawable, fragment and texture dictionary parsing.
//! Struct offsets follow CodeWalker's Drawable.cs / Frag.cs / Texture.cs.
use crate::rsc::Rsc;
use glam::{Mat3, Mat4, Quat, Vec3, Vec4};
use std::collections::HashSet;

const ROOT: u64 = 0x5000_0000;
const MAX: u16 = 4096;

/// Surface class; drives which GTA shading path the viewer uses.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Mat {
    #[default]
    Default,
    /// carcols paint layer chosen by `matDiffuseColor` = (2, layer, layer), see [`Shading::layer`]
    Paint,
    Glass,
    Tire,
    Emissive,
}

/// Per-material GTA shader parameters (names and defaults as in Sollumz's Shaders.xml).
#[derive(Clone, Debug, PartialEq)]
pub struct Shading {
    /// DiffuseSampler2 / DiffuseExtraSampler: second layer blended over the first by its alpha (liveries)
    pub tex2: Option<String>,
    pub bump: Option<String>,
    pub spec: Option<String>,
    /// vehicle paint layer 1..=7 (Primary, Secondary, Pearlescent, Wheel, Default, Trim, Dash); 0 = none
    pub layer: u8,
    pub diffuse_color: [f32; 3],
    pub bumpiness: f32,
    pub spec_intensity: f32,
    pub spec_falloff: f32,
    pub spec_fresnel: f32,
    pub spec_mask: [f32; 3],
    pub emissive: f32,
    /// rage render bucket: 0 opaque, 1 alpha, 2 decal, 3 cutout
    pub bucket: u8,
}

impl Default for Shading {
    fn default() -> Self {
        Shading {
            tex2: None,
            bucket: 0,
            bump: None,
            spec: None,
            layer: 0,
            diffuse_color: [1.0; 3],
            bumpiness: 1.0,
            spec_intensity: 0.0,
            spec_falloff: 100.0,
            spec_fresnel: 0.75,
            spec_mask: [1.0, 0.0, 0.0],
            emissive: 0.0,
        }
    }
}

#[derive(Clone, Default)]
struct Shader {
    tex: Option<String>,
    mat: Mat,
    shading: Shading,
}

/// Interleaved vertices: pos.xyz, normal.xyz, uv.xy, tangent.xyzw (model space, Z up).
/// pos.xyz, normal.xyz, uv.xy, tangent.xyzw, colour0.rgba (r = natural ambient, g = artificial ambient)
pub const STRIDE: usize = 16;

pub struct Mesh {
    pub verts: Vec<f32>,
    pub idx: Vec<u32>,
    pub tex: Option<String>,
    pub mat: Mat,
    pub shading: Shading,
}

fn shader_mat(name_hash: u32) -> Mat {
    let is = |names: &[&str]| names.iter().any(|n| joaat(n) == name_hash);
    if is(&[
        "vehicle_vehglass",
        "vehicle_vehglass_inner",
        "glass",
        "glass_pv",
        "glass_env",
        "glass_spec",
        "glass_emissive",
    ]) {
        Mat::Glass
    } else if is(&["vehicle_tire", "vehicle_tire_emissive"]) {
        Mat::Tire
    } else if is(&[
        // CodeWalker's emissive shader list (Renderable.cs)
        "normal_spec_emissive",
        "normal_spec_reflect_emissivenight",
        "normal_spec_reflect_emissivenight_alpha",
        "emissive",
        "emissive_clip",
        "emissive_speclum",
        "emissive_tnt",
        "emissivenight",
        "emissivenight_geomnightonly",
        "emissivestrong",
        "emissive_alpha",
        "emissive_alpha_tnt",
        "emissive_additive_alpha",
        "emissivenight_alpha",
        "emissivestrong_alpha",
        "decal_emissive_only",
        "decal_emissivenight_only",
    ]) {
        Mat::Emissive
    } else {
        Mat::Default
    }
}

pub struct Drawable {
    pub name: String,
    pub lods: [Vec<Mesh>; 4],
}

pub struct Texture {
    pub name: String,
    pub w: u32,
    pub h: u32,
    pub format: &'static str,
    pub levels: u8,
    pub rgba: Vec<u8>,
}

pub struct Asset {
    pub drawables: Vec<Drawable>,
    pub textures: Vec<Texture>,
}

pub fn joaat(s: &str) -> u32 {
    let mut h: u32 = 0;
    for c in s.bytes() {
        h = h.wrapping_add(c.to_ascii_lowercase() as u32);
        h = h.wrapping_add(h << 10);
        h ^= h >> 6;
    }
    h = h.wrapping_add(h << 3);
    h ^= h >> 11;
    h.wrapping_add(h << 15)
}

pub fn load(file_name: &str, bytes: &[u8]) -> Result<Asset, String> {
    let r = Rsc::load(bytes)?;
    let lower = file_name.to_ascii_lowercase();
    let (stem, ext) = lower.rsplit_once('.').unwrap_or((&lower, ""));
    let gen9 = match ext {
        "ytd" => r.version == 5,
        "ydr" | "ydd" => matches!(r.version, 154 | 159),
        "yft" => matches!(r.version, 171 | 172),
        _ => false,
    };
    if gen9 {
        return Err("GTA V Enhanced (gen9) resources are not supported".into());
    }
    let mut p = Parser { r: &r, textures: Vec::new(), seen_txd: HashSet::new() };
    let mut drawables = Vec::new();
    match ext {
        "ytd" => p.txd(ROOT),
        "ydr" => drawables.push(p.drawable(ROOT, stem)),
        "ydd" => {
            let (hp, dp, n) = (r.u64(ROOT + 0x20), r.u64(ROOT + 0x30), r.u16(ROOT + 0x38).min(MAX) as u64);
            for i in 0..n {
                let d = r.u64(dp + 8 * i);
                if d != 0 {
                    let fallback = format!("0x{:08X}", r.u32(hp + 4 * i));
                    drawables.push(p.drawable(d, &fallback));
                }
            }
        }
        "yft" => drawables.push(p.fragment(stem)),
        _ => return Err(format!("unsupported extension .{ext}")),
    }
    let textures = p.textures;
    if drawables.iter().all(|d| d.lods.iter().all(|l| l.is_empty())) && textures.is_empty() {
        return Err("no geometry or textures found".into());
    }
    Ok(Asset { drawables, textures })
}

struct Parser<'a> {
    r: &'a Rsc,
    textures: Vec<Texture>,
    seen_txd: HashSet<u64>,
}

impl Parser<'_> {
    fn drawable(&mut self, d: u64, fallback: &str) -> Drawable {
        let name = self.r.cstr(self.r.u64(d + 0xA8));
        let shaders = self.shaders(d);
        let bones = self.bones(d);
        Drawable {
            name: if name.is_empty() { fallback.into() } else { name },
            lods: self.lods(d, &shaders, &bones, None),
        }
    }

    fn fragment(&mut self, stem: &str) -> Drawable {
        let r = self.r;
        let fd = r.u64(ROOT + 0x30);
        let shaders = self.shaders(fd);
        let pose = self.frag_pose();
        let bones = if pose.is_empty() { self.bones(fd) } else { pose };
        let mut lods = self.lods(fd, &shaders, &bones, None);

        // Physics children: wheels, doors, bumpers etc. carry their own drawables.
        let plg = r.u64(ROOT + 0xF0);
        let lod1 = if plg != 0 { r.u64(plg + 0x10) } else { 0 };
        if lod1 != 0 {
            const FRONT: [u16; 2] = [27922, 26418];
            const REAR: [u16; 8] = [29921, 29922, 29923, 27902, 5857, 5858, 5859, 26398];
            const RIGHT: [u16; 5] = [26418, 5857, 5858, 5859, 26398];
            let offset = Vec3::from(r.vec3(lod1 + 0x30)).extend(0.0);
            let (cp, cn, ft) = (r.u64(lod1 + 0xD0), r.u8(lod1 + 0x11D) as u64, r.u64(lod1 + 0x100));
            let has_models = |d: u64| {
                d != 0 && {
                    let l = r.u64(d + 0x50);
                    l != 0 && r.u16(l + 8) > 0
                }
            };
            let children: Vec<(u16, u64)> = (0..cn)
                .map(|i| r.u64(cp + 8 * i))
                .filter(|&c| c != 0)
                .map(|c| (r.u16(c + 0x12), r.u64(c + 0xA0)))
                .collect();
            let find = |tags: &[u16]| children.iter().find(|(t, d)| tags.contains(t) && has_models(*d)).map(|c| c.1);
            let (wheel_f, wheel_r) = (find(&FRONT), find(&REAR));
            let ft_count = if ft != 0 { r.u32(ft + 0x10) as u64 } else { 0 };
            for (ci, &(tag, d1)) in children.iter().enumerate() {
                let src = if FRONT.contains(&tag) {
                    wheel_f.or(wheel_r)
                } else if REAR.contains(&tag) {
                    wheel_r.or(wheel_f)
                } else {
                    Some(d1).filter(|&d| has_models(d))
                };
                let Some(src) = src else { continue };
                let mut m = Mat4::IDENTITY;
                if (ci as u64) < ft_count {
                    let mut a = [0f32; 16];
                    for (k, v) in a.iter_mut().enumerate() {
                        *v = r.f32(ft + 0x20 + 64 * ci as u64 + 4 * k as u64);
                    }
                    m = Mat4::from_cols_array(&a); // row-major row-vector == column-major column-vector
                    m.w_axis += offset;
                }
                if RIGHT.contains(&tag) {
                    m.x_axis = Vec4::new(-1.0, 0.0, 0.0, 0.0);
                    m.y_axis = Vec4::new(0.0, 1.0, 0.0, 0.0);
                    m.z_axis = Vec4::new(0.0, 0.0, -1.0, 0.0);
                }
                let sh = if r.u64(src + 0x10) == 0 { shaders.clone() } else { self.shaders(src) };
                for (l, meshes) in self.lods(src, &sh, &[], Some(m)).into_iter().enumerate() {
                    lods[l].extend(meshes);
                }
            }
        }
        let name = r.cstr(r.u64(ROOT + 0x58)).trim_start_matches("pack:/").to_string();
        Drawable { name: if name.is_empty() { stem.into() } else { name }, lods }
    }

    /// Default model-space bone pose stored on the fragment (3x4 rows).
    fn frag_pose(&self) -> Vec<Mat4> {
        let r = self.r;
        let bt = r.u64(ROOT + 0xA8);
        if bt == 0 {
            return vec![];
        }
        (0..r.u8(bt + 0x10) as u64)
            .map(|i| {
                let p = bt + 0x20 + 48 * i;
                let row = |k: u64| Vec4::new(r.f32(p + k), r.f32(p + k + 4), r.f32(p + k + 8), r.f32(p + k + 12));
                let (a, b, c) = (row(0), row(16), row(32));
                Mat4::from_cols(
                    Vec4::new(a.x, b.x, c.x, 0.0),
                    Vec4::new(a.y, b.y, c.y, 0.0),
                    Vec4::new(a.z, b.z, c.z, 0.0),
                    Vec4::new(a.w, b.w, c.w, 1.0),
                )
            })
            .collect()
    }

    /// Model-space bone transforms from the skeleton's local TRS chain.
    fn bones(&self, d: u64) -> Vec<Mat4> {
        let r = self.r;
        let sk = r.u64(d + 0x18);
        if sk == 0 {
            return vec![];
        }
        let (bp, n) = (r.u64(sk + 0x20), r.u16(sk + 0x5E).min(MAX) as usize);
        let mut world: Vec<Mat4> = Vec::with_capacity(n);
        for i in 0..n {
            let b = bp + 0x50 * i as u64;
            let q = Quat::from_xyzw(r.f32(b), r.f32(b + 4), r.f32(b + 8), r.f32(b + 12));
            let q = if q.length_squared() > 1e-6 { q.normalize() } else { Quat::IDENTITY };
            let s = Vec3::from(r.vec3(b + 0x20));
            let s = if s.abs().min_element() < 1e-6 { Vec3::ONE } else { s };
            let local = Mat4::from_scale_rotation_translation(s, q, Vec3::from(r.vec3(b + 0x10)));
            let parent = r.i16(b + 0x32);
            world.push(if parent >= 0 && (parent as usize) < i { world[parent as usize] * local } else { local });
        }
        world
    }

    /// Diffuse texture name per shader. Also collects the embedded texture dictionary.
    fn shaders(&mut self, d: u64) -> Vec<Shader> {
        let r = self.r;
        let sg = r.u64(d + 0x10);
        if sg == 0 {
            return vec![];
        }
        self.txd(r.u64(sg + 8));
        let (sp, n) = (r.u64(sg + 0x10), r.u16(sg + 0x18).min(MAX) as u64);
        (0..n).map(|i| shader(r, r.u64(sp + 8 * i))).collect()
    }

    fn txd(&mut self, t: u64) {
        if t == 0 || !self.seen_txd.insert(t) {
            return;
        }
        let r = self.r;
        let (tp, n) = (r.u64(t + 0x30), r.u16(t + 0x38).min(MAX) as u64);
        let ptrs: Vec<u64> = (0..n).map(|i| r.u64(tp + 8 * i)).collect();
        use rayon::prelude::*;
        self.textures.par_extend(ptrs.into_par_iter().filter_map(|p| read_texture(r, p)));
    }

    fn lods(&self, d: u64, shaders: &[Shader], bones: &[Mat4], over: Option<Mat4>) -> [Vec<Mesh>; 4] {
        let r = self.r;
        let mut lods: [Vec<Mesh>; 4] = Default::default();
        for (l, out) in lods.iter_mut().enumerate() {
            let lp = r.u64(d + 0x50 + 8 * l as u64);
            if lp == 0 {
                continue;
            }
            let (list, cnt) = (r.u64(lp), r.u16(lp + 8).min(MAX) as u64);
            for mi in 0..cnt {
                let m = r.u64(list + 8 * mi);
                if m == 0 {
                    continue;
                }
                let (gp, gc, sm, skb) =
                    (r.u64(m + 8), r.u16(m + 0x10).min(MAX) as u64, r.u64(m + 0x20), r.u32(m + 0x28));
                let skinned = (skb >> 8) & 0xFF != 0;
                let bone = (skb >> 24) as usize;
                let xf = over.unwrap_or(if !skinned && bone < bones.len() { bones[bone] } else { Mat4::IDENTITY });
                for gi in 0..gc {
                    let sh = shaders.get(r.u16(sm + 2 * gi) as usize).cloned().unwrap_or_default();
                    if let Some(mesh) = geometry(r, r.u64(gp + 8 * gi), xf, sh) {
                        out.push(mesh);
                    }
                }
            }
        }
        lods
    }
}

/// Reads a ShaderFX: samplers by name, vector parameters by name, paint layer from matDiffuseColor.
fn shader(r: &Rsc, s: u64) -> Shader {
    if s == 0 {
        return Shader::default();
    }
    let (pp, n) = (r.u64(s), r.u8(s + 0x10) as u64);
    let mut data = 0;
    let mut params = vec![];
    for i in 0..n {
        let (t, dp) = (r.u8(pp + 16 * i), r.u64(pp + 16 * i + 8));
        params.push((i, t, dp));
        data += 16 * t as u64;
    }
    let hp = pp + 16 * n + data;
    let hash = |i: u64| r.u32(hp + 4 * i);
    let tex_named = |want: &str| {
        params
            .iter()
            .find(|&&(i, t, dp)| t == 0 && dp != 0 && hash(i) == joaat(want))
            .map(|&(_, _, dp)| r.cstr(r.u64(dp + 0x28)).to_ascii_lowercase())
            .filter(|n| !n.is_empty() && n != "blank") // CodeWalker skips the "blank" placeholder
    };
    let vec = |want: &str| {
        params
            .iter()
            .find(|&&(i, t, dp)| t > 0 && dp != 0 && hash(i) == joaat(want))
            .map(|&(_, _, dp)| [r.f32(dp), r.f32(dp + 4), r.f32(dp + 8)])
    };
    let mut tex = ["diffusesampler", "platebgsampler", "texturesampler_layer0"].iter().find_map(|w| tex_named(w));
    if tex.is_none() {
        // terrain / prop shaders with unusual sampler names: first sampler that is not a utility map
        let skip: Vec<u32> = [
            "bumpsampler",
            "specsampler",
            "detailsampler",
            "normalsampler",
            "dirtsampler",
            "damagesampler",
            "diffusesampler2",
        ]
        .iter()
        .map(|s| joaat(s))
        .collect();
        tex = params
            .iter()
            .filter(|&&(i, t, dp)| t == 0 && dp != 0 && !skip.contains(&hash(i)))
            .map(|&(_, _, dp)| r.cstr(r.u64(dp + 0x28)).to_ascii_lowercase())
            .find(|n| !n.is_empty() && n != "blank");
    }
    let d = Shading::default();
    let mut sh = Shading {
        tex2: tex_named("diffusesampler2").or_else(|| tex_named("diffuseextrasampler")),
        bucket: r.u8(s + 0x11),
        bump: tex_named("bumpsampler").or_else(|| tex_named("platebgbumpsampler")),
        spec: tex_named("specsampler"),
        diffuse_color: vec("matdiffusecolor").unwrap_or(d.diffuse_color),
        bumpiness: vec("bumpiness").map_or(d.bumpiness, |v| v[0]),
        spec_intensity: vec("specularintensitymult").map_or(d.spec_intensity, |v| v[0]),
        spec_falloff: vec("specularfalloffmult").map_or(d.spec_falloff, |v| v[0]),
        spec_fresnel: vec("specularfresnel").map_or(d.spec_fresnel, |v| v[0]),
        spec_mask: vec("specmapintmask").unwrap_or(d.spec_mask),
        emissive: vec("emissivemultiplier").map_or(d.emissive, |v| v[0]),
        layer: 0,
    };
    // GTA: matDiffuseColor = (2, n, n) selects carcols paint layer n
    let [x, y, z] = sh.diffuse_color;
    let mut mat = shader_mat(r.u32(s + 8));
    if (x - 2.0).abs() < 1e-3 && (y - z).abs() < 1e-3 && (1.0..=7.0).contains(&y) {
        sh.layer = y.round() as u8;
        mat = Mat::Paint;
    }
    Shader { tex, mat, shading: sh }
}

fn half(h: u16) -> f32 {
    let (s, e, m) = (h >> 15, ((h >> 10) & 0x1F) as i32, (h & 0x3FF) as f32);
    let v = match e {
        0 => m * 2f32.powi(-24),
        31 => f32::NAN,
        _ => (1.0 + m / 1024.0) * 2f32.powi(e - 15),
    };
    if s == 1 { -v } else { v }
}

fn comp_size(t: u8) -> usize {
    match t {
        1 | 2 | 8 | 9 | 10 => 4,
        3 | 5 => 8,
        6 => 12,
        7 => 16,
        _ => 0,
    }
}

fn comp(b: &[u8], t: u8) -> [f32; 4] {
    let f = |i: usize| f32::from_le_bytes(b[i..i + 4].try_into().unwrap());
    let h = |i: usize| half(u16::from_le_bytes([b[i], b[i + 1]]));
    match t {
        1 => [h(0), h(2), 0.0, 0.0],
        2 => [f(0), 0.0, 0.0, 0.0],
        3 => [h(0), h(2), h(4), h(6)],
        5 => [f(0), f(4), 0.0, 0.0],
        6 => [f(0), f(4), f(8), 0.0],
        7 => [f(0), f(4), f(8), f(12)],
        8 => [b[0] as f32, b[1] as f32, b[2] as f32, b[3] as f32],
        9 => [b[0] as f32 / 255.0, b[1] as f32 / 255.0, b[2] as f32 / 255.0, b[3] as f32 / 255.0],
        10 => [0, 1, 2, 3].map(|i| (b[i] as i8) as f32 / 127.0),
        _ => [0.0; 4],
    }
}

fn geometry(r: &Rsc, g: u64, xf: Mat4, sh: Shader) -> Option<Mesh> {
    if g == 0 {
        return None;
    }
    let (vb, ib) = (r.u64(g + 0x18), r.u64(g + 0x38));
    let vcount = r.u32(vb + 0x18) as usize;
    let data = match r.u64(vb + 0x10) {
        0 => r.u64(vb + 0x20),
        p => p,
    };
    let info = r.u64(vb + 0x30);
    let (flags, types) = (r.u32(info), r.u64(info + 8));
    let mut offs = [None; 16];
    let mut o = 0;
    for (i, slot) in offs.iter_mut().enumerate() {
        let t = ((types >> (4 * i)) & 0xF) as u8;
        if flags & (1 << i) != 0 {
            *slot = Some((o, t));
            o += comp_size(t);
        }
    }
    let stride = match r.u16(vb + 8) as usize {
        0 => o,
        s => s,
    };
    let (pos, nrm, uv, tan, col) = (offs[0]?, offs[3], offs[6], offs[14], offs[4]);
    if stride == 0 || vcount == 0 || pos.0 + comp_size(pos.1) > stride {
        return None;
    }
    let raw = r.bytes(data, stride * vcount)?;
    let nmat = Mat3::from_mat4(xf).inverse().transpose();
    let mut verts = Vec::with_capacity(vcount * STRIDE);
    for v in raw.chunks_exact(stride) {
        let get = |c: Option<(usize, u8)>| c.filter(|c| c.0 + comp_size(c.1) <= stride).map(|(o, t)| comp(&v[o..], t));
        let p = get(Some(pos))?;
        let p = xf.transform_point3(Vec3::new(p[0], p[1], p[2]));
        let n = get(nrm).map_or(Vec3::Z, |n| (nmat * Vec3::new(n[0], n[1], n[2])).normalize_or(Vec3::Z));
        let t = get(uv).unwrap_or([0.0; 4]);
        let tg = get(tan).map_or([1.0, 0.0, 0.0, 1.0], |t| {
            let v = (Mat3::from_mat4(xf) * Vec3::new(t[0], t[1], t[2])).normalize_or(Vec3::X);
            [v.x, v.y, v.z, if t[3] < 0.0 { -1.0 } else { 1.0 }]
        });
        let c = get(col).unwrap_or([1.0, 0.0, 0.0, 1.0]);
        verts.extend_from_slice(&[
            p.x, p.y, p.z, n.x, n.y, n.z, t[0], t[1], tg[0], tg[1], tg[2], tg[3], c[0], c[1], c[2], c[3],
        ]);
    }
    let icount = r.u32(ib + 8) as usize;
    let ib_raw = r.bytes(r.u64(ib + 0x10), icount * 2)?;
    let idx: Vec<u32> = ib_raw
        .as_chunks::<6>()
        .0
        .iter()
        .filter_map(|t| {
            let i = [0, 2, 4].map(|k| u16::from_le_bytes([t[k], t[k + 1]]) as u32);
            i.iter().all(|&i| (i as usize) < vcount).then_some(i)
        })
        .flatten()
        .collect();
    (!idx.is_empty()).then_some(Mesh { verts, idx, tex: sh.tex, mat: sh.mat, shading: sh.shading })
}

fn read_texture(r: &Rsc, x: u64) -> Option<Texture> {
    if x == 0 {
        return None;
    }
    let name = r.cstr(r.u64(x + 0x28)).to_ascii_lowercase();
    let (w, h) = (r.u16(x + 0x50) as usize, r.u16(x + 0x52) as usize);
    let (stride, fmt, levels, dp) = (r.u16(x + 0x56) as usize, r.u32(x + 0x58), r.u8(x + 0x5D), r.u64(x + 0x70));
    if w == 0 || h == 0 || w > 16384 || h > 16384 {
        return None;
    }
    let blocks = w.div_ceil(4) * h.div_ceil(4);
    let mut px = vec![0u32; w * h];
    type Dec = fn(&[u8], usize, usize, &mut [u32]) -> Result<(), &'static str>;
    let bc = |f: Dec, bs: usize, px: &mut [u32]| r.bytes(dp, blocks * bs).and_then(|d| f(d, w, h, px).ok());
    use texture2ddecoder::*;
    let format = match fmt {
        0x31545844 => bc(decode_bc1, 8, &mut px).map(|_| "DXT1"),
        0x33545844 => bc(decode_bc2, 16, &mut px).map(|_| "DXT3"),
        0x35545844 => bc(decode_bc3, 16, &mut px).map(|_| "DXT5"),
        0x31495441 => bc(decode_bc4, 8, &mut px).map(|_| "ATI1"),
        0x32495441 => bc(decode_bc5, 16, &mut px).map(|_| "ATI2"),
        0x20374342 => bc(decode_bc7, 16, &mut px).map(|_| "BC7"),
        _ => None,
    };
    let rgba: Vec<u8> = if format.is_some() {
        px.iter()
            .flat_map(|p| {
                let [b, g, r, a] = p.to_le_bytes();
                [r, g, b, a]
            })
            .collect()
    } else {
        let bpp = match fmt {
            21 | 22 | 32 => 4,
            25 => 2,
            28 | 50 => 1,
            _ => return None,
        };
        let pitch = if stride >= w * bpp { stride } else { w * bpp };
        let d = r.bytes(dp, pitch * (h - 1) + w * bpp)?;
        let mut out = Vec::with_capacity(w * h * 4);
        for y in 0..h {
            for x in 0..w {
                let p = &d[y * pitch + x * bpp..];
                out.extend_from_slice(&match fmt {
                    21 => [p[2], p[1], p[0], p[3]],
                    22 => [p[2], p[1], p[0], 255],
                    32 => [p[0], p[1], p[2], p[3]],
                    25 => {
                        let v = u16::from_le_bytes([p[0], p[1]]);
                        let c = |s: u16| (((v >> s) & 31) * 255 / 31) as u8;
                        [c(10), c(5), c(0), if v >> 15 == 1 { 255 } else { 0 }]
                    }
                    28 => [255, 255, 255, p[0]],
                    _ => [p[0], p[0], p[0], 255],
                });
            }
        }
        out
    };
    let format = format.unwrap_or(match fmt {
        21 => "A8R8G8B8",
        22 => "X8R8G8B8",
        32 => "A8B8G8R8",
        25 => "A1R5G5B5",
        28 => "A8",
        _ => "L8",
    });
    Some(Texture { name, w: w as u32, h: h as u32, format, levels, rgba })
}

#[cfg(test)]
mod tests {
    #[test]
    fn joaat_known() {
        assert_eq!(super::joaat("adder"), 0xB779A091);
    }
    #[test]
    fn half_values() {
        assert_eq!(super::half(0x3C00), 1.0);
        assert_eq!(super::half(0xC000), -2.0);
    }
}
