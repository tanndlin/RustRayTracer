use util::{HitResult, Interval, Ray, Vec3};

use crate::{
    Bounds,
    transpose::{
        mat3_inverse_transpose, mat4_inverse, mat4_transform_dir, mat4_transform_point,
        transform_bounds_with_matrix,
    },
};

type Mat4 = [[f64; 4]; 4];

/// An object-to-world matrix together with its cached inverse and normal matrix.
#[derive(Debug, Clone, Copy)]
pub struct Transform {
    object_to_world: Mat4,
    world_to_object: Mat4,
    normal_matrix: Mat4,
}

/// A world-space ray and interval expressed in object space.
pub struct LocalRay {
    pub ray: Ray,
    pub interval: Interval,
    /// Object-space distance per unit of world-space distance
    t_scale: f32,
}

impl Transform {
    pub fn new(object_to_world: Mat4) -> Self {
        Self {
            object_to_world,
            world_to_object: mat4_inverse(object_to_world),
            normal_matrix: mat3_inverse_transpose(object_to_world),
        }
    }

    pub fn object_to_world(&self) -> Mat4 {
        self.object_to_world
    }

    pub fn bounds_to_world(&self, local: &Bounds) -> Bounds {
        transform_bounds_with_matrix(local, self.object_to_world)
    }

    pub fn ray_to_object(&self, ray: &Ray, interval: &Interval) -> LocalRay {
        let origin = mat4_transform_point(self.world_to_object, ray.origin);
        let dir = mat4_transform_dir(self.world_to_object, &ray.dir);
        let t_scale = dir.length();

        LocalRay {
            ray: Ray::new(origin, dir.normalize()),
            interval: Interval::new(interval.min * t_scale, interval.max * t_scale),
            t_scale,
        }
    }

    /// Converts a hit found with `local` back to world space.
    pub fn hit_to_world(&self, mut hit: HitResult, local: &LocalRay) -> HitResult {
        hit.t /= local.t_scale;
        hit.point = mat4_transform_point(self.object_to_world, hit.point);
        hit.normal = mat4_transform_dir(self.normal_matrix, &hit.normal).normalize();

        if let Some((tangent, bitangent)) = hit.tangent {
            let n = hit.normal;
            // Tangents transform like edges; re-orthogonalize since non-uniform scale skews them
            let t = mat4_transform_dir(self.object_to_world, &tangent);
            let t = (t - n * t.dot(&n)).normalize();

            // Rebuild the bitangent, keeping the side the original pointed to so mirrored
            // transforms and back faces keep their handedness
            let b = mat4_transform_dir(self.object_to_world, &bitangent);
            let mut new_b = Vec3::cross(&n, &t);
            if new_b.dot(&b) < 0.0 {
                new_b = -new_b;
            }
            hit.tangent = Some((t, new_b.normalize()));
        }

        hit
    }
}
