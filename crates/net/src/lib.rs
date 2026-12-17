//! LAN and Epic Online Services networking, transport and admission.
#[cfg(test)]
extern crate reverserally_test_identity as _;

pub(crate) use reverserally_engine::{
    assets, file_publish, paths, physics, profiles, recording, reference, release, session,
    settings, terrain_data,
};

#[cfg(not(target_arch = "wasm32"))]
pub mod eos;
#[cfg(not(target_arch = "wasm32"))]
#[path = "eos_probe/sdk.rs"]
pub mod eos_sdk;
#[cfg(not(target_arch = "wasm32"))]
pub mod lan;

#[cfg(all(test, not(target_arch = "wasm32")))]
mod car_hd_storage_tests;
#[cfg(all(test, not(target_arch = "wasm32")))]
mod car_hd_texture_tests;
#[cfg(all(test, not(target_arch = "wasm32")))]
mod launch_packet_tests;
#[cfg(all(test, not(target_arch = "wasm32")))]
mod physics_net_tests;
