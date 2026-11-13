//! OpenGL 3.3 renderer drawn inside an egui paint callback.
//!
//! SAFETY (all `unsafe` blocks in this file): glow calls are unsafe only because they talk to
//! the GL driver. Every call runs on eframe's GL thread with its context current, and only
//! touches objects this Renderer created on that same context.
use crate::gta::{Mat, Mesh, STRIDE, Shading, Texture};
use crate::paint::Finish;
use eframe::glow::{self, HasContext, UniformLocation};
use glam::{Mat4, Vec2, Vec3};
use std::collections::HashMap;

struct GpuMesh {
    vao: glow::VertexArray,
    vbo: glow::Buffer,
    ebo: glow::Buffer,
    count: i32,
    tex: Option<String>,
    mat: Mat,
    shading: Shading,
}

/// Per-frame inputs from the UI.
#[derive(Clone, Copy)]
pub struct Frame {
    pub mvp: Mat4,
    pub eye: Vec3,
    /// carcols colour per paint layer (index 1..=7; 0 unused)
    pub paints: [Vec3; 8],
    pub finishes: [Finish; 8],
    pub floor: f32,
    pub grid_fade: f32,
    pub center: Vec2,
    pub extent: Vec2,
    pub grid: bool,
    pub wire: bool,
}

struct MeshUniforms {
    mvp: Option<UniformLocation>,
    eye: Option<UniformLocation>,
    has_tex: Option<UniformLocation>,
    has_bump: Option<UniformLocation>,
    has_spec: Option<UniformLocation>,
    has_tex2: Option<UniformLocation>,
    blend: Option<UniformLocation>,
    mat: Option<UniformLocation>,
    layer: Option<UniformLocation>,
    dcol: Option<UniformLocation>,
    smask: Option<UniformLocation>,
    params: Option<UniformLocation>,
    paints: Option<UniformLocation>,
    fins: Option<UniformLocation>,
}

pub struct Renderer {
    prog: glow::Program,
    u: MeshUniforms,
    line_prog: glow::Program,
    shadow_prog: glow::Program,
    grid_vao: glow::VertexArray,
    grid_vbo: glow::Buffer,
    grid_count: i32,
    quad_vao: glow::VertexArray,
    meshes: Vec<GpuMesh>,
    textures: HashMap<String, glow::Texture>,
    anisotropy: bool,
}

const VS: &str = r#"#version 330 core
layout(location=0) in vec3 a_pos; layout(location=1) in vec3 a_nrm; layout(location=2) in vec2 a_uv;
layout(location=3) in vec4 a_tan; layout(location=4) in vec4 a_col;
uniform mat4 u_mvp; out vec3 v_n; out vec2 v_uv; out vec3 v_p; out vec4 v_t; out vec4 v_c;
void main(){ v_n=a_nrm; v_uv=a_uv; v_p=a_pos; v_t=a_tan; v_c=a_col; gl_Position=u_mvp*vec4(a_pos,1.0); }"#;

// Port of CodeWalker's BasicPS (itself derived from R*'s shader disassembly) and its GlobalLighting:
// diffuse x DiffuseSampler2 layer, alpha test 0.33 unless decal/alpha bucket, normal map xy with z
// reconstructed and bitangent = cross(t, n) * t.w, spec map xy squared . specMapIntMask x
// specularIntensityMult with gloss = spec.a x specularFalloffMult, ambient weighted by vertex colour
// (r = natural, g = artificial). Vehicle paint comes from carcols via matDiffuseColor (Sollumz rule)
// with a clearcoat reflection, which CodeWalker does not draw.
const FS: &str = r#"#version 330 core
in vec3 v_n; in vec2 v_uv; in vec3 v_p; in vec4 v_t; in vec4 v_c;
uniform sampler2D u_tex; uniform sampler2D u_bump; uniform sampler2D u_spec; uniform sampler2D u_tex2;
uniform int u_has_tex; uniform int u_has_bump; uniform int u_has_spec; uniform int u_has_tex2;
uniform int u_mat; uniform int u_layer; uniform int u_blend;
uniform vec3 u_eye; uniform vec3 u_dcol; uniform vec3 u_smask;
uniform vec4 u_params; // bumpiness, specularIntensityMult, specularFalloffMult, specularFresnel
uniform vec3 u_paints[8]; uniform int u_fins[8];
out vec4 o;

