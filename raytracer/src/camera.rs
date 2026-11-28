use std::f32::consts::PI;
use std::ops::Range;

const MAX_BOUNCES: u32 = 100;
const TILE_SIZE: u32 = 8;

use geometry::{AABB, Hittable, HittableType};
use material::{LambertianBase, Material, MaterialType};
use rand::RngExt;
use util::{Color, Interval, Point, Ray, THREAD_RNG, Unnormalized, Vec3};

use crate::progress::make_progress_bar;

pub struct Camera {
    pub image_width: u32,
    pub image_height: u32,
    samples_per_pixel: u32,
    look_from: Point,
    materials: Vec<MaterialType>,
    default_material: MaterialType,
    pixel_delta_u: Vec3,
    pixel_delta_v: Vec3,
    pixel00_loc: Vec3,
    total_pixels: u32,
    use_background_gradient: bool,
    pub debug_aabb: bool,
}

#[derive(Clone, Copy)]
pub struct CameraSettings {
    pub aspect_ratio: f32,
    pub image_width: u32,
    pub samples_per_pixel: u32,
    pub use_background_gradient: bool,
    pub debug_aabb: bool,
    pub look_from: Point,
    pub look_at: Point,
    pub fov: u8,
}

impl Camera {
    pub fn new(settings: CameraSettings, materials: Vec<MaterialType>) -> Self {
        let CameraSettings {
            aspect_ratio,
            image_width,
            samples_per_pixel,
            use_background_gradient,
            debug_aabb,
            look_from,
            look_at,
            fov,
        } = settings;

        let image_height = (image_width as f32 / aspect_ratio) as u32;

        let up = Vec3::new(0.0, 1.0, 0.0).normalize();

        let theta = degrees_to_radians(fov);
        let h = f32::tan(theta / 2.0);
        let viewport_height = 2.0 * h;
        let viewport_width = viewport_height * image_width as f32 / image_height as f32;

        // Calculate the u,v,w unit basis vectors for the camera coordinate frame.
        let w = (look_from - look_at).normalize();
        let u = Vec3::cross(&up, &w).normalize();
        let v = Vec3::cross(&w, &u);

        // Calculate the vectors across the horizontal and down the vertical viewport edges.
        let viewport_u = u * viewport_width; // Vector across viewport horizontal edge
        let viewport_v = -v * viewport_height; // Vector down viewport vertical edge

        // Calculate the location of the upper left pixel.
        let viewport_upper_left = look_from - w - viewport_u * 0.5 - viewport_v * 0.5;

        // Calculate the horizontal and vertical delta vectors to the next pixel.
        let pixel_delta_u = viewport_u * 1.0 / image_width as f32;
        let pixel_delta_v = viewport_v * 1.0 / image_height as f32;
        let pixel00_loc = viewport_upper_left + pixel_delta_u * 0.5 + pixel_delta_v * 0.5;

        let total_pixels = image_width * image_height;

        let default_material = MaterialType::Lambertian(LambertianBase {
            name: "Default".to_owned(),
            albedo: Color::new(1.0, 0.0, 1.0),
            normal_texture: None,
            orm: Vec3::new(1.0, 1.0, 0.0),
            alpha: 1.0,
        });

        Camera {
            image_width,
            image_height,
            samples_per_pixel,
            look_from,
            materials,
            default_material,
            pixel_delta_u,
            pixel_delta_v,
            pixel00_loc,
            total_pixels,
            use_background_gradient,
            debug_aabb,
        }
    }

    pub fn render(&self, objects: Vec<HittableType>) -> Vec<Color> {
        // Create top-level node with BVH
        let aabb = AABB::new(objects);

        let num_tiles =
            self.image_width.div_ceil(TILE_SIZE) * self.image_height.div_ceil(TILE_SIZE);
        let tiles = self.collect_tiles(num_tiles, &aabb);

        // Scatter each tile's rows into their place in the row-major framebuffer.
        let mut framebuffer = vec![Color::zero(); self.total_pixels as usize];
        for (tile_index, tile) in (0..num_tiles).zip(tiles) {
            let (xs, ys) = self.tile_bounds(tile_index);
            let tile_width = xs.len();
            for (y, row) in ys.zip(tile.chunks_exact(tile_width)) {
                let start = (y * self.image_width + xs.start) as usize;
                framebuffer[start..start + tile_width].copy_from_slice(row);
            }
        }
        framebuffer
    }

