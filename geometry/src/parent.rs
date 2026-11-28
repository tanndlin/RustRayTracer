use util::{HitResult, Interval, Ray, Vec3, quat::from_axis_angle};

use crate::{
    Bounds, Hittable, HittableType,
    transform::Transform,
    transpose::{mat4_multiply, trs_matrix},
};

#[derive(Debug)]
pub struct Parent {
    pub name: String,
    pub children: Vec<HittableType>,
    transform: Transform,
    local_bounds: Bounds, // children bounds in parent-local space
    bounds: Bounds,       // world-space bounds
}

impl Parent {
    pub fn new(
        name: String,
        translation: Option<Vec3>,
        rotation: Option<[f32; 4]>,
        scale: Option<Vec3>,
        object_to_world: Option<[[f64; 4]; 4]>,
        children: Vec<HittableType>,
    ) -> Self {
        let scale = scale.unwrap_or(Vec3::from(1.0));

        let object_to_world =
            object_to_world.unwrap_or_else(|| trs_matrix(translation, rotation, scale));
        let transform = Transform::new(object_to_world);

        let local_bounds = Bounds::from(&children);
        let bounds = transform.bounds_to_world(&local_bounds);

        Parent {
            name,
            children,
            transform,
            local_bounds,
            bounds,
        }
    }

    fn apply_transform(&mut self, inc: [[f64; 4]; 4]) {
        self.transform = Transform::new(mat4_multiply(self.transform.object_to_world(), inc)); // swap order
        self.bounds = self.transform.bounds_to_world(&self.local_bounds);
    }
}

impl Hittable for Parent {
    fn hit(&self, ray: &Ray, interval: &Interval) -> Option<HitResult> {
        self.get_bounds().hit(ray, interval)?;

        // Object-space t is a fixed multiple of world-space t, so the closest local hit
        // is also the closest world hit.
        let local = self.transform.ray_to_object(ray, interval);
        let closest_hit = self
            .children
            .iter()
            .filter_map(|child| child.hit(&local.ray, &local.interval))
            .min_by(|a, b| a.t.total_cmp(&b.t))?;

        Some(self.transform.hit_to_world(closest_hit, &local))
    }

    fn get_bounds(&self) -> &Bounds {
        &self.bounds
    }

    fn translate(&mut self, vec: &Vec3) {
        self.apply_transform(trs_matrix(Some(*vec), None, Vec3::from(1.0)));
    }

    fn scale(&mut self, vec: &Vec3) {
        self.apply_transform(trs_matrix(None, None, *vec));
    }

    fn rotate(&mut self, axis: &Vec3, angle_rad: f32) {
        let rotation = from_axis_angle(*axis, angle_rad);
        self.apply_transform(trs_matrix(None, Some(rotation), Vec3::from(1.0)));
    }

    fn debug_hit_count(&self, ray: &Ray, interval: &Interval) -> u32 {
        if self.get_bounds().hit(ray, interval).is_none() {
            return 0;
        }

        // Children live in parent-local space, so transform the ray the same way `hit` does.
        let local = self.transform.ray_to_object(ray, interval);
        self.children
            .iter()
            .map(|child| child.debug_hit_count(&local.ray, &local.interval))
            .sum()
    }
}