// midday EXTRASUNNY-like timecycle values, clamped like CodeWalker's non-HDR path
const vec3 L = vec3(0.4472, 0.2236, 0.8660);
const vec3 SUN = vec3(1.00, 0.95, 0.86);
const vec3 SUN_AMB = vec3(0.12, 0.12, 0.13);
const vec3 NAT_SKY = vec3(0.42, 0.47, 0.55);
const vec3 NAT_GROUND = vec3(0.22, 0.21, 0.20);
const vec3 ART = vec3(0.04, 0.04, 0.035);

vec3 lin(vec3 c){ return pow(max(c, vec3(0.0)), vec3(2.2)); }
vec3 env(vec3 d){
  vec3 top = mix(vec3(0.96,0.97,0.99), vec3(0.62,0.72,0.90), clamp(d.z,0.0,1.0));
  return mix(vec3(0.28,0.27,0.26), top, smoothstep(-0.20,0.10,d.z));
}
void main(){
  vec3 v = normalize(u_eye - v_p);
  vec3 n = normalize(v_n);
  if(dot(n, v) < 0.0) n = -n;

  vec4 c = u_has_tex==1 ? texture(u_tex, v_uv) : vec4(1.0);
  if(u_mat==1){
    vec3 paint = u_paints[u_layer];
    c.rgb *= paint;
  } else {
    c.rgb *= u_dcol;
  }
  if(u_has_tex2==1){ vec4 c2 = texture(u_tex2, v_uv); c.rgb = mix(c.rgb, c2.rgb, c2.a); }
  if(u_mat==2){ c.a = u_has_tex==1 ? max(c.a, 0.18) : 0.3; }
  else if(u_blend==0){ if(u_has_tex==1 && c.a <= 0.33) discard; c.a = 1.0; }
  else if(c.a <= 0.0) discard;

  if(u_has_bump==1){
    vec2 nxy = texture(u_bump, v_uv).xy * 2.0 - 1.0;
    vec2 bxy = nxy * max(u_params.x, 0.001);
    float bz = sqrt(abs(1.0 - dot(nxy, nxy)));
    vec3 t = normalize(v_t.xyz - n * dot(n, v_t.xyz));
    vec3 b = cross(t, n) * v_t.w;
    n = normalize(t * bxy.x + b * bxy.y + n * bz);
  }

  vec4 sv = u_has_spec==1 ? texture(u_spec, v_uv) : vec4(0.1);
  sv.xy *= sv.xy;
  float spec = dot(sv.xyz, u_smask) * u_params.y;
  float gloss = max(sv.w * u_params.z, 1.0);
  float metal = 0.0;
  float coat = 0.0;
  if(u_mat==1){
    int fin = u_fins[u_layer];
    coat = 1.0;
    if(fin==1){ spec *= 0.15; coat = 0.08; }
    else if(fin==2){ metal = 1.0; spec = max(spec, 0.6); gloss = max(gloss, 60.0); }
    else if(fin==3){ metal = 1.0; spec = 1.0; gloss = 1500.0; }
  }
  if(u_mat==2){ spec = max(spec, 0.8); gloss = max(gloss, 400.0); coat = 1.0; }

  vec3 base = lin(c.rgb);
  float ndl = max(dot(n, L), 0.0);
  float ndv = max(dot(n, v), 0.0);
  float fr = pow(1.0 - ndv, 5.0);
  float fresnel = u_params.w + (1.0 - u_params.w) * fr;
  float ao = clamp(v_c.r, 0.0, 1.0);
  float bf = n.z * 0.5 + 0.5;
  vec3 diffuse = base * (1.0 - metal * 0.9);
  vec3 col = diffuse * (SUN * ndl + SUN_AMB)
           + diffuse * mix(NAT_GROUND, NAT_SKY, bf) * ao * 1.6
           + diffuse * ART * clamp(v_c.g, 0.0, 1.0);
  vec3 tint = mix(vec3(1.0), base, metal);
  vec3 h = normalize(L + v);
  col += SUN * tint * spec * fresnel * pow(max(dot(n, h), 0.0), gloss) * (gloss + 8.0) / 25.0 * ndl;
  vec3 refl = env(reflect(-v, n)) * tint;
  col += refl * mix(coat * spec * mix(0.12, 1.0, fr), 0.85 * spec, metal) * mix(ao, 1.0, 0.5);
  if(u_mat==5) col += base;
  float alpha = c.a;
  if(u_mat==2) alpha = clamp(alpha + fr * 0.55, 0.0, 0.95);
  col = col / (1.0 + col * 0.1);
  o = vec4(pow(col, vec3(1.0/2.2)), alpha);
}"#;

