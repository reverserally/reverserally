//! One bounded, embedded base-colour atlas. Stored pixels include linear-light mips.
use super::*;
use std::io::Cursor;

pub const MAX_TEXTURE_SIDE: u32 = 1024;
const MAX_MIP_BYTES: usize = (MAX_TEXTURE_SIDE * MAX_TEXTURE_SIDE * 4 * 2) as usize;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Sampler {
    pub wrap_s: u32,
    pub wrap_t: u32,
    pub mag_filter: u32,
    pub min_filter: u32,
}
impl Default for Sampler {
    fn default() -> Self {
        Self {
            wrap_s: 10497,
            wrap_t: 10497,
            mag_filter: 9729,
            min_filter: 9987,
        }
    }
}
impl Sampler {
    pub fn validate(&self) -> Result<()> {
        ensure!(
            [self.wrap_s, self.wrap_t]
                .iter()
                .all(|v| matches!(v, 33071 | 33648 | 10497)),
            "Invalid HD texture wrap mode"
        );
        ensure!(
            matches!(self.mag_filter, 9728 | 9729)
                && matches!(self.min_filter, 9728 | 9729 | 9984..=9987),
            "Invalid HD texture filter"
        );
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Texture {
    pub width: u32,
    pub height: u32,
    pub sampler: Sampler,
    #[serde(rename = "mip_rgba_hex", with = "pixel_hex")]
    pub pixels: Vec<u8>,
}
mod pixel_hex {
    use super::*;
    pub fn serialize<S: serde::Serializer>(
        value: &[u8],
        s: S,
    ) -> std::result::Result<S::Ok, S::Error> {
        s.serialize_str(&crate::assets::hex(value))
    }
    pub fn deserialize<'de, D: serde::Deserializer<'de>>(
        d: D,
    ) -> std::result::Result<Vec<u8>, D::Error> {
        let hex = String::deserialize(d)?;
        if hex.len() > MAX_MIP_BYTES * 2 {
            return Err(serde::de::Error::custom(
                "HD texture exceeds decoded pixel budget",
            ));
        }
        crate::reference::unhex(&hex).map_err(serde::de::Error::custom)
    }
}

pub fn linear(v: u8) -> f32 {
    let v = f32::from(v) / 255.;
    if v <= 0.04045 {
        v / 12.92
    } else {
        ((v + 0.055) / 1.055).powf(2.4)
    }
}
pub fn srgb(v: f32) -> u8 {
    let v = if v <= 0.0031308 {
        v * 12.92
    } else {
        1.055 * v.powf(1. / 2.4) - 0.055
    };
    (v.clamp(0., 1.) * 255.).round() as u8
}

impl Texture {
    pub fn mip_count(&self) -> u32 {
        32 - self.width.max(self.height).leading_zeros()
    }
    pub fn validate(&self) -> Result<()> {
        ensure!(
            (1..=MAX_TEXTURE_SIDE).contains(&self.width)
                && (1..=MAX_TEXTURE_SIDE).contains(&self.height),
            "HD texture dimensions must be 1..={MAX_TEXTURE_SIDE}"
        );
        self.sampler.validate()?;
        let (mut w, mut h) = (self.width, self.height);
        let mut bytes = 0;
        loop {
            bytes += (w * h * 4) as usize;
            if w == 1 && h == 1 {
                break;
            }
            w = (w / 2).max(1);
            h = (h / 2).max(1);
        }
        ensure!(
            self.pixels.len() == bytes,
            "HD texture mip pixel count differs"
        );
        ensure!(
            self.pixels.as_chunks::<4>().0.iter().all(|p| p[3] == 255),
            "HD textures must be opaque"
        );
        Ok(())
    }
    pub fn decode_png(bytes: &[u8], sampler: Sampler) -> Result<Self> {
        ensure!(
            bytes.len() <= MAX_PACK_BYTES,
            "HD texture exceeds car file budget"
        );
        let mut reader =
            image::ImageReader::with_format(Cursor::new(bytes), image::ImageFormat::Png);
        let mut limits = image::Limits::default();
        limits.max_image_width = Some(MAX_TEXTURE_SIDE);
        limits.max_image_height = Some(MAX_TEXTURE_SIDE);
        limits.max_alloc = Some(32 * 1024 * 1024);
        reader.limits(limits);
        let image = reader
            .decode()
            .context("Invalid embedded HD PNG")?
            .into_rgba8();
        let (width, height) = image.dimensions();
        let mut pixels = image.into_raw();
        // glTF OPAQUE ignores image alpha, including fully transparent PNG texels.
        for p in pixels.as_chunks_mut::<4>().0 {
            p[3] = 255;
        }
        let mut values: Vec<[f32; 3]> = pixels
            .as_chunks::<4>()
            .0
            .iter()
            .map(|p| [linear(p[0]), linear(p[1]), linear(p[2])])
            .collect();
        let (mut w, mut h) = (width as usize, height as usize);
        while w > 1 || h > 1 {
            let (nw, nh) = ((w / 2).max(1), (h / 2).max(1));
            let mut next = Vec::with_capacity(nw * nh);
            for y in 0..nh {
                for x in 0..nw {
                    let mut sum = [0.; 3];
                    let mut count = 0;
                    for sy in y * h / nh..(y + 1) * h / nh {
                        for sx in x * w / nw..(x + 1) * w / nw {
                            for (c, v) in sum.iter_mut().zip(values[sy * w + sx]) {
                                *c += v;
                            }
                            count += 1;
                        }
                    }
                    let rgb = sum.map(|v| v / count as f32);
                    pixels.extend([srgb(rgb[0]), srgb(rgb[1]), srgb(rgb[2]), 255]);
                    next.push(rgb);
                }
            }
            values = next;
            w = nw;
            h = nh;
        }
        let result = Self {
            width,
            height,
            sampler,
            pixels,
        };
        result.validate()?;
        Ok(result)
    }
    /// Magnification sample for the orthographic software car preview, in linear RGB.
    pub fn sample(&self, uv: [f32; 2]) -> [f32; 3] {
        fn address(i: i64, size: u32, mode: u32) -> usize {
            let n = i64::from(size);
            (match mode {
                33071 => i.clamp(0, n - 1),
                33648 => {
                    let k = i.rem_euclid(n * 2);
                    if k < n { k } else { n * 2 - 1 - k }
                }
                _ => i.rem_euclid(n),
            }) as usize
        }
        let pixel = |x, y| {
            let i = (address(y, self.height, self.sampler.wrap_t) * self.width as usize
                + address(x, self.width, self.sampler.wrap_s))
                * 4;
            [
                linear(self.pixels[i]),
                linear(self.pixels[i + 1]),
                linear(self.pixels[i + 2]),
            ]
        };
        let u = f64::from(uv[0]) * f64::from(self.width);
        let v = f64::from(uv[1]) * f64::from(self.height);
        if self.sampler.mag_filter == 9728 {
            return pixel(u.floor() as i64, v.floor() as i64);
        }
        let (x, y) = ((u - 0.5).floor(), (v - 0.5).floor());
        let (fx, fy) = ((u - 0.5 - x) as f32, (v - 0.5 - y) as f32);
        let samples = [
            pixel(x as i64, y as i64),
            pixel(x as i64 + 1, y as i64),
            pixel(x as i64, y as i64 + 1),
            pixel(x as i64 + 1, y as i64 + 1),
        ];
        std::array::from_fn(|c| {
            (samples[0][c] * (1. - fx) + samples[1][c] * fx) * (1. - fy)
                + (samples[2][c] * (1. - fx) + samples[3][c] * fx) * fy
        })
    }
}
