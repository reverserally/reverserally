//! Pinned offline model and bounded mask image I/O.
use crate::assets::{records::read_bounded, sha256};
use anyhow::{Context, Result, ensure};
use std::{fs, path::Path};
pub const SIDE: usize = 2048;
pub const MODEL: &str = "realesrgan-x4plus-anime";
pub const RUNNER: &str = "41b2427e317fa6d91895f5e8b40c28876ba4f26222ce2881cb07f8b5beaf128d";
pub const WEIGHTS: &str = "fe01c269cfd10cdef8e018ab66ebe750cf79c7af4d1f9c16c737e1295229bacc";
pub const PARAMS: &str = "2b8fb6e0ae4d2d85704ca08c119a2f5ea40add4f2ecd512eb7f4cd44b6127ed4";
pub const LLVM_OPENMP: &str = "5e6ac41ed81dff9b41642a2f62cfd4784aa1c7ca1d348bebd08fc54492c94466";
pub const TRANSFER: &str = include_str!("../../../resources/terrain/anime-coverage-v1.json");

/// Only these exact packages may execute. Windows additionally pins its runtime
/// DLL. macOS embeds OpenMP/MoltenVK; Linux needs system libgomp and Vulkan.
pub struct Runner {
    pub directory: &'static str,
    pub executable: &'static str,
    pub sha256: &'static str,
    pub runtime: Option<(&'static str, &'static str)>,
}
pub const WINDOWS: Runner = Runner {
    directory: "windows/llvm21",
    executable: "realesrgan-ncnn-vulkan.exe",
    sha256: RUNNER,
    runtime: Some(("libomp.dll", LLVM_OPENMP)),
};
pub const MACOS: Runner = Runner {
    directory: "macos/upstream-20220424",
    executable: "realesrgan-ncnn-vulkan",
    sha256: "c1c35d92079085de96b9d547fd7e4464bc8a2e9ccf28d7b8c712d72ade91b7cc",
    runtime: None,
};
pub const LINUX: Runner = Runner {
    directory: "linux/upstream-20220424",
    executable: "realesrgan-ncnn-vulkan",
    sha256: "22c2296a39b40cc43ac92615c827ab6d4b60b7142e8cee59f718e3f8e2cdbda9",
    runtime: None,
};
pub const RUNNERS: [&Runner; 3] = [&WINDOWS, &MACOS, &LINUX];

impl Runner {
    pub fn runtime_hash(&self) -> &'static str {
        self.runtime.map_or(self.sha256, |(_, hash)| hash)
    }

    pub fn recipe(&self) -> String {
        // Preserve the existing Windows identity and portable prepared assets.
        // Native packages get distinct keys: cross-GPU output equality is not
        // assumed, even when weights, tiling and calibration match.
        let runtime = if self.sha256 == WINDOWS.sha256 {
            "llvm-openmp"
        } else {
            "runner-package"
        };
        sha256(format!("anime-coverage-v1;{};{runtime}={};{WEIGHTS};{PARAMS};scale=4;tile=128;jobs=1:1:1;tta=off;rgb-mean-rounded;overlap-normalize-floor;{TRANSFER}", self.sha256, self.runtime_hash()).as_bytes())
    }
}

pub fn host_runner() -> Result<&'static Runner> {
    runner_for(std::env::consts::OS, std::env::consts::ARCH)
}

fn runner_for(os: &str, arch: &str) -> Result<&'static Runner> {
    match (os, arch) {
        ("windows", "x86_64") => Ok(&WINDOWS),
        ("macos", "x86_64" | "aarch64") => Ok(&MACOS),
        ("linux", "x86_64") => Ok(&LINUX),
        _ => anyhow::bail!(
            "Terrain preparation is unavailable on {os}/{arch}. Prepared terrain and Textured remain available."
        ),
    }
}

pub fn recipe() -> String {
    // Pin the canonical single-worker reference output. The validated two-worker
    // scheduler and CPU overlap change execution only; they preserve these bytes.
    WINDOWS.recipe()
}

pub(crate) fn png_write(path: &Path, land: &[u8], id: u8) -> Result<()> {
    let file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)?;
    let mut encoder = png::Encoder::new(file, 512, 512);
    encoder.set_color(png::ColorType::Rgb);
    encoder.set_depth(png::BitDepth::Eight);
    encoder.write_header()?.write_image_data(
        &land
            .iter()
            .flat_map(|&v| [if v == id { 255 } else { 0 }; 3])
            .collect::<Vec<_>>(),
    )?;
    Ok(())
}

pub(crate) fn png_read(path: &Path) -> Result<Vec<u8>> {
    let bytes = read_bounded(path, 24 * 1024 * 1024)?;
    let mut decoder = png::Decoder::new(std::io::Cursor::new(bytes));
    decoder.set_limits(png::Limits {
        bytes: 64 * 1024 * 1024,
    });
    let mut reader = decoder.read_info()?;
    ensure!(
        reader.info().width == SIDE as u32
            && reader.info().height == SIDE as u32
            && reader.info().bit_depth == png::BitDepth::Eight,
        "Expected 2048-square 8-bit model output"
    );
    let mut out = vec![0; reader.output_buffer_size().context("PNG output size")?];
    let info = reader.next_frame(&mut out)?;
    ensure!(
        info.color_type == png::ColorType::Rgb,
        "Expected RGB mask output"
    );
    out.truncate(info.buffer_size());
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preparation_selects_only_supported_native_architectures() {
        for (os, arch, hash) in [
            ("windows", "x86_64", WINDOWS.sha256),
            ("macos", "aarch64", MACOS.sha256),
            ("macos", "x86_64", MACOS.sha256),
            ("linux", "x86_64", LINUX.sha256),
        ] {
            assert_eq!(runner_for(os, arch).unwrap().sha256, hash);
        }
        for (os, arch) in [
            ("linux", "aarch64"),
            ("windows", "aarch64"),
            ("android", "aarch64"),
        ] {
            let error = runner_for(os, arch).err().unwrap().to_string();
            assert!(error.contains("Textured remain"));
        }
        assert_ne!(WINDOWS.recipe(), MACOS.recipe());
        assert_ne!(MACOS.recipe(), LINUX.recipe());
    }
}