const LINE_VS: &str = r#"#version 330 core
layout(location=0) in vec3 a_pos; uniform mat4 u_mvp; out float v_d;
void main(){ v_d = length(a_pos.xy); gl_Position = u_mvp*vec4(a_pos,1.0); }"#;

const LINE_FS: &str = r#"#version 330 core
in float v_d; uniform float u_fade; out vec4 o;
void main(){ o = vec4(0.0, 0.0, 0.0, 0.22 * clamp(1.0 - v_d/u_fade, 0.0, 1.0)); }"#;

const SHADOW_VS: &str = r#"#version 330 core
uniform mat4 u_mvp; uniform vec3 u_c; uniform vec2 u_e; out vec2 v_q;
const vec2 Q[4] = vec2[4](vec2(-1,-1), vec2(1,-1), vec2(-1,1), vec2(1,1));
void main(){ v_q = Q[gl_VertexID]; gl_Position = u_mvp*vec4(u_c + vec3(v_q*u_e, 0.0), 1.0); }"#;

const SHADOW_FS: &str = r#"#version 330 core
in vec2 v_q; out vec4 o;
void main(){ float d = length(v_q); o = vec4(0.0, 0.0, 0.02, 0.38 * (1.0 - smoothstep(0.35, 1.0, d))); }"#;

fn program(gl: &glow::Context, vs: &str, fs: &str) -> Result<glow::Program, String> {
    unsafe {
        let p = gl.create_program()?;
        for (ty, src) in [(glow::VERTEX_SHADER, vs), (glow::FRAGMENT_SHADER, fs)] {
            let s = gl.create_shader(ty)?;
            gl.shader_source(s, src);
            gl.compile_shader(s);
            if !gl.get_shader_compile_status(s) {
                return Err(format!("shader compile failed: {}", gl.get_shader_info_log(s)));
            }
            gl.attach_shader(p, s);
            gl.delete_shader(s); // freed once the program is deleted
        }
        gl.link_program(p);
        if !gl.get_program_link_status(p) {
            return Err(format!("shader link failed: {}", gl.get_program_info_log(p)));
        }
        Ok(p)
    }
}

/// 0 opaque/cutout, 1 decal, 2 alpha-blended (rage render buckets 0/3, 2, 1) and glass.
fn pass(m: &GpuMesh) -> u8 {
    match (m.mat, m.shading.bucket) {
        (Mat::Glass, _) | (_, 1) => 2,
        (_, 2) => 1,
        _ => 0,
    }
}

fn le_bytes(words: impl Iterator<Item = [u8; 4]>) -> Vec<u8> {
    words.flatten().collect()
}

