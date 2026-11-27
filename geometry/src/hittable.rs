use enum_dispatch::enum_dispatch;
use gltf::{GltfData, GltfMesh};
use util::{HitResult, Interval, Ray, Vec3};

use crate::{
    bounds::Bounds, instance::Instance, mesh::Mesh, parent::Parent, sphere::Sphere, tri::Tri,
};

#[allow(dead_code)]
#[enum_dispatch]
pub trait Hittable {
    fn hit(&self, ray: &Ray, interval: &Interval) -> Option<HitResult>;
    fn get_bounds(&self) -> &Bounds;
    fn translate(&mut self, vec: &Vec3);
    fn scale(&mut self, vec: &Vec3);
    fn rotate(&mut self, axis: &Vec3, angle_rad: f32);
    fn debug_hit_count(&self, _ray: &Ray, _interval: &Interval) -> u32 {
        0
    }
    fn subdivide(&mut self, _depth: u32) {}
}

#[enum_dispatch(Hittable)]
#[derive(Debug)]
#[allow(dead_code)]
pub enum HittableType {
    Sphere(Sphere),
    Tri(Tri),
    Mesh(Mesh),
    Instance(Box<Instance>),
    Parent(Box<Parent>),
}

// For Box<T> in enum_dispatch.
impl<T: Hittable + ?Sized> Hittable for Box<T> {
    fn hit(&self, ray: &Ray, interval: &Interval) -> Option<HitResult> {
        (**self).hit(ray, interval)
    }
    fn get_bounds(&self) -> &Bounds {
        (**self).get_bounds()
    }
    fn translate(&mut self, vec: &Vec3) {
        (**self).translate(vec);
    }
    fn scale(&mut self, vec: &Vec3) {
        (**self).scale(vec);
    }
    fn rotate(&mut self, axis: &Vec3, angle_rad: f32) {
        (**self).rotate(axis, angle_rad);
    }
    fn debug_hit_count(&self, ray: &Ray, interval: &Interval) -> u32 {
        (**self).debug_hit_count(ray, interval)
    }
    fn subdivide(&mut self, depth: u32) {
        (**self).subdivide(depth);
    }
}

impl HittableType {
    pub fn from_gltf_mesh(
        gltf_mesh: &GltfMesh,
        gltf_data: &GltfData,
        binary: &[&[u8]],
        mat_offset: usize,
    ) -> Self {
        HittableType::Mesh(Mesh::from_gltf_mesh(
            gltf_mesh, gltf_data, binary, mat_offset,
        ))
    }
}
