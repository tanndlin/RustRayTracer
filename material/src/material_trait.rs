use std::sync::Arc;

use enum_dispatch::enum_dispatch;
use util::{Color, HitResult, Ray};

use crate::{
    dielectric::Dielectric, emissive::Emissive, lambertian::LambertianBase, texture::Texture,
};

#[enum_dispatch]
pub trait Material: Send + Sync {
    fn scatter(&self, ray: &Ray, hit_record: &HitResult) -> (Ray, Color);
    fn get_name(&self) -> &str;
}

#[allow(dead_code)]
#[enum_dispatch(Material)]
#[derive(Debug)]
pub enum MaterialType {
    Lambertian(LambertianBase<Color, Color>),
    TextureLambertian(LambertianBase<Arc<Texture>, Arc<Texture>>),
    Emissive(Emissive),
    Dielectric(Dielectric),
}
