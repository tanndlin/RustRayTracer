#![allow(clippy::similar_names, clippy::many_single_char_names)]

use util::{
    HitResult, Interval, Normalized, Point, Ray, Unnormalized, Vec3,
    quat::{self, quat_rotate},
};

use crate::{bounds::Bounds, hittable::Hittable};

#[derive(Debug)]
#[allow(dead_code)]
pub struct Tri {
    v0: Point,
    v1: Point,
    v2: Point,

    pub normals: Option<(Vec3<Normalized>, Vec3<Normalized>, Vec3<Normalized>)>,
    pub uvs: Option<(Vec3, Vec3, Vec3)>,
    tangents: Option<[[f32; 4]; 3]>,
    face_normal: Vec3,
    pub edge_ab: Vec3,
    pub edge_ac: Vec3,
    bounds: Bounds,

    material_index: Option<usize>,
}

impl Tri {
    pub fn new(
        v0: Point,
        v1: Point,
        v2: Point,
        normals: Option<(Vec3<Normalized>, Vec3<Normalized>, Vec3<Normalized>)>,
        uvs: Option<(Vec3, Vec3, Vec3)>,
        tangents: Option<[[f32; 4]; 3]>,
        material_index: Option<usize>,
    ) -> Self {
        let edge_ab = v1 - v0;
        let edge_ac = v2 - v0;
        let face_normal = Vec3::cross(&edge_ab, &edge_ac);
        let bounds = Bounds {
            min: Point::min(&v0, &Point::min(&v1, &v2)) - Point::new(1e-6, 1e-6, 1e-6),
            max: Point::max(&v0, &Point::max(&v1, &v2)) + Point::new(1e-6, 1e-6, 1e-6),
        };

        let tangents = if let Some(t) = tangents {
            Some(t)
        } else if let Some(uvs) = uvs {
            let t = compute_tangent(v0, v1, v2, uvs.0, uvs.1, uvs.2);
            Some([t, t, t])
        } else {
            None
        };

        Tri {
            v0,
            v1,
            v2,
            normals,
            uvs,
            tangents,
            face_normal,
            edge_ab,
            edge_ac,
            bounds,
            material_index,
        }
    }

    pub(crate) fn positions(&self) -> [Point; 3] {
        [self.v0, self.v1, self.v2]
    }

    pub(crate) fn tangents(&self) -> Option<[[f32; 4]; 3]> {
        self.tangents
    }

    pub(crate) fn material_index(&self) -> Option<usize> {
        self.material_index
    }

    fn recompute_derived(&mut self) {
        self.edge_ab = self.v1 - self.v0;
        self.edge_ac = self.v2 - self.v0;
        self.face_normal = Vec3::cross(&self.edge_ab, &self.edge_ac);
        self.bounds = Bounds {
            min: Point::min(&self.v0, &Point::min(&self.v1, &self.v2))
                - Point::new(1e-6, 1e-6, 1e-6),
            max: Point::max(&self.v0, &Point::max(&self.v1, &self.v2))
                + Point::new(1e-6, 1e-6, 1e-6),
        };
    }
}

impl Hittable for Tri {
    fn hit(&self, r: &Ray, interval: &Interval) -> Option<HitResult> {
        let ao = r.origin - self.v0;
        let dao = Vec3::cross(&ao, &r.dir);

        // Parallel check
        let determinant = -r.dir.dot(&self.face_normal);
        // // TODO: Respect double_sided on the material
        if determinant.abs() < 1e-6 {
            return None;
        }

        let is_frontface = determinant > 0.0;

        let inv_det = 1.0 / determinant;

        // Calculate dst to triangle
        let dst = ao.dot(&self.face_normal) * inv_det;
        if !interval.contains(dst) {
            return None;
        }

        let bary_u = self.edge_ac.dot(&dao) * inv_det;
        if !(0.0..=1.0).contains(&bary_u) {
            return None;
        }

        let bary_v = -self.edge_ab.dot(&dao) * inv_det;
        if bary_v < 0.0 || bary_u + bary_v > 1.0 {
            return None;
        }

        // Check the interpolated normal before normalizing, since normalize() maps
        // degenerate input to +X instead of failing. Opposing vertex normals can cancel out.
        let mut normal = match self.normals {
            Some((n0, n1, n2)) => {
                let w = 1.0 - bary_u - bary_v;
                let interpolated = n0 * w + n1 * bary_u + n2 * bary_v;
                if interpolated.is_finite() && interpolated.length_squared() > 1e-8 {
                    interpolated.normalize()
                } else {
                    self.face_normal.normalize()
                }
            }
            None => self.face_normal.normalize(),
        };

        if determinant < 0.0 {
            normal = -normal;
        }

        let point = r.at(dst);
        let (u, v) = if let Some((uv0, uv1, uv2)) = self.uvs {
            let w = 1.0 - bary_u - bary_v;
            let uv = uv0 * w + uv1 * bary_u + uv2 * bary_v;
            (uv.x, uv.y)
        } else {
            (0.0, 0.0)
        };

        let tangent = if let Some(tangents) = self.tangents {
            let t0 = tangents[0];
            let t1 = tangents[1];
            let t2 = tangents[2];

            let w = 1.0 - bary_u - bary_v;
            let t = Vec3::new(
                t0[0] * w + t1[0] * bary_u + t2[0] * bary_v,
                t0[1] * w + t1[1] * bary_u + t2[1] * bary_v,
                t0[2] * w + t1[2] * bary_u + t2[2] * bary_v,
            )
            .normalize();
            let handedness = t0[3]; // W should be constant across the triangle
            let bitangent = Vec3::cross(&normal, &t) * handedness;
            Some((t, bitangent.normalize()))
        } else {
            None
        };

        Some(HitResult {
            normal,
            tangent,
            t: dst,
            point,
            u,
            v,
            material_index: self.material_index,
            front_face: is_frontface,
        })
    }

