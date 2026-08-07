use std::sync::Arc;

use util::{Color, HitResult, Ray};

use crate::{
    dielectric::Dielectric, emissive::Emissive, lambertian::LambertianBase, texture::Texture,
};

pub trait Material: Send + Sync {
    fn scatter(&self, ray: &Ray, hit_record: &HitResult) -> (Ray, Color);
    fn get_name(&self) -> &str;
}

#[allow(dead_code)]
#[derive(Debug)]
pub enum MaterialType {
    Lambertian(LambertianBase<Color, Color>),
    TextureLambertian(LambertianBase<Arc<Texture>, Arc<Texture>>),
    Emissive(Emissive),
    Dielectric(Dielectric),
}

impl Material for MaterialType {
    fn scatter(&self, ray: &Ray, hit_record: &HitResult) -> (Ray, Color) {
        match self {
            MaterialType::Lambertian(mat) => mat.scatter(ray, hit_record),
            MaterialType::TextureLambertian(mat) => mat.scatter(ray, hit_record),
            MaterialType::Emissive(mat) => mat.scatter(ray, hit_record),
            MaterialType::Dielectric(mat) => mat.scatter(ray, hit_record),
        }
    }

    fn get_name(&self) -> &str {
        match self {
            MaterialType::Lambertian(mat) => mat.get_name(),
            MaterialType::TextureLambertian(mat) => mat.get_name(),
            MaterialType::Emissive(mat) => mat.get_name(),
            MaterialType::Dielectric(mat) => mat.get_name(),
        }
    }
}