impl Renderer {
    pub fn new(gl: &glow::Context) -> Result<Self, String> {
        let prog = program(gl, VS, FS)?;
        unsafe {
            let loc = |n: &str| gl.get_uniform_location(prog, n);
            let u = MeshUniforms {
                mvp: loc("u_mvp"),
                eye: loc("u_eye"),
                has_tex: loc("u_has_tex"),
                has_bump: loc("u_has_bump"),
                has_spec: loc("u_has_spec"),
                has_tex2: loc("u_has_tex2"),
                blend: loc("u_blend"),
                mat: loc("u_mat"),
                layer: loc("u_layer"),
                dcol: loc("u_dcol"),
                smask: loc("u_smask"),
                params: loc("u_params"),
                paints: loc("u_paints"),
                fins: loc("u_fins"),
            };
            gl.use_program(Some(prog));
            for (i, n) in ["u_tex", "u_bump", "u_spec", "u_tex2"].iter().enumerate() {
                gl.uniform_1_i32(loc(n).as_ref(), i as i32);
            }
            gl.use_program(None);
            let ext = gl.supported_extensions();
            let mut r = Renderer {
                prog,
                u,
                line_prog: program(gl, LINE_VS, LINE_FS)?,
                shadow_prog: program(gl, SHADOW_VS, SHADOW_FS)?,
                grid_vao: gl.create_vertex_array()?,
                grid_vbo: gl.create_buffer()?,
                grid_count: 0,
                quad_vao: gl.create_vertex_array()?, // attribute-less, core profile still needs a VAO bound
                meshes: vec![],
                textures: HashMap::new(),
                anisotropy: ext.contains("GL_EXT_texture_filter_anisotropic")
                    || ext.contains("GL_ARB_texture_filter_anisotropic"),
            };
            r.set_grid(gl, 1.0);
            Ok(r)
        }
    }

    /// Grid on z=0, 1 cell = `step` metres, 40 cells each way.
    fn set_grid(&mut self, gl: &glow::Context, step: f32) {
        let n = 40;
        let e = n as f32 * step;
        let mut v = Vec::with_capacity((2 * n as usize + 1) * 12);
        for i in -n..=n {
            let t = i as f32 * step;
            v.extend_from_slice(&[t, -e, 0.0, t, e, 0.0, -e, t, 0.0, e, t, 0.0]);
        }
        self.grid_count = (v.len() / 3) as i32;
        unsafe {
            gl.bind_vertex_array(Some(self.grid_vao));
            gl.bind_buffer(glow::ARRAY_BUFFER, Some(self.grid_vbo));
            gl.buffer_data_u8_slice(
                glow::ARRAY_BUFFER,
                &le_bytes(v.iter().map(|f| f.to_le_bytes())),
                glow::STATIC_DRAW,
            );
            gl.enable_vertex_attrib_array(0);
            gl.vertex_attrib_pointer_f32(0, 3, glow::FLOAT, false, 12, 0);
            gl.bind_vertex_array(None);
        }
    }

