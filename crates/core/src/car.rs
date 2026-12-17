//! Game systems for presentation-only car meshes. The meshes themselves are
//! shared with the editor in `reverserally_visual::car_visual`.
use crate::graphics::CarShading;
use bevy::prelude::{Assets, ChildOf, DetectChangesMut, Mesh, Mesh3d, Query, Res, ResMut, With};
pub use reverserally_visual::car_visual::*;

#[expect(clippy::type_complexity, reason = "inline Bevy query filters")]
pub fn apply_palette(
    visual: Res<Visual>,
    graphics: Res<crate::graphics::Settings>,
    bodies: Query<
        (
            &Mesh3d,
            &ChildOf,
            Option<&PolygonLight>,
            Option<&TexturedBody>,
            Option<&SpinningWheel>,
        ),
        With<BodyShading>,
    >,
    rims: Query<(&Mesh3d, &ChildOf), With<StandardRim>>,
    cars: Query<&crate::render_shared::Car>,
    mut meshes: ResMut<Assets<Mesh>>,
) {
    // Standard rims are HD palette paint too.
    for (handle, parent) in &rims {
        let Ok(car) = cars.get(parent.parent()) else {
            continue;
        };
        let asset = &visual.0[car.0];
        let Some(rim) = asset.hd_model.as_ref().and_then(|m| m.wheel_rim) else {
            continue;
        };
        if let Some(mut mesh) = meshes.get_mut(&handle.0)
            && mesh.attribute(Mesh::ATTRIBUTE_COLOR).is_some()
        {
            let count = mesh.count_vertices();
            mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, vec![asset.rim_color(&rim); count]);
            mesh.insert_attribute(
                reverserally_visual::visual_mesh::ATTRIBUTE_GR1_RAMP,
                vec![asset.rim_ramp(&rim); count],
            );
        }
    }
    for (handle, parent, light, textured, wheel) in &bodies {
        let Ok(car) = cars.get(parent.parent()) else {
            continue;
        };
        let Some((mut replacement, _)) = part_mesh_for_light(
            &visual.0[car.0],
            graphics.car_shading,
            light.map(|l| l.0).unwrap_or_default(),
            textured.is_some(),
            wheel.map(|w| w.0),
        ) else {
            continue;
        };
        if let Some(mut mesh) = meshes.get_mut(&handle.0) {
            mesh.insert_attribute(
                Mesh::ATTRIBUTE_COLOR,
                replacement.remove_attribute(Mesh::ATTRIBUTE_COLOR).unwrap(),
            );
            let ramp = reverserally_visual::visual_mesh::ATTRIBUTE_GR1_RAMP;
            if let Some(ramps) = replacement.remove_attribute(ramp) {
                mesh.insert_attribute(ramp, ramps);
            }
        }
    }
}

/// Called after saving the option, never during ordinary frame updates. Car
/// meshes always carry Classic's palette vertex data, so switching to or from it
/// only changes their materials.
pub fn apply_shading(
    graphics: Res<crate::graphics::Settings>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut bodies: Query<(&Mesh3d, &mut BodyShading)>,
    mut cars: Query<(
        &mut PaintMode,
        &GhostMaterials<crate::car_lighting::Material>,
    )>,
    mut materials: ResMut<Assets<crate::car_lighting::Material>>,
) {
    let normals = graphics.car_shading.normals();
    for (handle, mut body) in &mut bodies {
        if body.current == normals {
            continue;
        }
        if let Some(mut mesh) = meshes.get_mut(&handle.0)
            && let Some(bevy::mesh::VertexAttributeValues::Float32x3(buffer)) =
                mesh.attribute_mut(Mesh::ATTRIBUTE_NORMAL)
        {
            std::mem::swap(buffer, &mut body.alternate);
            body.current = normals;
        }
    }
    let original = graphics.car_shading == CarShading::Classic;
    for (mut mode, handles) in &mut cars {
        let wanted = mode.palette && original;
        if mode.original == wanted {
            continue;
        }
        mode.original = wanted;
        for handle in &handles.0 {
            if let Some(mut material) = materials.get_mut(handle) {
                material.extension.original = wanted;
            }
        }
    }
}

