use bevy::{
    asset::RenderAssetUsages,
    prelude::*,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
};
use reverserally_engine::weather::{Preset, Sample};

pub(super) fn icon(sample: Sample) -> Preset {
    if sample.rain > 0.775 {
        Preset::HeavyRain
    } else if sample.rain > 0.375 {
        Preset::ModerateRain
    } else if sample.rain > 0. {
        Preset::LightRain
    } else if sample.fog >= 0.5 {
        Preset::Foggy
    } else if sample.cloud >= 0.725 {
        Preset::Overcast
    } else if sample.cloud >= 0.225 {
        Preset::PartlyCloudy
    } else {
        Preset::Clear
    }
}

// White geometric icons rasterized at twice their design resolution. No font glyphs
// or external icon assets are required on any platform.
pub(super) fn texture(preset: Preset) -> Image {
    let mut pixels = vec![0; 48 * 48 * 4];
    let circle = |p: Vec2, center: Vec2, radius: f32| p.distance(center) - radius;
    let segment = |p: Vec2, a: Vec2, b: Vec2| {
        p.distance(a + (b - a) * ((p - a).dot(b - a) / (b - a).length_squared()).clamp(0., 1.))
    };
    for y in 0..48 {
        for x in 0..48 {
            let p = Vec2::new(x as f32 + 0.5, y as f32 + 0.5) * 0.5;
            let cloud = |p: Vec2| {
                circle(p, Vec2::new(7., 11.), 3.5)
                    .min(circle(p, Vec2::new(11., 8.5), 4.5))
                    .min(circle(p, Vec2::new(16., 11.), 4.))
                    .min((p - Vec2::new(11.5, 12.)).abs().max_element() - 3.)
            };
            let mut distance = f32::INFINITY;
            if matches!(preset, Preset::Clear | Preset::PartlyCloudy) {
                let center = if preset == Preset::Clear {
                    Vec2::splat(12.)
                } else {
                    Vec2::new(7., 7.)
                };
                distance = circle(p, center, 3.).abs() - 0.7;
                for ray in 0..8 {
                    let direction = Vec2::from_angle(ray as f32 * std::f32::consts::FRAC_PI_4);
                    distance = distance
                        .min(segment(p, center + direction * 5., center + direction * 7.) - 0.6);
                }
                if preset == Preset::PartlyCloudy && cloud(p) < 1.2 {
                    distance = f32::INFINITY;
                }
            }
            if preset != Preset::Clear {
                distance = distance.min(cloud(p).abs() - 0.7);
            }
            let drops = match preset {
                Preset::LightRain => 1,
                Preset::ModerateRain => 2,
                Preset::HeavyRain => 3,
                _ => 0,
            };
            for drop in 0..drops {
                let center = Vec2::new(12. + (drop as f32 - (drops - 1) as f32 / 2.) * 5., 20.);
                let q = p - center;
                // Rounded drop with a tapered point above it.
                let shape = circle(p, center, 1.15)
                    .min((q.x.abs() - (q.y + 3.) * 0.38).max(-q.y - 3.).max(q.y));
                distance = distance.min(shape);
            }
            if preset == Preset::Foggy {
                for row in [17., 20.] {
                    distance =
                        distance.min(segment(p, Vec2::new(5., row), Vec2::new(19., row)) - 0.6);
                }
            }
            let alpha = (0.5 - distance * 2.).clamp(0., 1.);
            pixels[(y * 48 + x) * 4..][..4].copy_from_slice(&[
                255,
                255,
                255,
                (alpha * 255.).round() as u8,
            ]);
        }
    }
    Image::new(
        Extent3d {
            width: 48,
            height: 48,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        pixels,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::MAIN_WORLD | RenderAssetUsages::RENDER_WORLD,
    )
}