    /// Tiles are numbered row-major across the tile grid.
    fn tile_bounds(&self, tile_index: u32) -> (Range<u32>, Range<u32>) {
        let tiles_x = self.image_width.div_ceil(TILE_SIZE);
        let x0 = (tile_index % tiles_x) * TILE_SIZE;
        let y0 = (tile_index / tiles_x) * TILE_SIZE;
        (
            x0..(x0 + TILE_SIZE).min(self.image_width),
            y0..(y0 + TILE_SIZE).min(self.image_height),
        )
    }

    #[cfg(feature = "multithreading")]
    fn collect_tiles(&self, num_tiles: u32, objects: &AABB) -> Vec<Vec<Vec3>> {
        use indicatif::ParallelProgressIterator;
        use rayon::prelude::*;

        (0..num_tiles)
            .into_par_iter()
            // Expensive tiles cluster together, and without this rayon hands a run
            // of adjacent ones to a single thread
            .with_max_len(1)
            .progress_with(make_progress_bar(u64::from(num_tiles)))
            .map(|tile_index| self.render_tile(tile_index, objects))
            .collect()
    }

    #[cfg(not(feature = "multithreading"))]
    fn collect_tiles(&self, num_tiles: u32, objects: &AABB) -> Vec<Vec<Vec3>> {
        use indicatif::ProgressIterator;
        (0..num_tiles)
            .progress_with(make_progress_bar(num_tiles as u64))
            .map(|tile_index| self.render_tile(tile_index, objects))
            .collect()
    }

    fn render_tile(&self, tile_index: u32, objects: &AABB) -> Vec<Vec3> {
        let (xs, ys) = self.tile_bounds(tile_index);
        let mut tile_buffer = Vec::with_capacity(xs.len() * ys.len());
        for j in ys {
            for i in xs.clone() {
                tile_buffer.push(self.render_pixel(i, j, objects));
            }
        }
        tile_buffer
    }

    fn render_pixel(&self, i: u32, j: u32, objects: &AABB) -> Color {
        let pixel_center =
            self.pixel00_loc + self.pixel_delta_u * i as f32 + self.pixel_delta_v * j as f32;

        let ray_dir = (pixel_center - self.look_from).normalize();
        let mut color = Color::zero();
        for _ in 0..self.samples_per_pixel {
            let (dx, dy) = THREAD_RNG.with(|rng| {
                let mut rng = rng.borrow_mut();
                (rng.random::<f32>() - 0.5, rng.random::<f32>() - 0.5)
            });
            let sample_point = pixel_center + self.pixel_delta_u * dx + self.pixel_delta_v * dy;
            let ray = Ray::new(self.look_from, (sample_point - self.look_from).normalize());
            color = color + self.ray_color(ray, objects);
        }
        let mut color = color / self.samples_per_pixel as f32;

        if self.debug_aabb {
            const AABB_ALPHA: f32 = 0.50;
            const MAX_COUNT: f32 = 1000.0;
            let interval = Interval {
                min: 0.00001,
                max: f32::INFINITY,
            };

            let debug_ray = Ray::new(self.look_from, ray_dir);
            let count = objects.debug_hit_count(&debug_ray, &interval);
            if count > 0 {
                let t = (count as f32 / MAX_COUNT).min(1.0);
                // cyan (few nodes) → red (many nodes)
                let aabb_color = Color::new(t, 1.0 - t, 1.0 - t);
                color = color * (1.0 - AABB_ALPHA) + aabb_color * AABB_ALPHA;
            }
        }

        color
    }

    fn ray_color(&self, mut ray: Ray, objects: &AABB) -> Vec3<Unnormalized> {
        let mut depth = 0;
        let mut attenuation = Color::new(1.0, 1.0, 1.0);
        while depth < MAX_BOUNCES {
            let interval = Interval {
                min: 0.00001,
                max: f32::INFINITY,
            };

            if let Some(hit) = objects.hit(&ray, &interval) {
                let material = match hit.material_index {
                    Some(mat_index) => &self.materials[mat_index],
                    None => &self.default_material,
                };
                if matches!(material, MaterialType::Emissive(_)) {
                    return attenuation * material.scatter(&ray, &hit).1;
                }

                let (scattered_ray, new_color) = material.scatter(&ray, &hit);
                attenuation = attenuation * new_color;
                ray = scattered_ray;
                depth += 1;
            } else {
                // Background gradient
                if self.use_background_gradient {
                    let t = f32::midpoint(ray.dir.y, 1.0);
                    return attenuation
                        * (Color::new(1.0 - t, 1.0 - t, 1.0 - t) + Color::new(0.5, 0.7, 1.0) * t);
                }

                return Color::zero();
            }
        }

        Color::zero()
    }
}

fn degrees_to_radians(fov: u8) -> f32 {
    f32::from(fov) / 180.0 * PI
}
