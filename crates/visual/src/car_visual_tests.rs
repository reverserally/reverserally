use super::*;
use crate::assets::car_hd::{Entry, decode_glb};
use bevy::ecs::system::RunSystemOnce;

fn asset() -> Asset {
    let entry = Entry {
        car_index: 0,
        appearance_sha256: String::new(),
        payload_offset: 0,
        payload_length: 0,
        payload_sha256: String::new(),
        palette_materials: Default::default(),
        triangle_lights: [(0, Light::Headlight)].into(),
        wheel_style: None,
        head_style: None,
        wheel_radius: None,
        wheel_width: None,
        wheel_rim: None,
        replace_wheels: false,
        replace_head: false,
    };
    let hd = decode_glb(
        include_bytes!("../../../fixtures/hd-car-textured.glb"),
        &entry,
    )
    .unwrap();
    let mut asset = Asset {
        name: "textured".into(),
        vertices: vec![[0., 0., 0.], [1., 0., 0.], [0., 0., 1.]],
        normals: vec![[0., 1., 0.]; 3],
        indices: vec![0, 1, 2],
        colors: vec![0],
        palette: vec![[255, 255, 255]; 256],
        wheels: vec![],
        head_position: [0.; 3],
        show_head: false,
        hd_model: Some(hd),
        car_style: Default::default(),
        wheel_override: WheelOverride::Off,
        helmet_color: None,
        shadow: Default::default(),
    };
    asset.set_hd_options(true, WheelOverride::Off, true);
    asset
}
#[test]
fn texture_groups_keep_uvs_lights_shading_and_share_one_gpu_image() {
    let asset = asset();
    let (classic, _) =
        body_mesh_for_light(&asset, CarShading::Simple, Light::Headlight, true).unwrap();
    let (smooth, _) =
        body_mesh_for_light(&asset, CarShading::Smooth, Light::Headlight, true).unwrap();
    assert_eq!(
        classic.attribute(Mesh::ATTRIBUTE_UV_0),
        smooth.attribute(Mesh::ATTRIBUTE_UV_0)
    );
    assert_eq!(classic.count_vertices(), 3);
    // Importing mirrors glTF X into record space, re-winding each triangle.
    assert_eq!(
        classic.attribute(Mesh::ATTRIBUTE_UV_0),
        Some(&bevy::mesh::VertexAttributeValues::Float32x2(vec![
            [0., 0.],
            [1., 1.],
            [1., 0.]
        ]))
    );
    let mut world = World::new();
    world.init_resource::<Assets<Mesh>>();
    world.init_resource::<Assets<StandardMaterial>>();
    world.init_resource::<Assets<Image>>();
    world
        .run_system_once(
            move |mut commands: Commands,
                  mut meshes: ResMut<Assets<Mesh>>,
                  mut materials: ResMut<Assets<StandardMaterial>>,
                  mut images: ResMut<Assets<Image>>| {
                for _ in 0..2 {
                    spawn(
                        &mut commands,
                        &mut meshes,
                        &mut materials,
                        &mut images,
                        &asset,
                        (CarShading::Simple, true),
                    );
                }
            },
        )
        .unwrap();
    assert_eq!(world.resource::<Assets<Image>>().len(), 1);
    let materials = world.resource::<Assets<StandardMaterial>>();
    let textured: Vec<_> = materials
        .iter()
        .filter_map(|(_, m)| m.base_color_texture.as_ref())
        .collect();
    assert_eq!(textured.len(), 4);
    assert!(textured.iter().all(|h| *h == textured[0]));
    let image = world.resource::<Assets<Image>>().get(textured[0]).unwrap();
    assert_eq!(image.texture_descriptor.mip_level_count, 2);
    assert_eq!(image.data.as_ref().unwrap().len(), 20);
    assert_eq!(world.query::<&TexturedBody>().iter(&world).count(), 4);
    assert_eq!(world.query::<&PolygonLight>().iter(&world).count(), 2);
}

