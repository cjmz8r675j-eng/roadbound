//! Preorder, stackless triangle BVH. Each node starts with bounds and a skip
//! address. A missed branch jumps straight to its next sibling, even on GL 4.1.
use crate::mesh::*;
use glam::*;
pub const WIDTH: usize = 2048;
type Texel = [f32; 4];
struct Triangle {
    low: Vec3,
    high: Vec3,
    data: [Texel; 3],
}
fn branch(out: &mut Vec<Texel>, list: &mut [Triangle]) {
    let mut low = Vec3::splat(f32::INFINITY);
    let mut high = -low;
    for t in list.iter() {
        low = low.min(t.low);
        high = high.max(t.high);
    }
    let start = out.len();
    out.push((low - Vec3::splat(0.003)).extend(0.).to_array());
    out.push((high + Vec3::splat(0.003)).extend(0.).to_array());
    if list.len() <= 5 {
        out[start + 1][3] = list.len() as f32;
        for t in list.iter() {
            out.extend_from_slice(&t.data);
        }
    } else {
        let size = high - low;
        let axis = if size.x > size.y.max(size.z) {
            0
        } else if size.y > size.z {
            1
        } else {
            2
        };
        let mid = list.len() / 2;
        let key = |t: &Triangle| t.low[axis] + t.high[axis];
        list.select_nth_unstable_by(mid, |a, b| key(a).total_cmp(&key(b)));
        let (l, r) = list.split_at_mut(mid);
        branch(out, l);
        branch(out, r);
    }
    out[start][3] = out.len() as f32;
}
pub fn build(vertices: &[Vertex]) -> Vec<Texel> {
    pack(vertices, false)
}
pub fn coupe() -> Vec<Texel> {
    vehicle(crate::garage::Vehicle::Coupe)
}
pub fn vehicle(kind: crate::garage::Vehicle) -> Vec<Texel> {
    let mut m = Mesh::default();
    crate::vehicle::draw_reflection(&mut m, kind);
    pack(&m.vs, true)
}
pub fn damaged_vehicle(kind: crate::garage::Vehicle, car: &crate::sim::Car) -> Vec<Texel> {
    let mut m = Mesh::default();
    crate::vehicle::draw_reflection(&mut m, kind);
    crate::coupe::deform(&mut m.vs, glam::Mat4::IDENTITY, car);
    pack(&m.vs, true)
}
fn pack(vertices: &[Vertex], model: bool) -> Vec<Texel> {
    let mut tris = vec![];
    for face in vertices.chunks_exact(3) {
        let m = face[0].kind;
        if matches!(
            m,
            GROUND | ASPHALT | STRIPE | WATER | GRAVEL | LANDUSE | LEATHER | SCREEN
        ) {
            continue;
        }
        let a = Vec3::from(face[0].pos);
        let b = Vec3::from(face[1].pos);
        let c = Vec3::from(face[2].pos);
        let cross = (b - a).cross(c - a);
        // Avoid spending traversal time on bolts and extremely thin detail.
        if model {
            if cross.length_squared() < 1e-11 {
                continue;
            }
        } else if cross.length_squared() < 0.012 && m != LIGHT {
            continue;
        }
        let rgb = face[0]
            .color
            .iter()
            .fold(0., |v, x| v * 256. + (255. * x).round());
        let card = if m == LEAVES {
            // Texture quarter & which of the two triangles the ray hit.
            (face[0].uv[0] * 4.).round() * 2. + (face[1].uv[1] < 0.5) as u8 as f32
        } else {
            0.
        };
        tris.push(Triangle {
            low: a.min(b).min(c),
            high: a.max(b).max(c),
            data: [
                a.extend(rgb).to_array(),
                (b - a).extend(m).to_array(),
                (c - a).extend(card).to_array(),
            ],
        });
        // Keep all offsets exactly representable and bound the GPU allocation on dense maps.
        if tris.len() >= 1_500_000 {
            break;
        }
    }
    let mut out = vec![];
    if !tris.is_empty() {
        branch(&mut out, &mut tris);
    }
    eprintln!(
        "Reflection BVH: {} triangles, {} texels",
        tris.len(),
        out.len()
    );
    out.resize(out.len().max(1).next_multiple_of(WIDTH), [0.; 4]);
    out
}
#[cfg(test)]
mod tests {
    use super::*;
    fn check(tree: &[Texel], i: usize) -> (usize, usize) {
        let end = tree[i][3] as usize;
        let count = tree[i + 1][3] as usize;
        if count == 0 {
            let (right, l) = check(tree, i + 2);
            let (exit, r) = check(tree, right);
            assert_eq!(exit, end);
            (exit, l + r)
        } else {
            assert_eq!(i + 2 + 3 * count, end);
            (end, count)
        }
    }
    #[test]
    fn reflected_car_has_complete_hierarchy() {
        let tree = coupe();
        let (end, faces) = check(&tree, 0);
        assert!(end <= tree.len() && faces > 1000);
    }
    #[test]
    fn bvh_links_and_padding() {
        let mut mesh = Mesh::default();
        for x in 0..14 {
            mesh.block(Vec3::X * x as f32, Vec3::ONE, 0x794bc8);
        }
        let tree = build(&mesh.vs);
        assert_eq!(tree.len() % WIDTH, 0);
        assert_eq!(check(&tree, 0).1, 14 * 12);
        assert_eq!(build(&[])[0][3], 0.);
    }
}
