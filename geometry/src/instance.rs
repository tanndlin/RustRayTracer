use std::sync::Arc;

use gltf::Node;
use util::{
    HitResult, Interval, Ray, Vec3,
    quat::{from_axis_angle, quat_multiply},
};

use crate::{
    bounds::Bounds,
    hittable::{Hittable, HittableType},
    transform::Transform,
    transpose::{decompose_trs, trs_matrix},
};

#[derive(Debug)]
#[allow(dead_code)]
pub struct Instance {
    pub name: String,
    pub translation: Option<Vec3>,
    pub rotation: Option<[f32; 4]>,
    pub scale: Vec3,
    transform: Transform,
    bounds: Bounds, // World Space
    pub base: Arc<HittableType>,
}

impl Instance {
    pub fn new(
        name: String,
        base: Arc<HittableType>,
        translation: Option<Vec3>,
        rotation: Option<[f32; 4]>,
        scale: Option<Vec3>,
        object_to_world: Option<[[f64; 4]; 4]>,
    ) -> Self {
        // Store the transform as TRS even when given a matrix, so translate/scale/rotate
        // (which rebuild the matrix from TRS) don't discard it.
        let (translation, rotation, scale, object_to_world) = if let Some(matrix) = object_to_world
        {
            let (t, r, s) = decompose_trs(matrix);
            (Some(t), Some(r), s, matrix)
        } else {
            let scale = scale.unwrap_or(Vec3::from(1.0));
            (
                translation,
                rotation,
                scale,
                trs_matrix(translation, rotation, scale),
            )
        };
        let transform = Transform::new(object_to_world);

        Self {
            name,
            translation,
            rotation,
            scale,
            transform,
            bounds: transform.bounds_to_world(base.get_bounds()),
            base,
        }
    }
}

impl Hittable for Instance {
    fn debug_hit_count(&self, ray: &Ray, interval: &Interval) -> u32 {
        if self.get_bounds().hit(ray, interval).is_none() {
            return 0;
        }
        let local = self.transform.ray_to_object(ray, interval);
        self.base.debug_hit_count(&local.ray, &local.interval)
    }

    fn hit(&self, ray: &Ray, interval: &Interval) -> Option<HitResult> {
        self.get_bounds().hit(ray, interval)?;

        let local = self.transform.ray_to_object(ray, interval);
        let hit = self.base.hit(&local.ray, &local.interval)?;
        Some(self.transform.hit_to_world(hit, &local))
    }

    fn get_bounds(&self) -> &Bounds {
        &self.bounds
    }

    fn translate(&mut self, vec: &Vec3) {
        match self.translation {
            Some(t) => self.translation = Some(t + vec),
            None => self.translation = Some(*vec),
        }

        self.recompute_bounds();
    }

    fn scale(&mut self, vec: &Vec3) {
        self.scale = self.scale * *vec;
        self.recompute_bounds();
    }

    fn rotate(&mut self, axis: &Vec3, angle_rad: f32) {
        let rot = from_axis_angle(*axis, angle_rad);
        self.rotation = match self.rotation {
            Some(r) => Some(quat_multiply(rot, r)),
            None => Some(rot),
        };

        self.recompute_bounds();
    }
}

impl TryFrom<(&[Arc<HittableType>], Node)> for Instance {
    type Error = String;

    fn try_from(base_meshes: (&[Arc<HittableType>], Node)) -> Result<Self, Self::Error> {
        let (meshes, node) = base_meshes;
        let mesh_index = node
            .mesh
            .ok_or_else(|| "GLTF node does not have a mesh".to_string())?;

        let object_to_world = node.row_major_matrix();
        let translation = node.translation.map(Vec3::from);
        let rotation = node.rotation.map(|r| {
            let arr: [f64; 4] = r.try_into().unwrap();
            arr.map(|f| f as f32)
        });
        let scale = node.scale.map(Vec3::from);

        let base = meshes
            .get(mesh_index)
            .expect("Mesh index out of bounds for GLTF node")
            .clone();

        Ok(Self::new(
            node.name,
            base,
            translation,
            rotation,
            scale,
            object_to_world,
        ))
    }
}

impl Instance {
    #[allow(dead_code)]
    fn recompute_bounds(&mut self) {
        self.transform = Transform::new(trs_matrix(self.translation, self.rotation, self.scale));
        self.bounds = self.transform.bounds_to_world(self.base.get_bounds());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Sphere;

    #[test]
    fn transforming_matrix_instance_keeps_matrix() {
        // 90° about X (the usual glTF Y-up fix) plus a translation, column-major like glTF.
        let matrix = [
            [1.0, 0.0, 0.0, 1.0],
            [0.0, 0.0, -1.0, 2.0],
            [0.0, 1.0, 0.0, 3.0],
            [0.0, 0.0, 0.0, 1.0],
        ];
        let base = Arc::new(HittableType::Sphere(Sphere::new(
            Vec3::from(0.0),
            1.0,
            None,
        )));
        let mut instance = Instance::new(String::new(), base, None, None, None, Some(matrix));

        instance.translate(&Vec3::new(10.0, 0.0, 0.0));

        let expected = [
            [1.0, 0.0, 0.0, 11.0],
            [0.0, 0.0, -1.0, 2.0],
            [0.0, 1.0, 0.0, 3.0],
            [0.0, 0.0, 0.0, 1.0],
        ];
        let actual = instance.transform.object_to_world();
        for (actual_row, expected_row) in actual.iter().zip(&expected) {
            for (a, e) in actual_row.iter().zip(expected_row) {
                assert!((a - e).abs() < 1e-6);
            }
        }
    }
}