#[test]
fn saved_textures_off_flattens_atlas_colours_and_spawns_no_atlas() {
    let mut asset = asset();
    let model = asset.hd_model.clone().unwrap();
    assert_eq!(model.textured, [0, 1].into());
    asset.car_style.textures = Some(false);
    asset.apply_style((true, WheelOverride::Off, true, true));
    let hd = asset.hd_model.as_ref().unwrap();
    assert!(hd.texture.is_none() && hd.texcoords.is_empty() && hd.textured.is_empty());
    assert_eq!((&hd.indices, &hd.lights), (&model.indices, &model.lights));
    hd.validate().unwrap();
    // White textured faces take the averaged red and blue atlas halves; palette
    // faces keep their live paint role.
    assert_eq!(
        hd.paints,
        [
            Paint::Linear([0.75, 0.25, 0.25]),
            Paint::Linear([0.25, 0.25, 0.75]),
            Paint::Palette(4),
            Paint::Palette(4),
        ]
    );
    assert_eq!(hd.paints[2..], model.paints[2..]);
    let mut world = World::new();
    world.init_resource::<Assets<Mesh>>();
    world.init_resource::<Assets<StandardMaterial>>();
    world.init_resource::<Assets<Image>>();
    world
        .run_system_once(
            move |mut commands: Commands,
                  mut meshes: ResMut<Assets<Mesh>>,
                  mut materials: ResMut<Assets<StandardMaterial>>,
                  mut images: ResMut<Assets<Image>>| {
                spawn(
                    &mut commands,
                    &mut meshes,
                    &mut materials,
                    &mut images,
                    &asset,
                    (CarShading::Simple, true),
                );
            },
        )
        .unwrap();
    assert_eq!(world.resource::<Assets<Image>>().len(), 0);
    assert!(
        world
            .resource::<Assets<StandardMaterial>>()
            .iter()
            .all(|(_, m)| m.base_color_texture.is_none())
    );
    assert_eq!(world.query::<&TexturedBody>().iter(&world).count(), 0);
    // The headlight no longer splits into textured and plain groups.
    assert_eq!(world.query::<&PolygonLight>().iter(&world).count(), 1);
}

fn rim_asset() -> Asset {
    let mut asset = asset();
    asset.wheels = [
        [-1., 0.4, 1.],
        [1., 0.4, 1.],
        [-1., 0.4, -1.],
        [1., 0.4, -1.],
    ]
    .map(|position| Wheel {
        position,
        radius: 0.4,
    })
    .to_vec();
    asset.wheels[3].radius = 0.;
    asset.palette[5] = [20, 160, 220];
    let hd = asset.hd_model.as_mut().unwrap();
    hd.parts.iter_mut().for_each(|p| *p = Part::Body);
    hd.wheel_style = WheelStyle::Cylinder;
    asset
}

/// An untextured HD car with a driver, a fixed and a plain RGB face.
fn classic_asset() -> Asset {
    let mut asset = rim_asset();
    asset.hd_model.as_mut().unwrap().remove_texture();
    asset.palette[..8].copy_from_slice(&crate::assets::visual::paint_slots(
        [200, 30, 30],
        [20, 160, 220],
    ));
    // Entry 29 is RR's headlight white; the palette steps to green after it.
    asset.palette[29] = [250, 250, 250];
    asset.palette[30] = [0, 200, 0];
    let plain = color([90, 140, 200]).to_linear();
    asset.hd_model.as_mut().unwrap().paints = vec![
        Paint::Palette(29),
        Paint::Palette(0),
        Paint::Linear([plain.red, plain.green, plain.blue]),
        Paint::Palette(5),
    ];
    asset
}

fn face_ramps(mesh: &Mesh) -> Vec<[u32; 4]> {
    let Some(bevy::mesh::VertexAttributeValues::Uint32x4(ramps)) =
        mesh.attribute(crate::visual_mesh::ATTRIBUTE_GR1_RAMP)
    else {
        panic!("Classic ramps missing")
    };
    ramps.iter().step_by(3).copied().collect()
}

#[test]
fn classic_draws_untextured_hd_cars_with_flat_tyres_head_and_rims() {
    for gr2 in [false, true] {
        check_standard_parts(gr2);
    }
}

