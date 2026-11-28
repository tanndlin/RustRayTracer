#![allow(dead_code)]
use serde::Deserialize;

#[derive(Deserialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct GltfData {
    pub asset: Asset,
    pub scene: usize,
    pub scenes: Vec<Scene>,
    pub nodes: Vec<Node>,
    pub materials: Vec<Material>,
    pub meshes: Vec<Mesh>,
    #[serde(default)]
    pub textures: Vec<TextureElement>,
    #[serde(default)]
    pub images: Vec<Image>,
    pub accessors: Vec<Accessor>,
    pub buffer_views: Vec<BufferView>,
    #[serde(default)]
    pub samplers: Vec<Sampler>,
    pub buffers: Vec<Buffer>,
}

#[derive(Deserialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Accessor {
    pub buffer_view: usize,
    pub component_type: ComponentType,
    pub count: usize,
    pub max: Option<Vec<f64>>,
    pub min: Option<Vec<f64>>,
    pub byte_offset: Option<usize>,
    #[serde(rename = "type")]
    pub r#type: AccessorType,
}

#[derive(Debug)]
pub enum ComponentType {
    Byte,
    UnsignedByte,
    Short,
    UnsignedShort,
    UnsignedInt,
    Float,
}

impl TryFrom<usize> for ComponentType {
    type Error = String;

    fn try_from(value: usize) -> Result<Self, Self::Error> {
        match value {
            5120 => Ok(ComponentType::Byte),
            5121 => Ok(ComponentType::UnsignedByte),
            5122 => Ok(ComponentType::Short),
            5123 => Ok(ComponentType::UnsignedShort),
            5125 => Ok(ComponentType::UnsignedInt),
            5126 => Ok(ComponentType::Float),
            _ => Err(format!("Unknown component type: {value}")),
        }
    }
}

impl<'de> Deserialize<'de> for ComponentType {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let value = usize::deserialize(d)?;
        ComponentType::try_from(value).map_err(serde::de::Error::custom)
    }
}

#[derive(Deserialize, Debug)]
pub enum AccessorType {
    #[serde(rename = "SCALAR")]
    Scalar,
    #[serde(rename = "VEC2")]
    Vec2,
    #[serde(rename = "VEC3")]
    Vec3,
    #[serde(rename = "VEC4")]
    Vec4,
    #[serde(rename = "MAT2")]
    Mat2,
    #[serde(rename = "MAT3")]
    Mat3,
    #[serde(rename = "MAT4")]
    Mat4,
}

#[derive(Deserialize, Debug)]
pub struct Asset {
    generator: String,
    version: String,
}

#[derive(Deserialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct BufferView {
    pub buffer: usize,
    pub byte_length: usize,
    pub byte_offset: Option<usize>,
    pub target: Option<usize>,
}

#[derive(Deserialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Buffer {
    byte_length: usize,
    pub uri: Option<String>,
}

#[derive(Deserialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Image {
    // Should either have buffer_view, mime_type, and name; or uri
    pub buffer_view: Option<usize>,
    pub mime_type: Option<MimeType>,
    pub name: Option<String>,
    pub uri: Option<String>,
}

#[derive(Debug, Clone, Copy)]
pub enum MimeType {
    ImagePng,
    ImageJpeg,
}

impl<'de> Deserialize<'de> for MimeType {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        match String::deserialize(d)?.as_str() {
            "image/png" => Ok(MimeType::ImagePng),
            "image/jpg" | "image/jpeg" => Ok(MimeType::ImageJpeg),
            other => Err(serde::de::Error::custom(format!(
                "Unknown mime type: {other}"
            ))),
        }
    }
}
#[derive(Deserialize, Debug, Default)]
pub struct MaterialExtensions {
    #[serde(rename = "KHR_materials_transmission")]
    pub transmission: Option<MaterialsTransmission>,
    #[serde(rename = "KHR_materials_ior")]
    pub ior: Option<MaterialsIor>,
}

#[derive(Deserialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct MaterialsTransmission {
    pub transmission_factor: f64,
}

#[derive(Deserialize, Debug)]
pub struct MaterialsIor {
    pub ior: f64,
}

#[derive(Deserialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Material {
    pub name: String,
    pub double_sided: Option<bool>,
    pub normal_texture: Option<Texture>,
    pub pbr_metallic_roughness: Option<PbrMetallicRoughness>,
    #[serde(default)]
    pub extensions: MaterialExtensions,
}

#[derive(Deserialize, Debug)]
pub struct Texture {
    pub index: usize,
}

#[derive(Deserialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct PbrMetallicRoughness {
    pub base_color_texture: Option<Texture>,
    metallic_factor: Option<f64>,
    pub metallic_roughness_texture: Option<Texture>,
    pub base_color_factor: Option<Vec<f64>>,
    pub roughness_factor: Option<f64>,
}

#[derive(Deserialize, Debug)]
pub struct Mesh {
    pub name: String,
    pub primitives: Vec<Primitive>,
}

#[derive(Deserialize, Debug)]
pub struct Primitive {
    pub attributes: Attributes,
    pub indices: usize,
    pub material: Option<usize>,
}

#[derive(Deserialize, Debug)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub struct Attributes {
    pub position: usize,
    pub normal: usize,
    pub tangent: Option<usize>,
    pub texcoord_0: usize,
}

#[derive(Deserialize, Clone, Debug)]
pub struct Node {
    pub mesh: Option<usize>,
    pub name: String,
    pub rotation: Option<Vec<f64>>,
    pub scale: Option<Vec<f64>>,
    pub translation: Option<Vec<f64>>,
    pub children: Option<Vec<usize>>,
    pub matrix: Option<[f64; 16]>,
}

impl Node {
    /// The node's `matrix`, converted from glTF's column-major layout to row-major.
    pub fn row_major_matrix(&self) -> Option<[[f64; 4]; 4]> {
        self.matrix.map(|m| {
            [
                [m[0], m[4], m[8], m[12]],
                [m[1], m[5], m[9], m[13]],
                [m[2], m[6], m[10], m[14]],
                [m[3], m[7], m[11], m[15]],
            ]
        })
    }
}

#[derive(Deserialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Sampler {
    mag_filter: i64,
    min_filter: i64,
}

#[derive(Deserialize, Debug)]
pub struct Scene {
    name: String,
    pub nodes: Vec<usize>,
}

#[derive(Deserialize, Debug)]
pub struct TextureElement {
    pub sampler: usize,
    pub source: usize, // image index
}

impl ComponentType {
    pub fn size(&self) -> usize {
        match self {
            ComponentType::Byte | ComponentType::UnsignedByte => 1,
            ComponentType::Short | ComponentType::UnsignedShort => 2,
            ComponentType::UnsignedInt | ComponentType::Float => 4,
        }
    }
}
