#![allow(
    clippy::cast_sign_loss,
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss
)]

use clap::Parser;
use geometry::Hittable;
use parser::parse_gltf;
use util::Vec3;

use crate::camera::{Camera, CameraSettings};

mod camera;
mod progress;

#[derive(Parser, Debug)]
#[command(version, about, long_about = None)]
pub struct Args {
    #[arg(short, long, default_value = "10")]
    pub samples: u32,
    /// Output image width in pixels (height follows 16:9)
    #[arg(short, long, default_value = "1000")]
    pub width: u32,
    #[arg(long, default_value = "false")]
    pub debug_aabb: bool,
}

fn main() {
    let args = Args::parse();

    let (mut objects, materials) = parse_gltf("objs/M4/scene.gltf", 0);
    objects[0].scale(&Vec3::new(100.0, 100.0, 100.0));
    objects[0].rotate(&Vec3::new(0.0, 0.0, 1.0), 45.0_f32.to_radians());

    let bounds = objects[0].get_bounds();
    let look_at = (bounds.min + bounds.max) * 0.5;
    let radius = (bounds.max - bounds.min).length() * 0.5;

    let fov_deg = 35.0_f32;
    let distance = radius / (fov_deg.to_radians() / 2.0).tan() * 0.5;
    let direction = Vec3::new(25.0, 20.0, -50.0).normalize();
    let look_from = look_at + direction * distance;

    let camera = Camera::new(
        CameraSettings {
            aspect_ratio: 16.0 / 9.0,
            image_width: args.width,
            samples_per_pixel: args.samples,
            use_background_gradient: true,
            debug_aabb: args.debug_aabb,
            look_from,
            look_at,
            fov: fov_deg as u8,
        },
        materials,
    );
    println!("Rendering...");

    let start = std::time::Instant::now();
    let framebuffer = camera.render(objects);
    let duration = start.elapsed();
    println!("Render time: {duration:?}");

    let file = "output.png";
    image::save_buffer(
        file,
        &framebuffer
            .iter()
            .flat_map(|c| {
                let ir = (255.999 * c.x.clamp(0.0, 0.999)) as u8;
                let ig = (255.999 * c.y.clamp(0.0, 0.999)) as u8;
                let ib = (255.999 * c.z.clamp(0.0, 0.999)) as u8;
                [ir, ig, ib]
            })
            .collect::<Vec<u8>>(),
        camera.image_width,
        camera.image_height,
        image::ColorType::Rgb8,
    )
    .unwrap();
    println!("Saved to {file}");
}