/// Called after saving the option: every car root, ghosts included, takes the
/// new tyre and head shape; [StandardPartsPlugin] swaps the meshes.
pub fn apply_spheres(graphics: Res<crate::graphics::Settings>, mut cars: Query<&mut RealSpheres>) {
    for mut real in &mut cars {
        real.set_if_neq(RealSpheres(graphics.real_spheres));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::{Asset, Wheel};
    use crate::graphics::{CarShading, WheelOverride};
    use bevy::mesh::VertexAttributeValues;
    use bevy::prelude::*;
    use reverserally_engine::assets::car_hd::{HeadStyle, Model as HdModel, Paint, WheelStyle};

    #[test]
    fn hd_car_replaces_spheres_and_preview_but_preserves_legacy_hud() {
        use bevy::ecs::system::RunSystemOnce;
        let mut asset = Asset {
            name: "HD".into(),
            vertices: vec![[0., 0., 0.], [1., 0., 0.], [0., 0., 1.]],
            normals: vec![[0., 1., 0.]; 3],
            indices: vec![0, 1, 2],
            colors: vec![0],
            palette: vec![[255, 0, 0]; 256],
            wheels: vec![Wheel {
                position: [1.; 3],
                radius: 0.5,
            }],
            head_position: [0., 1., 0.],
            show_head: true,
            hd_model: None,
            car_style: Default::default(),
            wheel_override: WheelOverride::Off,
            helmet_color: None,
            shadow: Default::default(),
        };
        let hud = asset.hud_icon().image().data;
        let preview = asset.preview_image().data;
        let vertices = (0..100)
            .flat_map(|i| {
                let x = (i % 10) as f32;
                let z = (i / 10) as f32;
                [[x, 0., z], [x + 0.5, 0., z], [x, 0., z + 0.5]]
            })
            .collect();
        let mut paints = vec![Paint::Linear([0., 1., 0.]); 100];
        paints[0] = Paint::Palette(4);
        asset.hd_model = Some(HdModel {
            texture: None,
            texcoords: vec![],
            textured: Default::default(),
            lights: Default::default(),
            vertices,
            normals: vec![[0., 1., 0.]; 300],
            indices: (0..300).collect(),
            paints,
            parts: (0..100)
                .map(|i| match i {
                    98 => reverserally_engine::assets::car_hd::Part::Wheels,
                    99 => reverserally_engine::assets::car_hd::Part::Head,
                    _ => reverserally_engine::assets::car_hd::Part::Body,
                })
                .collect(),
            wheel_style: reverserally_engine::assets::car_hd::WheelStyle::Custom,
            head_style: reverserally_engine::assets::car_hd::HeadStyle::Custom,
            wheel_radius: None,
            wheel_width: None,
            wheel_rim: None,
        });
        asset.validate_ghost().unwrap();
        assert_eq!(asset.hud_icon().image().data, hud);
        assert_ne!(asset.preview_image().data, preview);
        let (mesh, _) = body_mesh(&asset, CarShading::Smooth);
        assert_eq!(mesh.count_vertices(), 300);
        let Some(VertexAttributeValues::Float32x4(colors)) = mesh.attribute(Mesh::ATTRIBUTE_COLOR)
        else {
            panic!()
        };
        assert_eq!(colors[0], [1., 0., 0., 1.]);
        assert_eq!(colors[299], [0., 1., 0., 1.]);
        let hd = asset.hd_model.clone();
        for (wheels, head) in [(false, false), (false, true), (true, false), (true, true)] {
            asset.hd_model = hd.clone();
            asset.set_hd_options(
                true,
                if wheels {
                    WheelOverride::Off
                } else {
                    WheelOverride::Sphere
                },
                head,
            );
            asset.validate_ghost().unwrap();
            assert_eq!(
                body_mesh(&asset, CarShading::Simple).0.count_vertices(),
                (98 + usize::from(wheels) + usize::from(head)) * 3
            );
            assert_eq!(asset.legacy_wheels().len(), usize::from(!wheels));
            assert_eq!(asset.legacy_head(), !head);
            assert_eq!(asset.hud_icon().image().data, hud);
        }
        // Standard styles suppress authored optional parts while retaining the
        // original wheel centres/head and the SD HUD, including force-SD overrides.
        for style in [WheelStyle::Sphere, WheelStyle::Cylinder] {
            asset.hd_model = hd.clone();
            asset.hd_model.as_mut().unwrap().wheel_style = style;
            asset.hd_model.as_mut().unwrap().head_style = HeadStyle::Sphere;
            asset.set_hd_options(true, WheelOverride::Off, true);
            assert_eq!(
                body_mesh(&asset, CarShading::Simple).0.count_vertices(),
                294
            );
            assert_eq!(asset.legacy_wheels().len(), 1);
            assert_eq!(asset.wheel_style(), style);
            assert!(asset.legacy_head());
            assert_eq!(asset.hud_icon().image().data, hud);
            let authored = asset.preview_image().data;
            asset.set_hd_options(true, WheelOverride::Sphere, false);
            assert_eq!(asset.wheel_style(), WheelStyle::Sphere);
            if style == WheelStyle::Cylinder {
                assert_ne!(authored, asset.preview_image().data);
            }
        }
        for enabled in [false, true] {
            for forced in [
                WheelOverride::Off,
                WheelOverride::Sphere,
                WheelOverride::Cylinder,
            ] {
                asset.hd_model = hd.clone();
                asset.set_hd_options(enabled, forced, true);
                assert_eq!(
                    asset.wheel_style(),
                    forced.resolve(if enabled {
                        WheelStyle::Custom
                    } else {
                        WheelStyle::Sphere
                    })
                );
                assert_eq!(asset.hud_icon().image().data, hud);
                if enabled && forced != WheelOverride::Off {
                    assert!(
                        !asset
                            .hd_model
                            .as_ref()
                            .unwrap()
                            .parts
                            .contains(&reverserally_engine::assets::car_hd::Part::Wheels)
                    );
                }
                if !enabled && forced == WheelOverride::Cylinder {
                    assert_ne!(asset.preview_image().data, preview);
                }
            }
        }
        asset.set_hd_options(false, WheelOverride::Off, true);
        assert_eq!(body_mesh(&asset, CarShading::Simple).0.count_vertices(), 3);
        assert_eq!(asset.legacy_wheels().len(), 1);
        assert!(asset.legacy_head());
        assert_eq!(asset.preview_image().data, preview);
        // A car's saved look wins over the viewer's options, choice by choice,
        // and survives the recorded visual's JSON form.
        let options = (true, WheelOverride::Off, true, true);
        for (style, expected) in [
            ("{}", (true, WheelStyle::Custom, false)),
            (r#"{"hd_model":false}"#, (false, WheelStyle::Sphere, true)),
            (
                r#"{"wheels":"cylinder"}"#,
                (true, WheelStyle::Cylinder, false),
            ),
            (r#"{"hd_head":false}"#, (true, WheelStyle::Custom, true)),
        ] {
            asset.hd_model = hd.clone();
            asset.car_style = serde_json::from_str(style).unwrap();
            asset.apply_style(options);
            assert_eq!(
                (
                    asset.hd_model.is_some(),
                    asset.wheel_style(),
                    asset.legacy_head()
                ),
                expected,
                "{style}"
            );
        }
        asset.hd_model = hd.clone();
        asset.car_style = serde_json::from_str(r#"{"hd_model":true,"wheels":"off"}"#).unwrap();
        asset.apply_style((false, WheelOverride::Sphere, false, true));
        assert_eq!(
            (
                asset.hd_model.is_some(),
                asset.wheel_style(),
                asset.legacy_head()
            ),
            (true, WheelStyle::Custom, true)
        );
        asset.car_style = Default::default();
        asset.hd_model = hd;
        let mut world = World::new();
        world.insert_resource(Assets::<Mesh>::default());
        world.insert_resource(Assets::<StandardMaterial>::default());
        world.insert_resource(Assets::<Image>::default());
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
                    let material = materials.add(StandardMaterial::default());
                    let (_, handles) = spawn_ghost(
                        &mut commands,
                        &mut meshes,
                        &asset,
                        material,
                        (CarShading::Smooth, true),
                    );
                    assert_eq!(handles.len(), 1);
                },
            )
            .unwrap();
        world.flush();
        assert_eq!(world.query::<&Mesh3d>().iter(&world).count(), 3);
        assert_eq!(world.query::<&SpinningWheel>().iter(&world).count(), 1);
    }

    #[test]
    fn standard_wheel_geometry_preserves_radius_and_axle_with_closed_caps() {
        for radius in [0.15, 0.5, 1.2] {
            for style in [WheelStyle::Sphere, WheelStyle::Cylinder] {
                let mesh = standard_wheel_mesh(radius, style);
                let Some(VertexAttributeValues::Float32x3(points)) =
                    mesh.attribute(Mesh::ATTRIBUTE_POSITION)
                else {
                    panic!()
                };
                let extent = points
                    .iter()
                    .map(|p| Vec3::from(*p).abs())
                    .fold(Vec3::ZERO, Vec3::max);
                if style == WheelStyle::Cylinder {
                    assert!((extent.y - radius).abs() < 1e-5);
                    assert!((extent.x - radius / 2.).abs() < 1e-5);
                    assert!((extent.z - radius).abs() < 1e-5);
                    let Some(VertexAttributeValues::Float32x3(normals)) =
                        mesh.attribute(Mesh::ATTRIBUTE_NORMAL)
                    else {
                        panic!()
                    };
                    assert!(normals.iter().any(|n| n[0] > 0.99));
                    assert!(normals.iter().any(|n| n[0] < -0.99));
                } else {
                    // The existing UV sphere has its poles along Z; its ten
                    // sectors do not include vertices on both Y extrema.
                    assert!(
                        points
                            .iter()
                            .all(|p| (Vec3::from(*p).length() - radius).abs() < 1e-5)
                    );
                }
                assert!(points.iter().flatten().all(|v| v.is_finite()));
            }
        }
    }

    #[test]
    fn nonfinite_legacy_normals_use_each_faces_outward_geometry_in_both_shading_modes() {
        use reverserally_engine::{assets::visual, physics::records::Definition};
        let mut definition = Definition::default();
        definition.raw[0xbc] = 4;
        definition.raw[0xbe] = 6;
        definition.raw[0xc1..0xc7].copy_from_slice(&[0, 1, 2, 0, 2, 3]);
        for (i, position) in [[0., 0., 0.], [1., 0., 0.], [0., 1., 0.], [0., 0., 1.]]
            .into_iter()
            .enumerate()
        {
            definition.set_vec(0x180 + i * 12, position);
        }
        definition.set_vec(0x2e8, [f32::NAN, 1., 0.]);
        definition.set_vec(0x2f4, [0., 0., 1.]);
        let palette = visual::Palette {
            source: "test".into(),
            sha256: String::new(),
            colors: vec![[255, 0, 0]; 256],
        };
        let player = reverserally_engine::session::Driver {
            definition: definition.raw.to_vec(),
            car_index: 0,
            ..Default::default()
        };
        let asset = Asset::from(visual::car(&player, &palette, "test").unwrap());
        asset.validate_ghost().unwrap();
        assert_eq!(asset.normals[0], [0.; 3]);
        assert_eq!(asset.normals[1], [0., 0., 1.]);
        for shading in [CarShading::Simple, CarShading::Smooth] {
            let (mesh, _) = body_mesh(&asset, shading);
            let Some(VertexAttributeValues::Float32x3(normals)) =
                mesh.attribute(Mesh::ATTRIBUTE_NORMAL)
            else {
                panic!("Missing mesh normals");
            };
            assert_eq!(mesh.count_vertices(), 6);
            // Outward is the negated record winding, as GeneRally culls, in
            // display space (record X mirrored).
            assert_eq!(normals[0], [0., 0., -1.]);
            assert_eq!(normals[3], [1., 0., 0.]);
            assert!(normals.iter().flatten().all(|v| v.is_finite()));
        }
    }

    #[test]
    fn shading_switch_preserves_meshes_and_restores_imported_normals() {
        use bevy::ecs::system::RunSystemOnce;
        let asset = Asset {
            name: "inward winding".into(),
            hd_model: None,
            car_style: Default::default(),
            wheel_override: WheelOverride::Off,
            helmet_color: None,
            shadow: Default::default(),
            vertices: vec![[0., 0., 0.], [1., 0., 0.], [1., 0., 1.], [0., 0., 1.]],
            normals: vec![[0., 0., 0.], [2., 2., 0.], [0., 2., 2.], [-2., 2., 0.]],
            indices: vec![0, 1, 2, 0, 2, 3, 0, 0, 0],
            colors: vec![0, 1, 0],
            // Simple shows slots 0 and 1 one step up their ramp.
            palette: [[0; 3], [255, 0, 0], [0, 255, 0]]
                .into_iter()
                .chain(std::iter::repeat_n([0; 3], 253))
                .collect(),
            wheels: vec![],
            head_position: [0.; 3],
            show_head: false,
        };
        let (classic, classic_tag) = body_mesh(&asset, CarShading::Simple);
        let (smooth, smooth_tag) = body_mesh(&asset, CarShading::Smooth);
        assert_eq!(classic.count_vertices(), 6); // Degenerate padding is skipped in both modes.
        assert_eq!(
            classic.attribute(Mesh::ATTRIBUTE_NORMAL),
            Some(&VertexAttributeValues::Float32x3(vec![[0., 1., 0.]; 6]))
        );
        let expected_classic = classic.attribute(Mesh::ATTRIBUTE_NORMAL).unwrap().clone();
        let expected_smooth = smooth.attribute(Mesh::ATTRIBUTE_NORMAL).unwrap().clone();
        let Some(VertexAttributeValues::Float32x3(imported)) =
            smooth.attribute(Mesh::ATTRIBUTE_NORMAL)
        else {
            panic!()
        };
        // A zero normal falls back to the outward side; faces are re-wound.
        assert_eq!(imported[0], [0., 1., 0.]);
        assert_eq!(imported[1], Vec3::new(0., 1., 1.).normalize().to_array());
        assert_eq!(imported[2], Vec3::new(1., 1., 0.).normalize().to_array());
        for attribute in [Mesh::ATTRIBUTE_POSITION, Mesh::ATTRIBUTE_COLOR] {
            assert_eq!(classic.attribute(attribute), smooth.attribute(attribute));
        }
        let positions = classic.attribute(Mesh::ATTRIBUTE_POSITION).unwrap().clone();
        let colors = classic.attribute(Mesh::ATTRIBUTE_COLOR).unwrap().clone();
        let mut world = World::new();
        let mut meshes = Assets::<Mesh>::default();
        let classic_handle = meshes.add(classic);
        let smooth_handle = meshes.add(smooth);
        let sphere_handle = meshes.add(Sphere::new(0.3).mesh().uv(10, 6));
        let sphere_normals = meshes
            .get(&sphere_handle)
            .unwrap()
            .attribute(Mesh::ATTRIBUTE_NORMAL)
            .unwrap()
            .clone();
        world.spawn((Mesh3d(classic_handle.clone()), classic_tag));
        world.spawn((Mesh3d(smooth_handle.clone()), smooth_tag));
        world.spawn(Mesh3d(sphere_handle.clone()));
        world.insert_resource(meshes);
        // Classic changes the materials of SD and HD cars, never those of a
        // car showing textured faces.
        let mut materials = Assets::<crate::car_lighting::Material>::default();
        let mut car = |palette| {
            let material = materials.add(crate::car_lighting::Material {
                base: StandardMaterial::default(),
                extension: crate::car_lighting::Fill::default().into(),
            });
            world.spawn((
                PaintMode {
                    palette,
                    original: false,
                },
                GhostMaterials(vec![material.clone()]),
            ));
            material
        };
        let palette_material = car(true);
        let textured_material = car(false);
        world.insert_resource(materials);
        world.insert_resource(crate::graphics::Settings::from_options(
            crate::graphics::TerrainFilter::Smooth,
            false,
            crate::graphics::ShadowMode::Full,
            crate::graphics::Antialiasing::Off,
            2048,
            4,
        ));
        for mode in [
            CarShading::Smooth,
            CarShading::Simple,
            CarShading::Classic,
            CarShading::Simple,
            CarShading::Smooth,
            CarShading::Classic,
        ] {
            world
                .resource_mut::<crate::graphics::Settings>()
                .car_shading = mode;
            world.run_system_once(apply_shading).unwrap();
            let meshes = world.resource::<Assets<Mesh>>();
            assert_eq!(meshes.len(), 3);
            for handle in [&classic_handle, &smooth_handle] {
                let mesh = meshes.get(handle).unwrap();
                assert_eq!(mesh.attribute(Mesh::ATTRIBUTE_POSITION), Some(&positions));
                assert_eq!(mesh.attribute(Mesh::ATTRIBUTE_COLOR), Some(&colors));
                assert_eq!(
                    mesh.attribute(Mesh::ATTRIBUTE_NORMAL),
                    Some(if mode == CarShading::Smooth {
                        &expected_smooth
                    } else {
                        &expected_classic
                    })
                );
            }
            let materials = world.resource::<Assets<crate::car_lighting::Material>>();
            let original = |handle| materials.get(handle).unwrap().extension.original;
            assert_eq!(original(&palette_material), mode == CarShading::Classic);
            assert!(!original(&textured_material));
            assert_eq!(
                meshes
                    .get(&sphere_handle)
                    .unwrap()
                    .attribute(Mesh::ATTRIBUTE_NORMAL),
                Some(&sphere_normals)
            );
        }
    }

    #[test]
    fn ghost_meshes_use_one_blended_material_and_cannot_cast_shadows() {
        use bevy::{ecs::system::RunSystemOnce, light::NotShadowCaster};
        let mut world = World::new();
        world.insert_resource(Assets::<Mesh>::default());
        world.insert_resource(Assets::<StandardMaterial>::default());
        let asset = Asset {
            name: "Ghost".into(),
            hd_model: None,
            car_style: Default::default(),
            wheel_override: WheelOverride::Off,
            helmet_color: None,
            shadow: Default::default(),
            vertices: vec![[0., 0., 0.], [1., 0., 0.], [0., 0., 2.]],
            normals: vec![[0., 1., 0.]; 3],
            indices: vec![0, 1, 2],
            colors: vec![0],
            palette: vec![[0, 0, 0]; 256],
            wheels: vec![Wheel {
                position: [1.; 3],
                radius: 0.3,
            }],
            head_position: [0.; 3],
            show_head: true,
        };
        asset.validate_ghost().unwrap();
        world
            .run_system_once(
                move |mut commands: Commands,
                      mut meshes: ResMut<Assets<Mesh>>,
                      mut materials: ResMut<Assets<StandardMaterial>>| {
                    let material = materials.add(StandardMaterial {
                        alpha_mode: AlphaMode::Blend,
                        unlit: true,
                        ..default()
                    });
                    spawn_ghost(
                        &mut commands,
                        &mut meshes,
                        &asset,
                        material,
                        (CarShading::Simple, true),
                    );
                },
            )
            .unwrap();
        world.flush();
        assert_eq!(
            world
                .query::<&crate::render_shared::Car>()
                .iter(&world)
                .count(),
            0
        );
        let handles = world
            .query::<(&Mesh3d, &MeshMaterial3d<StandardMaterial>, &NotShadowCaster)>()
            .iter(&world)
            .map(|(m, a, _)| (m.0.clone(), a.0.clone()))
            .collect::<Vec<_>>();
        assert_eq!(handles.len(), 3);
        assert!(handles.iter().all(|(_, m)| *m == handles[0].1));
        assert!(
            world
                .resource::<Assets<Mesh>>()
                .get(&handles[0].0)
                .unwrap()
                .attribute(Mesh::ATTRIBUTE_COLOR)
                .is_none()
        );
        assert_eq!(
            world
                .resource::<Assets<StandardMaterial>>()
                .get(&handles[0].1)
                .unwrap()
                .alpha_mode,
            AlphaMode::Blend
        );
    }

    #[test]
    fn sd_triangle_keeps_axes_and_colour_and_faces_its_outward_side() {
        let asset = Asset {
            name: "asymmetric".into(),
            hd_model: None,
            car_style: Default::default(),
            wheel_override: WheelOverride::Off,
            helmet_color: None,
            shadow: Default::default(),
            vertices: vec![[0., 0., 0.], [0., 0., 2.], [1., 0., 0.]],
            normals: vec![[0.; 3]; 3],
            indices: vec![0, 1, 2],
            colors: vec![0],
            palette: [[0; 3], [255, 0, 0]]
                .into_iter()
                .chain(std::iter::repeat_n([0; 3], 254))
                .collect(),
            wheels: vec![],
            head_position: [0.; 3],
            show_head: false,
        };
        let (mesh, _) = body_mesh(&asset, CarShading::Simple);
        assert_eq!(mesh.count_vertices(), 3);
        let Some(VertexAttributeValues::Float32x3(points)) =
            mesh.attribute(Mesh::ATTRIBUTE_POSITION)
        else {
            panic!()
        };
        // The record winds this face up, so GeneRally shows it from below.
        let v = &asset.vertices;
        assert_eq!(points, &[v[0], v[2], v[1]]);
        let Some(VertexAttributeValues::Float32x3(normals)) =
            mesh.attribute(Mesh::ATTRIBUTE_NORMAL)
        else {
            panic!()
        };
        assert_eq!(normals, &vec![[0., -1., 0.]; 3]);
        let Some(VertexAttributeValues::Float32x4(colors)) = mesh.attribute(Mesh::ATTRIBUTE_COLOR)
        else {
            panic!()
        };
        assert_eq!(colors, &vec![[1., 0., 0., 1.]; 3]);
    }
}