fn check_standard_parts(gr2: bool) {
    use crate::assets::car_hd::{RimStyle, WheelRim};
    let mut asset = classic_asset();
    asset.palette[TYRE_ENTRY] = [50, 51, 52];
    let rubber = if gr2 {
        [21, 24, 28]
    } else {
        asset.palette[TYRE_ENTRY]
    };
    let rim = WheelRim {
        style: RimStyle::Disc,
        size: 0.5,
        color: 4,
        hole: None,
    };
    asset.hd_model.as_mut().unwrap().wheel_rim = Some(rim);
    asset.show_head = true;
    // Rims show the colour Simple paints them, flat.
    assert_eq!(asset.rim_ramp(&rim), [pack_rgb(asset.palette[5]); 4]);
    assert_eq!(
        PaintMode::new(&asset, CarShading::Classic),
        PaintMode {
            palette: true,
            original: true
        }
    );
    assert!(!PaintMode::new(&asset, CarShading::Simple).original);
    let mut sd = asset.clone();
    sd.hd_model = None;
    assert!(PaintMode::new(&sd, CarShading::Classic).original);
    // A car showing textured faces stays on Simple.
    let textured = self::asset();
    assert_eq!(
        PaintMode::new(&textured, CarShading::Classic),
        PaintMode {
            palette: false,
            original: false
        }
    );

    let mut world = World::new();
    world.init_resource::<Assets<Mesh>>();
    world.init_resource::<Assets<StandardMaterial>>();
    world.init_resource::<Assets<Image>>();
    let spawned = asset.clone();
    let root = world
        .run_system_once(
            move |mut commands: Commands,
                  mut meshes: ResMut<Assets<Mesh>>,
                  mut materials: ResMut<Assets<StandardMaterial>>,
                  mut images: ResMut<Assets<Image>>| {
                spawn_with_material(
                    &mut commands,
                    &mut meshes,
                    &mut materials,
                    &mut images,
                    &spawned,
                    CarLook {
                        shading: CarShading::Classic,
                        real_spheres: true,
                        gr2,
                    },
                    std::convert::identity,
                )
            },
        )
        .unwrap();
    assert!(world.get::<PaintMode>(root).unwrap().original);
    let parts: Vec<_> = world
        .query::<(
            &Mesh3d,
            &MeshMaterial3d<StandardMaterial>,
            Has<BodyShading>,
            Has<StandardRim>,
            Has<Tyre>,
        )>()
        .iter(&world)
        .map(|(m, p, body, rim, tyre)| (m.0.clone(), p.0.clone(), body, rim, tyre))
        .collect();
    let meshes = world.resource::<Assets<Mesh>>();
    let materials = world.resource::<Assets<StandardMaterial>>();
    let flat = |mesh: &Mesh| {
        matches!(
            mesh.attribute(crate::visual_mesh::ATTRIBUTE_GR1_NORMAL),
            Some(bevy::mesh::VertexAttributeValues::Float32x3(n)) if n.iter().all(|n| *n == [0.; 3])
        )
    };
    let (mut bodies, mut rims, mut tyres, mut heads) = (0, 0, 0, 0);
    for (mesh, paint, body, is_rim, tyre) in &parts {
        let mesh = meshes.get(mesh).unwrap();
        let ramps = face_ramps(mesh);
        if *body {
            // HD bodies keep their own winding, double-sided, and band.
            bodies += 1;
            assert_eq!(materials.get(paint).unwrap().cull_mode, None);
            assert!(!flat(mesh));
        } else if *is_rim {
            rims += 1;
            assert!(flat(mesh));
            assert!(ramps.iter().all(|r| *r == asset.rim_ramp(&rim)));
        } else if *tyre {
            tyres += 1;
            assert!(flat(mesh));
            assert!(ramps.iter().all(|r| *r == [pack_rgb(rubber); 4]));
            // Switching to lit shading reuses the spawned material.
            assert_eq!(materials.get(paint).unwrap().base_color, color(rubber));
        } else {
            heads += 1;
            assert!(flat(mesh));
            assert!(
                ramps
                    .iter()
                    .all(|r| *r == [pack_rgb(asset.palette[HEAD_SLOT]); 4])
            );
        }
    }
    // Shadow spheres stand beside sphere parts; this car's tyres are cylinders.
    assert!(bodies >= 2);
    assert_eq!((rims, tyres), (3, 3));
    assert!(heads >= 1);
}