    pub fn add_textures(&mut self, gl: &glow::Context, texs: &[Texture]) -> Result<(), String> {
        for t in texs {
            let (Ok(w), Ok(h)) = (i32::try_from(t.w), i32::try_from(t.h)) else { continue };
            unsafe {
                let id = gl.create_texture()?;
                gl.bind_texture(glow::TEXTURE_2D, Some(id));
                gl.pixel_store_i32(glow::UNPACK_ALIGNMENT, 1);
                gl.tex_image_2d(
                    glow::TEXTURE_2D,
                    0,
                    glow::RGBA8 as i32,
                    w,
                    h,
                    0,
                    glow::RGBA,
                    glow::UNSIGNED_BYTE,
                    glow::PixelUnpackData::Slice(Some(&t.rgba)),
                );
                gl.generate_mipmap(glow::TEXTURE_2D);
                gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MIN_FILTER, glow::LINEAR_MIPMAP_LINEAR as i32);
                gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MAG_FILTER, glow::LINEAR as i32);
                if self.anisotropy {
                    gl.tex_parameter_f32(glow::TEXTURE_2D, glow::TEXTURE_MAX_ANISOTROPY_EXT, 8.0);
                }
                if let Some(old) = self.textures.insert(t.name.clone(), id) {
                    gl.delete_texture(old);
                }
            }
        }
        Ok(())
    }

    pub fn remove_textures(&mut self, gl: &glow::Context, texs: &[Texture]) {
        for t in texs {
            if let Some(id) = self.textures.remove(&t.name) {
                // SAFETY: see module docs
                unsafe { gl.delete_texture(id) };
            }
        }
    }

    pub fn set_meshes(&mut self, gl: &glow::Context, meshes: &[Mesh], grid_step: f32) -> Result<(), String> {
        unsafe {
            for m in self.meshes.drain(..) {
                gl.delete_vertex_array(m.vao);
                gl.delete_buffer(m.vbo);
                gl.delete_buffer(m.ebo);
            }
            for m in meshes {
                let count = i32::try_from(m.idx.len()).map_err(|_| "mesh too large")?;
                let vao = gl.create_vertex_array()?;
                let vbo = gl.create_buffer()?;
                let ebo = gl.create_buffer()?;
                gl.bind_vertex_array(Some(vao));
                gl.bind_buffer(glow::ARRAY_BUFFER, Some(vbo));
                gl.buffer_data_u8_slice(
                    glow::ARRAY_BUFFER,
                    &le_bytes(m.verts.iter().map(|f| f.to_le_bytes())),
                    glow::STATIC_DRAW,
                );
                gl.bind_buffer(glow::ELEMENT_ARRAY_BUFFER, Some(ebo));
                gl.buffer_data_u8_slice(
                    glow::ELEMENT_ARRAY_BUFFER,
                    &le_bytes(m.idx.iter().map(|i| i.to_le_bytes())),
                    glow::STATIC_DRAW,
                );
                for (loc, n, off) in [(0, 3, 0), (1, 3, 12), (2, 2, 24), (3, 4, 32), (4, 4, 48)] {
                    gl.enable_vertex_attrib_array(loc);
                    gl.vertex_attrib_pointer_f32(loc, n, glow::FLOAT, false, (STRIDE * 4) as i32, off);
                }
                gl.bind_vertex_array(None);
                self.meshes.push(GpuMesh {
                    vao,
                    vbo,
                    ebo,
                    count,
                    tex: m.tex.clone(),
                    mat: m.mat,
                    shading: m.shading.clone(),
                });
            }
        }
        // CodeWalker pass order: opaque/cutout, then decals, then alpha + glass
        self.meshes.sort_by_key(pass);
        self.set_grid(gl, grid_step);
        Ok(())
    }

    pub fn paint(&self, gl: &glow::Context, f: &Frame) {
        unsafe {
            gl.enable(glow::DEPTH_TEST);
            gl.depth_func(glow::LEQUAL);
            gl.depth_mask(true);
            gl.clear_depth_f32(1.0);
            gl.clear(glow::DEPTH_BUFFER_BIT);
            gl.disable(glow::CULL_FACE);
            gl.enable(glow::BLEND);
            gl.blend_func_separate(glow::SRC_ALPHA, glow::ONE_MINUS_SRC_ALPHA, glow::ONE, glow::ONE_MINUS_SRC_ALPHA);

            // ground: grid + contact shadow, no depth writes
            gl.depth_mask(false);
            let ground = f.mvp * Mat4::from_translation(Vec3::new(0.0, 0.0, f.floor));
            if f.grid {
                gl.use_program(Some(self.line_prog));
                gl.uniform_matrix_4_f32_slice(
                    gl.get_uniform_location(self.line_prog, "u_mvp").as_ref(),
                    false,
                    &ground.to_cols_array(),
                );
                gl.uniform_1_f32(gl.get_uniform_location(self.line_prog, "u_fade").as_ref(), f.grid_fade);
                gl.bind_vertex_array(Some(self.grid_vao));
                gl.draw_arrays(glow::LINES, 0, self.grid_count);
            }
            gl.use_program(Some(self.shadow_prog));
            gl.uniform_matrix_4_f32_slice(
                gl.get_uniform_location(self.shadow_prog, "u_mvp").as_ref(),
                false,
                &f.mvp.to_cols_array(),
            );
            gl.uniform_3_f32(
                gl.get_uniform_location(self.shadow_prog, "u_c").as_ref(),
                f.center.x,
                f.center.y,
                f.floor + 0.002,
            );
            gl.uniform_2_f32(gl.get_uniform_location(self.shadow_prog, "u_e").as_ref(), f.extent.x, f.extent.y);
            gl.bind_vertex_array(Some(self.quad_vao));
            gl.draw_arrays(glow::TRIANGLE_STRIP, 0, 4);

            gl.use_program(Some(self.prog));
            let u = &self.u;
            gl.uniform_matrix_4_f32_slice(u.mvp.as_ref(), false, &f.mvp.to_cols_array());
            gl.uniform_3_f32_slice(u.eye.as_ref(), &f.eye.to_array());
            let paints: Vec<f32> = f.paints.iter().flat_map(|p| p.to_array()).collect();
            gl.uniform_3_f32_slice(u.paints.as_ref(), &paints);
            let fins: Vec<i32> = f.finishes.iter().map(|&x| x as i32).collect();
            gl.uniform_1_i32_slice(u.fins.as_ref(), &fins);
            if f.wire {
                gl.polygon_mode(glow::FRONT_AND_BACK, glow::LINE);
            }
            let lookup = |n: &Option<String>| n.as_ref().and_then(|n| self.textures.get(n)).copied();
            for m in &self.meshes {
                let p = pass(m);
                gl.depth_mask(p == 0);
                if p == 1 {
                    gl.enable(glow::POLYGON_OFFSET_FILL);
                    gl.polygon_offset(-1.0, -1.0);
                } else {
                    gl.disable(glow::POLYGON_OFFSET_FILL);
                }
                gl.uniform_1_i32(u.blend.as_ref(), (p > 0) as i32);
                let sh = &m.shading;
                let shader_mat = match m.mat {
                    Mat::Default => 0,
                    Mat::Paint => 1,
                    Mat::Glass => 2,
                    Mat::Tire => 3,
                    Mat::Emissive => 5,
                };
                gl.uniform_1_i32(u.mat.as_ref(), shader_mat);
                gl.uniform_1_i32(u.layer.as_ref(), sh.layer.min(7) as i32);
                gl.uniform_3_f32_slice(u.dcol.as_ref(), &sh.diffuse_color);
                gl.uniform_3_f32_slice(u.smask.as_ref(), &sh.spec_mask);
                gl.uniform_4_f32(u.params.as_ref(), sh.bumpiness, sh.spec_intensity, sh.spec_falloff, sh.spec_fresnel);
                for (unit, (tex, flag)) in
                    [(&m.tex, &u.has_tex), (&sh.bump, &u.has_bump), (&sh.spec, &u.has_spec), (&sh.tex2, &u.has_tex2)]
                        .into_iter()
                        .enumerate()
                {
                    let t = lookup(tex);
                    gl.active_texture(glow::TEXTURE0 + unit as u32);
                    gl.bind_texture(glow::TEXTURE_2D, t);
                    gl.uniform_1_i32(flag.as_ref(), t.is_some() as i32);
                }
                gl.bind_vertex_array(Some(m.vao));
                gl.draw_elements(glow::TRIANGLES, m.count, glow::UNSIGNED_INT, 0);
            }
            gl.active_texture(glow::TEXTURE0);
            gl.disable(glow::POLYGON_OFFSET_FILL);
            if f.wire {
                gl.polygon_mode(glow::FRONT_AND_BACK, glow::FILL);
            }

            gl.bind_vertex_array(None);
            gl.use_program(None);
            gl.depth_mask(true);
            gl.disable(glow::DEPTH_TEST);
        }
    }
}
