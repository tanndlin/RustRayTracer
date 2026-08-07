use util::Color;

#[derive(Debug)]
pub struct Texture {
    pub data: Vec<u8>,
    pub width: usize,
    pub height: usize,
}

impl Texture {
    pub fn get(&self, x: usize, y: usize) -> Color {
        let idx = (y * self.width + x) * 3;
        Color::new(
            f32::from(self.data[idx]) / 255.0,
            f32::from(self.data[idx + 1]) / 255.0,
            f32::from(self.data[idx + 2]) / 255.0,
        )
    }

    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    pub fn solid(color: Color, width: usize, height: usize) -> Self {
        let r = (color.x.clamp(0.0, 1.0) * 255.0).round() as u8;
        let g = (color.y.clamp(0.0, 1.0) * 255.0).round() as u8;
        let b = (color.z.clamp(0.0, 1.0) * 255.0).round() as u8;

        let mut data = Vec::with_capacity(width * height * 3);
        for _ in 0..width * height {
            data.extend_from_slice(&[r, g, b]);
        }

        Self {
            data,
            width,
            height,
        }
    }
}
