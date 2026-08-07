use std::{fs::read_to_string, path::Path, sync::Arc};

use geometry::{HittableType, Instance, Parent};
use gltf::{GltfData, Material, Node, PbrMetallicRoughness};
use material::{Dielectric, LambertianBase, MaterialType, Texture};
use rayon::iter::{IntoParallelIterator, ParallelIterator};
use util::Vec3;

use crate::glb::glb_parser::load_texture;

pub fn parse_gltf(path: &str, mat_offset: usize) -> (Vec<HittableType>, Vec<MaterialType>) {
    let gltf_data = read_to_string(path).expect("Failed to read .gltf file");
    let gltf_data: GltfData = serde_json::from_str(&gltf_data).expect("Failed to parse .gltf file");

    // prepend the directory of the gltf file to the buffer uris
    let base_path = Path::new(path)
        .parent()
        .expect("Failed to get parent directory of .gltf file");

    let buffers = gltf_data
        .buffers
        .iter()
        .map(|buffer| {
            let uri = buffer.uri.as_ref().expect("Buffer URI is missing");
            let buffer_path = base_path.join(uri);
            std::fs::read(buffer_path).expect("Failed to read buffer file")
        })
        .collect::<Vec<_>>();

    let binary = buffers.iter().map(Vec::as_slice).collect::<Vec<_>>();
    assemble_scene(gltf_data, &binary, mat_offset, base_path)
}

pub fn assemble_scene(
    gltf_data: GltfData,
    binary_chunk: &[&[u8]],
    mat_offset: usize,
    base_path: &Path,
) -> (Vec<HittableType>, Vec<MaterialType>) {
    let scene = gltf_data
        .scenes
        .get(gltf_data.scene)
        .expect("Scene index out of bounds");

    let instance_bases = gltf_data
        .meshes
        .iter()
        .map(|mesh| {
            Arc::new(HittableType::from_gltf_mesh(
                mesh,
                &gltf_data,
                binary_chunk,
                mat_offset,
            ))
        })
        .collect::<Vec<_>>();

    println!("Parsed {} meshes", instance_bases.len());

    // Nodes are the instances of the meshes
    let nodes = scene
        .nodes
        .iter()
        .map(|&node_index| {
            gltf_data
                .nodes
                .get(node_index)
                .expect("Node index out of bounds")
        })
        .collect::<Vec<_>>();

    let instances: Vec<HittableType> = nodes
        .iter()
        .filter_map(|node| {
            parse_node(node, &gltf_data, &instance_bases)
                .unwrap()
                .into()
        })
        .collect();

    println!("Parsed {} instances", instances.len());

    let materials = parse_materials(gltf_data, binary_chunk, base_path);

    (instances, materials)
}

fn parse_materials(
    mut gltf_data: GltfData,
    binary_chunk: &[&[u8]],
    base_path: &Path,
) -> Vec<MaterialType> {
    let materials_data = std::mem::take(&mut gltf_data.materials);

    print!("Loading {} textures", gltf_data.textures.len());
    std::io::Write::flush(&mut std::io::stdout()).unwrap();

    let textures = (0..gltf_data.textures.len())
        .into_par_iter()
        .map(|tex_index| load_texture(binary_chunk, &gltf_data, tex_index, base_path))
        .map(Arc::new)
        .collect::<Vec<_>>();
    println!("\rLoaded {} textures", textures.len());

    materials_data
        .into_iter()
        .map(|mat| build_material(mat, &textures))
        .collect()
}

fn build_material(mat: Material, textures: &[Arc<Texture>]) -> MaterialType {
    let Material {
        name,
        normal_texture,
        pbr_metallic_roughness: pbr,
        extensions,
        ..
    } = mat;
    let pbr = pbr.unwrap();
    let normal_texture = normal_texture.map(|tex| textures[tex.index].clone());

    if let Some(transmission_factor) = extensions.transmission.map(|t| t.transmission_factor) {
        return build_dielectric(
            name,
            &pbr,
            extensions.ior.map(|i| i.ior),
            transmission_factor,
        );
    }

    match pbr.base_color_texture {
        Some(ref tex) => build_textured_lambertian(
            name,
            &pbr,
            textures[tex.index].clone(),
            normal_texture,
            textures,
        ),
        None => build_solid_lambertian(name, &pbr, normal_texture),
    }
}