    fn get_bounds(&self) -> &Bounds {
        &self.bounds
    }

    fn translate(&mut self, vec: &Vec3) {
        self.v0 = self.v0 + *vec;
        self.v1 = self.v1 + *vec;
        self.v2 = self.v2 + *vec;

        self.recompute_derived();
    }

    fn scale(&mut self, s: &Vec3) {
        self.v0 = self.v0 * *s;
        self.v1 = self.v1 * *s;
        self.v2 = self.v2 * *s;

        // Normals transform by the inverse transpose, which for a diagonal scale is 1/s
        if let Some((n0, n1, n2)) = self.normals {
            let scale_normal =
                |n: Vec3<Normalized>| Vec3::new(n.x / s.x, n.y / s.y, n.z / s.z).normalize();
            self.normals = Some((scale_normal(n0), scale_normal(n1), scale_normal(n2)));
        }

        // Tangents transform like edges. A mirroring scale flips the bitangent's handedness.
        if let Some(tangents) = &mut self.tangents {
            let handedness = if s.x * s.y * s.z < 0.0 { -1.0 } else { 1.0 };
            for t in tangents {
                let dir = Vec3::new(t[0] * s.x, t[1] * s.y, t[2] * s.z).normalize();
                *t = [dir.x, dir.y, dir.z, t[3] * handedness];
            }
        }

        self.recompute_derived();
    }

    fn rotate(&mut self, axis: &Vec3, angle_rad: f32) {
        let quat = quat::from_axis_angle(*axis, angle_rad);
        self.v0 = quat_rotate(quat, self.v0);
        self.v1 = quat_rotate(quat, self.v1);
        self.v2 = quat_rotate(quat, self.v2);

        if let Some((n0, n1, n2)) = self.normals {
            self.normals = Some((
                quat_rotate(quat, n0).normalize(),
                quat_rotate(quat, n1).normalize(),
                quat_rotate(quat, n2).normalize(),
            ));
        }

        if let Some(tangents) = &mut self.tangents {
            for t in tangents {
                let dir = quat_rotate(quat, Vec3::<Unnormalized>::new(t[0], t[1], t[2]));
                *t = [dir.x, dir.y, dir.z, t[3]];
            }
        }

        self.recompute_derived();
    }
}

fn compute_tangent(v0: Vec3, v1: Vec3, v2: Vec3, uv0: Vec3, uv1: Vec3, uv2: Vec3) -> [f32; 4] {
    let edge1 = v1 - v0;
    let edge2 = v2 - v0;
    let duv1 = uv1 - uv0;
    let duv2 = uv2 - uv0;

    let denom = duv1.x * duv2.y - duv2.x * duv1.y;
    if denom.abs() < 1e-6 {
        return [1.0, 0.0, 0.0, 1.0]; // fallback tangent
    }
    let f = 1.0 / denom;

    let tangent = Vec3::new(
        f * (duv2.y * edge1.x - duv1.y * edge2.x),
        f * (duv2.y * edge1.y - duv1.y * edge2.y),
        f * (duv2.y * edge1.z - duv1.y * edge2.z),
    )
    .normalize();

    [tangent.x, tangent.y, tangent.z, 1.0] // handedness 1.0, compute properly if needed
}
