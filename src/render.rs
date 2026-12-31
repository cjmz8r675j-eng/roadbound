use crate::{mesh::*, ui::Ui, world::*};
use glam::*;
use glow::{self as gl, HasContext};
type C = gl::Context;
type P = gl::Program;
fn batch_bounds(vertices: &[Vertex]) -> (Vec2, f32) {
    if vertices.is_empty() {
        return (Vec2::ZERO, 0.);
    }
    let mut lo = Vec2::splat(f32::MAX);
    let mut hi = Vec2::splat(-f32::MAX);
    for v in vertices {
        let p = flat(Vec3::from(v.pos));
        lo = lo.min(p);
        hi = hi.max(p);
    }
    ((lo + hi) * 0.5, lo.distance(hi) * 0.5)
}
fn bytes<T>(s: &[T]) -> &[u8] {
    unsafe { std::slice::from_raw_parts(s.as_ptr().cast(), std::mem::size_of_val(s)) }
}
fn program(g: &C, v: &str, f: &str, names: &[&str]) -> P {
    unsafe {
        let p = g.create_program().unwrap();
        for (ty, src) in [(gl::VERTEX_SHADER, v), (gl::FRAGMENT_SHADER, f)] {
            let sh = g.create_shader(ty).unwrap();
            g.shader_source(sh, src);
            g.compile_shader(sh);
            assert!(
                g.get_shader_compile_status(sh),
                "{}",
                g.get_shader_info_log(sh)
            );
            g.attach_shader(p, sh);
            g.delete_shader(sh);
        }
        for (i, name) in names.iter().enumerate() {
            g.bind_attrib_location(p, i as u32, name)
        }
        g.link_program(p);
        assert!(
            g.get_program_link_status(p),
            "{}",
            g.get_program_info_log(p)
        );
        p
    }
}
pub struct Scene {
    v: Vec<Vertex>,
    tree: Vec<[f32; 4]>,
    ranges: Vec<(Vec2, f32, i32, i32)>,
    city: bool,
}
impl Scene {
    pub fn prepare(w: &mut World) -> Self {
        let mut v = std::mem::take(&mut w.large.vs);
        let mut ranges = vec![(Vec2::ZERO, -1., 0, v.len() as i32)];
        v.reserve(w.meshes.values().map(|m| m.vs.len()).sum());
        let mut cells: Vec<_> = w.meshes.drain().collect();
        cells.sort_unstable_by_key(|(key, _)| *key);
        for (_, m) in cells {
            let (center, radius) = batch_bounds(&m.vs);
            ranges.push((center, radius, v.len() as i32, m.vs.len() as i32));
            v.extend(m.vs);
        }
        let tree = crate::rays::build(&v);

        eprintln!(
            "{}: {} road segments, {} triangles",
            w.name,
            w.seg.len(),
            v.len() / 3
        );
        Self {
            v,
            tree,
            ranges,
            city: w.city,
        }
    }
}
impl Renderer {
    pub fn new(g: C, ui: &Ui) -> Self {
        unsafe {
            let prog = program(
                &g,
                include_str!("scene.vert"),
                &[
                    "#version 150 core\n",
                    include_str!("environment.glsl"),
                    include_str!("trace.glsl"),
                    include_str!("scene.frag"),
                ]
                .concat(),
                &["position", "normal", "color", "kind", "tex"],
            );
            let sky = program(
                &g,
                SKY,
                &[
                    "#version 150 core\n",
                    include_str!("environment.glsl"),
                    include_str!("sky.frag"),
                ]
                .concat(),
                &[],
            );
            let depth = program(
                &g,
                DEPTH,
                "#version 150 core\nin vec2 uv;in float mat;uniform sampler2D trees;void main(){if(abs(mat-9.)<0.25 && texture(trees,uv).a<0.4) discard;}",
                &["position", "normal", "color", "kind", "tex"],
            );
            let overlay = program(&g, HUD, TEXT, &["position", "tex", "color"]);
            let world = Buffer::new(&g, &[3, 3, 3, 1, 2]);
            let dynbuf = Buffer::new(&g, &[3, 3, 3, 1, 2]);
            let fxbuf = Buffer::new(&g, &[3, 3, 3, 1, 2]);
            let hud = Buffer::new(&g, &[2, 2, 4]);
            let font = texture(&g, false);
            g.tex_image_2d(
                gl::TEXTURE_2D,
                0,
                gl::R8 as i32,
                1024,
                1024,
                0,
                gl::RED,
                gl::UNSIGNED_BYTE,
                gl::PixelUnpackData::Slice(Some(&ui.atlas)),
            );
            let shadow = texture(&g, false);
            g.tex_parameter_i32(
                gl::TEXTURE_2D,
                gl::TEXTURE_COMPARE_MODE,
                gl::COMPARE_REF_TO_TEXTURE as i32,
            );
            g.tex_parameter_i32(gl::TEXTURE_2D, gl::TEXTURE_COMPARE_FUNC, gl::LEQUAL as i32);
            g.tex_image_2d(
                gl::TEXTURE_2D,
                0,
                gl::DEPTH_COMPONENT24 as i32,
                3072,
                3072,
                0,
                gl::DEPTH_COMPONENT,
                gl::UNSIGNED_INT,
                gl::PixelUnpackData::Slice(None),
            );
            let fb = g.create_framebuffer().unwrap();
            g.bind_framebuffer(gl::FRAMEBUFFER, Some(fb));
            g.framebuffer_texture_2d(
                gl::FRAMEBUFFER,
                gl::DEPTH_ATTACHMENT,
                gl::TEXTURE_2D,
                Some(shadow),
                0,
            );
            g.draw_buffer(gl::NONE);
            g.read_buffer(gl::NONE);
            assert_eq!(
                g.check_framebuffer_status(gl::FRAMEBUFFER),
                gl::FRAMEBUFFER_COMPLETE
            );
            g.bind_framebuffer(gl::FRAMEBUFFER, None);
            let textures: [(&str, &[u8]); 6] = [
                ("panorama", include_bytes!("../assets/lago_disola.jpg")),
                ("paving", include_bytes!("../assets/asphalt_02_diff_2k.jpg")),
                (
                    "grain",
                    include_bytes!("../assets/asphalt_02_nor_gl_1k.jpg"),
                ),
                (
                    "meadow",
                    include_bytes!("../assets/aerial_grass_rock_diff_2k.jpg"),
                ),
                (
                    "rocks",
                    include_bytes!("../assets/aerial_grass_rock_nor_gl_1k.jpg"),
                ),
                ("trees", include_bytes!("../assets/forest.png")),
            ];
            for (i, (name, bytes)) in textures.iter().enumerate() {
                let unit = 1 + i as u32;
                g.active_texture(gl::TEXTURE0 + unit);
                let _tex = texture(&g, false);
                let img = image::load_from_memory(bytes)
                    .expect("material texture")
                    .into_rgba8();
                g.tex_image_2d(
                    gl::TEXTURE_2D,
                    0,
                    gl::RGBA8 as i32,
                    img.width() as i32,
                    img.height() as i32,
                    0,
                    gl::RGBA,
                    gl::UNSIGNED_BYTE,
                    gl::PixelUnpackData::Slice(Some(img.as_raw())),
                );
                for axis in [gl::TEXTURE_WRAP_S, gl::TEXTURE_WRAP_T] {
                    g.tex_parameter_i32(gl::TEXTURE_2D, axis, gl::REPEAT as i32);
                }
                g.tex_parameter_i32(
                    gl::TEXTURE_2D,
                    gl::TEXTURE_MIN_FILTER,
                    gl::LINEAR_MIPMAP_LINEAR as i32,
                );
                if g.supported_extensions()
                    .contains("GL_EXT_texture_filter_anisotropic")
                {
                    g.tex_parameter_f32(gl::TEXTURE_2D, 0x84FE, 4.);
                }
                g.generate_mipmap(gl::TEXTURE_2D);
                for p in [prog, sky, depth] {
                    g.use_program(Some(p));
                    g.uniform_1_i32(g.get_uniform_location(p, name).as_ref(), unit as i32);
                }
            }
            // Body geometry stays local. Only the inverse pose changes per frame.
            let car_tree = crate::rays::coupe();
            g.active_texture(gl::TEXTURE8);
            let car_nodes = texture(&g, true);
            let width = crate::rays::WIDTH;
            g.tex_image_2d(
                gl::TEXTURE_2D,
                0,
                gl::RGBA32F as i32,
                width as i32,
                (car_tree.len() / width) as i32,
                0,
                gl::RGBA,
                gl::FLOAT,
                gl::PixelUnpackData::Slice(Some(bytes(&car_tree))),
            );
            g.use_program(Some(prog));
            g.uniform_1_i32(g.get_uniform_location(prog, "carNodes").as_ref(), 8);
            g.active_texture(gl::TEXTURE7);
            let bvh = texture(&g, true);
            g.use_program(Some(prog));
            g.uniform_1_i32(g.get_uniform_location(prog, "nodes").as_ref(), 7);
            g.active_texture(gl::TEXTURE0);
            g.enable(gl::MULTISAMPLE);
            g.blend_func(gl::SRC_ALPHA, gl::ONE_MINUS_SRC_ALPHA);
            eprintln!(
                "GPU: {} / {}",
                g.get_parameter_string(gl::RENDERER),
                g.get_parameter_string(gl::VERSION)
            );
            Self {
                g,
                world,
                dynbuf,
                fxbuf,
                hud,
                ranges: vec![],
                prog,
                sky,
                depth,
                overlay,
                shadow,
                fb,
                font,
                bvh,
                car_nodes,
                player_vehicle: crate::garage::Vehicle::Coupe,
                player_structure: Default::default(),
                structure_refresh: 0.,
                city: false,
                stereo: None,
            }
        }
    }
    pub fn upload(&mut self, scene: Scene) {
        let Scene {
            v,
            tree,
            ranges,
            city,
        } = scene;
        self.ranges = ranges;
        self.city = city;
        unsafe {
            let g = &self.g;
            g.active_texture(gl::TEXTURE7);
            g.bind_texture(gl::TEXTURE_2D, Some(self.bvh));
            let width = crate::rays::WIDTH;
            g.tex_image_2d(
                gl::TEXTURE_2D,
                0,
                gl::RGBA32F as i32,
                width as i32,
                (tree.len() / width) as i32,
                0,
                gl::RGBA,
                gl::FLOAT,
                gl::PixelUnpackData::Slice(Some(bytes(&tree))),
            );
            g.active_texture(gl::TEXTURE0);
        }
        self.world.upload(&self.g, &v, gl::STATIC_DRAW);
    }
    pub fn set_player_vehicle(&mut self, vehicle: crate::garage::Vehicle) {
        if self.player_vehicle == vehicle {
            return;
        }
        let tree = crate::rays::vehicle(vehicle);
        unsafe {
            self.g.active_texture(gl::TEXTURE8);
            self.g.bind_texture(gl::TEXTURE_2D, Some(self.car_nodes));
            self.g.tex_image_2d(
                gl::TEXTURE_2D,
                0,
                gl::RGBA32F as i32,
                crate::rays::WIDTH as i32,
                (tree.len() / crate::rays::WIDTH) as i32,
                0,
                gl::RGBA,
                gl::FLOAT,
                gl::PixelUnpackData::Slice(Some(bytes(&tree))),
            );
            self.g.active_texture(gl::TEXTURE0);
        }
        self.player_vehicle = vehicle;
        self.player_structure = Default::default();
        self.structure_refresh = 0.;
    }
    pub fn player_vehicle(&self) -> crate::garage::Vehicle {
        self.player_vehicle
    }
    pub fn sync_player_structure(&mut self, car: &crate::sim::Car, clock: f32) {
        let changed = car.structure.difference(&self.player_structure);
        let repaired = !car.structure.initialized() && self.player_structure.initialized();
        if changed < 0.012 || (!repaired && clock < self.structure_refresh) {
            return;
        }
        let tree = crate::rays::damaged_vehicle(self.player_vehicle, car);
        unsafe {
            self.g.active_texture(gl::TEXTURE8);
            self.g.bind_texture(gl::TEXTURE_2D, Some(self.car_nodes));
            self.g.tex_image_2d(
                gl::TEXTURE_2D,
                0,
                gl::RGBA32F as i32,
                crate::rays::WIDTH as i32,
                (tree.len() / crate::rays::WIDTH) as i32,
                0,
                gl::RGBA,
                gl::FLOAT,
                gl::PixelUnpackData::Slice(Some(bytes(&tree))),
            );
            self.g.active_texture(gl::TEXTURE0);
        }
        self.player_structure = car.structure;
        self.structure_refresh = clock + 0.2;
    }
    fn geometry(&self, view: &View, count: i32, depth: bool) {
        let g = &self.g;
        unsafe {
            g.bind_vertex_array(Some(self.world.vao));
            for &(p, radius, a, n) in &self.ranges {
                if radius < 0. && !depth
                    || radius >= 0.
                        && flat(view.eye).distance_squared(p)
                            < (if depth { 176. + radius } else { 920. + radius }).powi(2)
                {
                    g.draw_arrays(gl::TRIANGLES, a, n);
                }
            }
            g.bind_vertex_array(Some(self.dynbuf.vao));
            g.draw_arrays(gl::TRIANGLES, 0, count);
        }
    }
    pub fn draw(
        &self,
        frame: &crate::car::Frame,
        dynm: &Mesh,
        fx: &Mesh,
        ui: &Ui,
        rt: bool,
        wet: bool,
        weather: Option<crate::maps::Weather>,
    ) {
        let count = dynm.vs.len() as i32;
        let light = self.shadow_map(&frame.view, dynm);
        self.draw_view(
            frame,
            &frame.view,
            count,
            fx,
            light,
            None,
            0,
            rt,
            wet,
            weather,
        );
        self.draw_hud(ui);
    }
    fn shadow_map(&self, v: &View, dynm: &Mesh) -> Mat4 {
        let g = &self.g;
        let sun = sun_direction(v.night);
        let rotation = Mat4::look_at_rh(Vec3::ZERO, -sun, Vec3::Y);
        let unit = 114. / 3072.;
        let center = rotation
            .inverse()
            .transform_point3((rotation.transform_point3(v.center) / unit).round() * unit);
        let light = Mat4::orthographic_rh_gl(-57., 57., -57., 57., 1., 290.)
            * Mat4::look_at_rh(center + sun * 135., center, Vec3::Y);
        let count = dynm.vs.len() as i32;
        self.dynbuf.upload(g, &dynm.vs, gl::STREAM_DRAW);
        unsafe {
            g.disable(gl::BLEND);
            g.enable(gl::DEPTH_TEST);
            g.depth_func(gl::LEQUAL);
            g.bind_framebuffer(gl::FRAMEBUFFER, Some(self.fb));
            g.viewport(0, 0, 3072, 3072);
            g.clear(gl::DEPTH_BUFFER_BIT);
            g.use_program(Some(self.depth));
            mat(g, self.depth, "vp", light);
            self.geometry(v, count, true);
        }
        light
    }
    fn draw_view(
        &self,
        frame: &crate::car::Frame,
        v: &View,
        count: i32,
        fx: &Mesh,
        light: Mat4,
        target: Option<gl::Framebuffer>,
        x: i32,
        rt: bool,
        wet: bool,
        weather: Option<crate::maps::Weather>,
    ) {
        let g = &self.g;
        let sun = sun_direction(v.night);
        unsafe {
            g.disable(gl::BLEND);
            g.depth_mask(true);
            g.bind_framebuffer(gl::FRAMEBUFFER, target);
            g.viewport(x, 0, v.w, v.h);
            if target.is_some() {
                g.enable(gl::SCISSOR_TEST);
                g.scissor(x, 0, v.w, v.h);
            }
            g.clear(gl::COLOR_BUFFER_BIT | gl::DEPTH_BUFFER_BIT);
            g.disable(gl::SCISSOR_TEST);
            let globals = |p| {
                g.use_program(Some(p));
                vec(g, p, "eye", v.eye);
                vec(g, p, "sun", sun);
                val(g, p, "night", v.night);
                val(g, p, "city", self.city as u8 as f32);
                val(g, p, "overcast", weather.map_or(0., |w| w.clouds));
                val(g, p, "rain", weather.map_or(0., |w| w.rain));
                val(g, p, "time", v.time);
            };
            globals(self.sky);
            mat(g, self.sky, "inv", v.vp.inverse());
            g.disable(gl::DEPTH_TEST);
            g.draw_arrays(gl::TRIANGLES, 0, 3);
            globals(self.prog);
            mat(g, self.prog, "vp", v.vp);
            mat(g, self.prog, "lightVP", light);
            vec(g, self.prog, "car", v.center);
            vec(g, self.prog, "heading", v.dir);
            mat(g, self.prog, "invCar", frame.pose.inverse());
            mat(g, self.prog, "carPose", frame.pose);
            val(g, self.prog, "tracing", rt as u8 as f32);
            val(g, self.prog, "wet", wet as u8 as f32);
            val(g, self.prog, "brake", frame.braking as u8 as f32);
            vec(g, self.prog, "paint", col(frame.paint));
            val(g, self.prog, "movingCount", frame.moving.len() as f32);
            for (i, (inverse, color, bounds, cabin)) in frame.moving.iter().enumerate() {
                mat(g, self.prog, &format!("trafficMatrix[{i}]"), *inverse);
                vec(g, self.prog, &format!("trafficPaint[{i}]"), *color);
                vec(g, self.prog, &format!("trafficShape[{i}]"), *bounds);
                vec(g, self.prog, &format!("trafficCabin[{i}]"), *cabin);
            }
            vec(g, self.prog, "resolution", vec3(v.w as f32, v.h as f32, 0.));
            val(g, self.prog, "viewportX", x as f32);
            g.enable(gl::DEPTH_TEST);
            g.bind_texture(gl::TEXTURE_2D, Some(self.shadow));
            self.geometry(v, count, false);
            // Alpha-blended effects (tire smoke): depth-tested against the
            // scene but writing no depth, drawn before the HUD overlay.
            if !fx.vs.is_empty() {
                self.fxbuf.upload(g, &fx.vs, gl::STREAM_DRAW);
                g.enable(gl::BLEND);
                g.blend_func(gl::SRC_ALPHA, gl::ONE_MINUS_SRC_ALPHA);
                g.depth_mask(false);
                g.bind_vertex_array(Some(self.fxbuf.vao));
                g.draw_arrays(gl::TRIANGLES, 0, fx.vs.len() as i32);
                g.depth_mask(true);
            }
            g.disable(gl::DEPTH_TEST);
        }
    }
    pub fn draw_hud(&self, ui: &Ui) {
        let g = &self.g;
        unsafe {
            g.enable(gl::BLEND);
            g.use_program(Some(self.overlay));
            g.bind_texture(gl::TEXTURE_2D, Some(self.font));
            self.hud.upload(g, &ui.vs, gl::STREAM_DRAW);
            g.draw_arrays(gl::TRIANGLES, 0, ui.vs.len() as i32);
        }
    }
    pub fn vr_frame(
        &mut self,
        frame: &crate::car::Frame,
        views: &[View; 2],
        dynm: &Mesh,
        fx: &Mesh,
        wet: bool,
        weather: Option<crate::maps::Weather>,
    ) -> Result<Vec<u8>, String> {
        let edge = crate::vr::EYE_SIZE;
        if self.stereo.is_none() {
            self.stereo = Some(StereoTarget::new(&self.g, edge)?);
        }
        let target = self.stereo.as_ref().unwrap().fb;
        let count = dynm.vs.len() as i32;
        let light = self.shadow_map(&frame.view, dynm);
        for (i, view) in views.iter().enumerate() {
            self.draw_view(
                frame,
                view,
                count,
                fx,
                light,
                Some(target),
                i as i32 * edge,
                false,
                wet,
                weather,
            );
        }
        let row = 2 * edge as usize * 4;
        let mut pixels = vec![0; row * edge as usize];
        unsafe {
            self.g.read_pixels(
                0,
                0,
                2 * edge,
                edge,
                gl::RGBA,
                gl::UNSIGNED_BYTE,
                gl::PixelPackData::Slice(Some(&mut pixels)),
            );
            self.g.bind_framebuffer(gl::FRAMEBUFFER, None);
        }
        let mut stereo = Vec::with_capacity(pixels.len());
        for line in pixels.chunks_exact(row).rev() {
            stereo.extend_from_slice(line);
        }
        Ok(stereo)
    }
    pub fn vr_mirror(&self, size: (u32, u32), ui: &Ui) {
        let Some(target) = &self.stereo else {
            return;
        };
        let g = &self.g;
        let w = size.0 as i32;
        let h = size.1 as i32;
        let fit = w.min(h);
        let (x, y) = ((w - fit) / 2, (h - fit) / 2);
        unsafe {
            g.bind_framebuffer(gl::FRAMEBUFFER, None);
            g.clear(gl::COLOR_BUFFER_BIT);
            g.disable(gl::BLEND);
            g.disable(gl::DEPTH_TEST);
            g.viewport(x, y, fit, fit);
            g.use_program(Some(target.mirror));
            g.active_texture(gl::TEXTURE0);
            g.bind_texture(gl::TEXTURE_2D, Some(target.color));
            g.draw_arrays(gl::TRIANGLES, 0, 3);
            g.viewport(0, 0, w, h);
        }
        self.draw_hud(ui);
    }
    pub fn capture(&self, v: &View, file: &str) {
        let mut b = vec![0u8; (v.w * v.h * 4) as usize];
        unsafe {
            self.g.read_pixels(
                0,
                0,
                v.w,
                v.h,
                gl::RGBA,
                gl::UNSIGNED_BYTE,
                gl::PixelPackData::Slice(Some(&mut b)),
            );
            assert_eq!(self.g.get_error(), gl::NO_ERROR);
        }
        let img: Vec<u8> = b
            .chunks_exact(v.w as usize * 4)
            .rev()
            .flatten()
            .copied()
            .collect();
        let mut enc =
            png::Encoder::new(std::fs::File::create(file).unwrap(), v.w as u32, v.h as u32);
        enc.set_color(png::ColorType::Rgba);
        enc.write_header().unwrap().write_image_data(&img).unwrap();
    }
}
fn mat(g: &C, p: P, k: &str, m: Mat4) {
    unsafe {
        g.uniform_matrix_4_f32_slice(
            g.get_uniform_location(p, k).as_ref(),
            false,
            &m.to_cols_array(),
        )
    }
}
fn vec(g: &C, p: P, k: &str, v: Vec3) {
    unsafe { g.uniform_3_f32(g.get_uniform_location(p, k).as_ref(), v.x, v.y, v.z) }
}
fn val(g: &C, p: P, k: &str, x: f32) {
    unsafe { g.uniform_1_f32(g.get_uniform_location(p, k).as_ref(), x) }
}
struct Buffer {
    vao: gl::VertexArray,
    vbo: gl::Buffer,
}
impl Buffer {
    fn new(g: &C, layout: &[i32]) -> Self {
        unsafe {
            let vao = g.create_vertex_array().unwrap();
            g.bind_vertex_array(Some(vao));
            let vbo = g.create_buffer().unwrap();
            g.bind_buffer(gl::ARRAY_BUFFER, Some(vbo));
            let mut off = 0;
            for (i, &size) in layout.iter().enumerate() {
                g.enable_vertex_attrib_array(i as u32);
                g.vertex_attrib_pointer_f32(
                    i as u32,
                    size,
                    gl::FLOAT,
                    false,
                    4 * layout.iter().sum::<i32>(),
                    off,
                );
                off += size * 4;
            }
            Self { vao, vbo }
        }
    }
    fn upload<T>(&self, g: &C, s: &[T], usage: u32) {
        unsafe {
            g.bind_vertex_array(Some(self.vao));
            g.bind_buffer(gl::ARRAY_BUFFER, Some(self.vbo));
            g.buffer_data_u8_slice(gl::ARRAY_BUFFER, bytes(s), usage)
        }
    }
}
#[derive(Clone, Copy)]
pub struct View {
    pub eye: Vec3,
    pub vp: Mat4,
    pub night: f32,
    pub time: f32,
    pub center: Vec3,
    pub dir: Vec3,
    pub w: i32,
    pub h: i32,
}
pub struct Renderer {
    g: C,
    world: Buffer,
    dynbuf: Buffer,
    fxbuf: Buffer,
    hud: Buffer,
    ranges: Vec<(Vec2, f32, i32, i32)>,
    prog: P,
    sky: P,
    depth: P,
    overlay: P,
    shadow: gl::Texture,
    fb: gl::Framebuffer,
    font: gl::Texture,
    bvh: gl::Texture,
    car_nodes: gl::Texture,
    player_vehicle: crate::garage::Vehicle,
    player_structure: crate::softbody::SoftBody,
    structure_refresh: f32,
    city: bool,
    stereo: Option<StereoTarget>,
}
fn sun_direction(phase: f32) -> Vec3 {
    let t = phase.clamp(0., 1.);
    vec3(-0.78 + t * 0.18, 0.84 - t * 1.35, -0.27 - t * 0.12).normalize()
}
#[cfg(test)]
mod lighting_tests {
    use super::*;
    #[test]
    fn batch_bounds_include_the_entire_building_not_just_its_storage_cell() {
        let mut mesh = Mesh::default();
        mesh.block(vec3(500., 30., 0.), vec3(360., 60., 30.), 0xffffff);
        let (center, radius) = batch_bounds(&mesh.vs);
        assert!((center.x - 500.).abs() < 0.01 && radius > 180.);
        assert!(
            mesh.vs
                .iter()
                .all(|v| flat(Vec3::from(v.pos)).distance(center) <= radius + 0.001)
        );
    }
    #[test]
    fn sun_descends_through_golden_hour_and_below_the_horizon() {
        let day = sun_direction(0.);
        let gold = sun_direction(0.48);
        let night = sun_direction(1.);
        assert!(day.y > gold.y && gold.y > 0. && night.y < 0.);
        assert!((gold.length() - 1.).abs() < 1e-5);
    }
}
struct StereoTarget {
    fb: gl::Framebuffer,
    color: gl::Texture,
    depth: gl::Renderbuffer,
    mirror: P,
}
impl StereoTarget {
    fn new(g: &C, size: i32) -> Result<Self, String> {
        unsafe {
            let fb = g.create_framebuffer()?;
            let color = texture(g, false);
            let depth = match g.create_renderbuffer() {
                Ok(depth) => depth,
                Err(e) => {
                    g.delete_texture(color);
                    g.delete_framebuffer(fb);
                    return Err(e);
                }
            };
            let mirror = program(
                g,
                SKY,
                "#version 150 core\nin vec2 uv; out vec4 color; uniform sampler2D imageSrc;
                 void main(){color=texture(imageSrc,uv*vec2(.25,.5)+vec2(.75,.5));}",
                &[],
            );
            let target = Self {
                fb,
                color,
                depth,
                mirror,
            };
            g.bind_framebuffer(gl::FRAMEBUFFER, Some(fb));
            g.tex_image_2d(
                gl::TEXTURE_2D,
                0,
                gl::RGBA8 as i32,
                size * 2,
                size,
                0,
                gl::RGBA,
                gl::UNSIGNED_BYTE,
                gl::PixelUnpackData::Slice(None),
            );
            g.framebuffer_texture_2d(
                gl::FRAMEBUFFER,
                gl::COLOR_ATTACHMENT0,
                gl::TEXTURE_2D,
                Some(color),
                0,
            );
            g.bind_renderbuffer(gl::RENDERBUFFER, Some(depth));
            g.renderbuffer_storage(gl::RENDERBUFFER, gl::DEPTH_COMPONENT24, size * 2, size);
            g.framebuffer_renderbuffer(
                gl::FRAMEBUFFER,
                gl::DEPTH_ATTACHMENT,
                gl::RENDERBUFFER,
                Some(depth),
            );
            let complete = g.check_framebuffer_status(gl::FRAMEBUFFER) == gl::FRAMEBUFFER_COMPLETE;
            g.bind_renderbuffer(gl::RENDERBUFFER, None);
            g.bind_framebuffer(gl::FRAMEBUFFER, None);
            if !complete {
                target.delete(g);
                return Err("Could not allocate the stereo framebuffer".into());
            }
            Ok(target)
        }
    }
    fn delete(self, g: &C) {
        unsafe {
            g.delete_framebuffer(self.fb);
            g.delete_texture(self.color);
            g.delete_renderbuffer(self.depth);
            g.delete_program(self.mirror);
        }
    }
}
impl Drop for Renderer {
    fn drop(&mut self) {
        if let Some(stereo) = self.stereo.take() {
            stereo.delete(&self.g);
        }
    }
}
const SKY: &str = "#version 150 core
out vec2 uv;
void main(){uv=vec2(gl_VertexID==1?3.:-1.,gl_VertexID==2?3.:-1.);gl_Position=vec4(uv,1.,1.);}";
const HUD: &str = "#version 150 core
in vec2 position,tex;
in vec4 color;
out vec4 tint;
out vec2 uv;
void main(){gl_Position=vec4(position,0.,1.);tint=color;uv=tex;}";
const TEXT: &str = "#version 150 core
in vec2 uv;
in vec4 tint;
uniform sampler2D atlas;
out vec4 result;
void main(){result=vec4(tint.rgb,tint.a*texture(atlas,uv).r);}";
const DEPTH: &str = "#version 150 core
in vec3 position;in vec2 tex;in float kind;out float mat;out vec2 uv;
uniform mat4 vp;
void main(){uv=tex;mat=kind;gl_Position=vp*vec4(position,1.);}";
fn texture(g: &C, depth: bool) -> gl::Texture {
    unsafe {
        let t = g.create_texture().unwrap();
        g.bind_texture(gl::TEXTURE_2D, Some(t));
        for k in [gl::TEXTURE_MIN_FILTER, gl::TEXTURE_MAG_FILTER] {
            g.tex_parameter_i32(
                gl::TEXTURE_2D,
                k,
                if depth { gl::NEAREST } else { gl::LINEAR } as i32,
            );
        }
        for k in [gl::TEXTURE_WRAP_S, gl::TEXTURE_WRAP_T] {
            g.tex_parameter_i32(gl::TEXTURE_2D, k, gl::CLAMP_TO_EDGE as i32)
        }
        t
    }
}