fn build_dielectric(
    name: String,
    pbr: &PbrMetallicRoughness,
    ior: Option<f64>,
    transmission_factor: f64,
) -> MaterialType {
    let ior = ior.unwrap_or(1.5);
    let albedo = pbr
        .base_color_factor
        .as_deref()
        .unwrap_or(&[1.0, 1.0, 1.0, 1.0]);

    MaterialType::Dielectric(Dielectric::new(
        name,
        Some(albedo[..3].into()),
        ior as f32,
        transmission_factor as f32,
    ))
}

fn build_textured_lambertian(
    name: String,
    pbr: &PbrMetallicRoughness,
    albedo: Arc<Texture>,
    normal_texture: Option<Arc<Texture>>,
    textures: &[Arc<Texture>],
) -> MaterialType {
    let roughness_texture = pbr
        .metallic_roughness_texture
        .as_ref()
        .map(|tex| textures[tex.index].clone());

    let roughness = roughness_texture.unwrap_or_else(|| {
        let r = pbr.roughness_factor.map_or(0.8, |r| r as f32);
        Arc::new(Texture {
            data: albedo.data.iter().map(|_| Vec3::new(0.0, r, 0.0)).collect(),
            width: albedo.width,
            height: albedo.height,
        })
    });

    MaterialType::TextureLambertian(LambertianBase {
        name,
        albedo,
        normal_texture,
        orm: roughness,
        alpha: 1.0,
    })
}

fn build_solid_lambertian(
    name: String,
    pbr: &PbrMetallicRoughness,
    normal_texture: Option<Arc<Texture>>,
) -> MaterialType {
    let rgba = pbr
        .base_color_factor
        .as_deref()
        .unwrap_or(&[1.0, 1.0, 1.0, 1.0]);

    MaterialType::Lambertian(LambertianBase {
        name,
        albedo: rgba[..3].into(),
        normal_texture,
        orm: Vec3::new(1.0, pbr.roughness_factor.unwrap() as f32, 0.0),
        alpha: rgba[3] as f32,
    })
}

fn parse_parent(node: &Node, gltf_data: &GltfData, instance_bases: &[Arc<HittableType>]) -> Parent {
    let children = node
        .children
        .as_ref()
        .expect("Node has no children")
        .iter()
        .filter_map(|&child_index| {
            let child_node = gltf_data
                .nodes
                .get(child_index)
                .expect("Child node index out of bounds");
            parse_node(child_node, gltf_data, instance_bases).ok()
        })
        .collect();

    let rotation = node.rotation.as_ref().map(|r| {
        let arr: &[f64; 4] = r.as_slice().try_into().unwrap();
        arr.map(|v| v as f32)
    });

    let object_to_world = node.matrix.map(|matrix| {
        [
            [matrix[0], matrix[4], matrix[8], matrix[12]],
            [matrix[1], matrix[5], matrix[9], matrix[13]],
            [matrix[2], matrix[6], matrix[10], matrix[14]],
            [matrix[3], matrix[7], matrix[11], matrix[15]],
        ] as [[f64; 4]; 4]
    });

    Parent::new(
        node.name.clone(),
        node.translation.clone().map(Vec3::from),
        rotation,
        node.scale.clone().map(Vec3::from),
        object_to_world,
        children,
    )
}

fn parse_node(
    node: &Node,
    gltf_data: &GltfData,
    instance_bases: &[Arc<HittableType>],
) -> Result<HittableType, String> {
    if node.children.is_some() {
        Ok(HittableType::Parent(Box::new(parse_parent(
            node,
            gltf_data,
            instance_bases,
        ))))
    } else {
        Instance::try_from((instance_bases, node.clone()))
            .map(|instance| HittableType::Instance(Box::new(instance)))
            .map_err(|e| format!("Failed to parse node {}: {}", node.name, e))
    }
}
