//! Programs of ours that were put right after packs with them were made.
//!
//! A pack is made once on the player's PC, which takes minutes, and has our own programs (`shaders/replace`) as they were then. A newer one of these
//! runs in the place of the pack's without a new pack: it binds what the pack's own binds ([`declared`]), so the pack's binding data holds for it.
//! Where the pack's code declares anything else, the pack's runs. A pack made later has them itself.
//!
//! What was put right:
//! * the sorting of tiles for projected decals, translated: with waves of 32 a tile of two objects, one in its upper and one in its lower half,
//!   was taken for one, and whole squares of 8 by 8 pixels lost their stains. Ours; its source is beside it in `shaders/programs`;
//!
//! * the masks of materials, from `shaders/replace`: the surface's specular colour by the game's own curve.
//!
//! The shadows of local lights ([`LAMPS`]), all seven programs of their atlas together: what the lighting reads there is the visibility itself, not its
//! root with the class beside it, which drew the edges of the tiles (`shadow_atlas_byte.hlsli`; origin: NOTICE.md). Their sources are the pack's, which
//! has them as they were: so `CLANCY_NATIVE_LAMP_SHADOWS=0` has the pack's own run.
//!
//! And one that a single kind of PC runs ([`ROUNDS_ON_RADV`]): the program that works out animation graphs in rounds. On AMD cards under
//! vkd3d-proton RADV can read old values between two rounds, which deforms faces; ours keeps the first 4096 words in group memory. Nobody
//! has seen the fault on another PC, and the pack's stays there. Its source is beside it in `shaders/programs`.
//!
//! And one more on a single kind of PC ([`TILED_SHADOWS`]): the sun's shadows by tiles, as the compiler leaves them without its own shortenings
//! (`-Od`, `.plain`). NVIDIA's drivers 616 to 620 run out of memory over the pack's on RTX 50 cards, and there are no shadows then; Clancy's other
//! engine has the same rule.
//!
//! They are made with `dxc -T cs_6_6 -E main -HV 2021 -O3 -Qstrip_reflect -Qstrip_debug -DCLANCY_VIEW_HEAP_SIZE=1000000u -I shaders/replace`
//! from `shaders/replace/<hash>.compute.hlsl`, those with `.tabled` with `-DCLANCY_PACK_TABLES` too, those of [`LAMPS`] with
//! `-DCLANCY_NATIVE_PLAIN_LAMPS`, and `.no-rays` with `#include "no_rays.hlsli"` before all else, as `crates/clancy-native-pack/build.rs` makes them.
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};

use super::desc::Stage;
use super::driver_profile::NVIDIA;
use super::mfg::{Arch, classify_adapter_description};

const AMD: u32 = 0x1002;

/// Compute programs by hash, each in the forms a pack may have it in.
static RENEWED: [(u64, &[&[u8]]); 2] = [
    (0x0e90_505e_ff27_4aa4, &[include_bytes!("../../shaders/programs/0e90505eff274aa4.dxil")]),
    (0xf0c9_1b4d_2578_f5bf, &[include_bytes!("../../shaders/programs/f0c91b4d2578f5bf.tabled.dxil"), include_bytes!("../../shaders/programs/f0c91b4d2578f5bf.dxil")]),
];

/// For AMD cards under Wine alone. (Of the size of a wave it asks nothing: it goes by the group's own numbers, and has no operation on waves.)
static ROUNDS_ON_RADV: (u64, &[&[u8]]) = (0x0aa7_9340_9479_4dbf, &[include_bytes!("../../shaders/programs/0aa7934094794dbf.dxil")]);

/// For RTX 50 cards with NVIDIA's drivers 616 to 620 alone: the pack's, compiled with `-Od`.
static TILED_SHADOWS: Program = (0x191e_caed_66ee_a3b1, &[include_bytes!("../../shaders/programs/191ecaed66eea3b1.plain.dxil")]);

/// For NVIDIA's cards on Windows alone, and not where the driver makes it wrong ([`sun_holds`]).
static SUN_ON_NVIDIA: Program = (0xab54_55fc_6abb_804f, &[include_bytes!("../../shaders/programs/ab5455fc6abb804f.dxil")]);

/// For cards without DXR 1.1 ray tracing (e.g., GTX 16xx) when `estimate_raise` replaces diffuse GI:
/// - `34fb51b8a0312e82`: temporal GI resolve (skips dead diffuse history/nearby/round gathers)
/// - `2dc364df5d3278b8`: opaque probe GI sampler (skips dead diffuse L2 SH / heightfield / sky / top-4 reservoir)
/// - `940c2635dc1312f4`: SSS/translucent probe GI sampler (skips dead diffuse L2 SH / back-lit / heightfield / sky)
/// All three preserve 100% exact metadata, specular probe, translucent, depth, normal, and half-res outputs.
static GTX_FAST_GI: [Program; 3] = [
    (
        0x34fb_51b8_a031_2e82,
        &[
            include_bytes!("../../shaders/programs/34fb51b8a0312e82.nort.tabled.dxil"),
            include_bytes!("../../shaders/programs/34fb51b8a0312e82.nort.dxil"),
        ],
    ),
    (
        0x2dc3_64df_5d32_78b8,
        &[
            include_bytes!("../../shaders/programs/2dc364df5d3278b8.nort.tabled.dxil"),
            include_bytes!("../../shaders/programs/2dc364df5d3278b8.nort.dxil"),
        ],
    ),
    (
        0x940c_2635_dc13_12f4,
        &[
            include_bytes!("../../shaders/programs/940c2635dc1312f4.nort.tabled.dxil"),
            include_bytes!("../../shaders/programs/940c2635dc1312f4.nort.dxil"),
        ],
    ),
];

macro_rules! lamps {
    ($($hash:literal $name:literal: $one:literal, $other:literal);* $(;)?) => {
        [$(($hash, &[
            include_bytes!(concat!("../../shaders/programs/", $name, $one, ".dxil")),
            include_bytes!(concat!("../../shaders/programs/", $name, $other, ".dxil")),
        ])),*]
    };
}

/// The programs of the lamps' shadow atlas. One of the pack's among these would write what the others do not read: all or none.
static LAMPS: [(u64, &[&[u8]]); 7] = lamps! {
    0x96cc_b14e_f981_fd85 "96ccb14ef981fd85": "", ".no-rays";
    0x0e64_f14f_ae06_0d04 "0e64f14fae060d04": "", ".no-rays";
    0x002e_93a6_cc2a_a355 "002e93a6cc2aa355": "", ".no-rays";
    0xdbdb_f362_9872_7135 "dbdbf36298727135": "", ".no-rays";
    0x07c9_3bfb_77fe_cebb "07c93bfb77fecebb": "", ".no-rays";
    0xb1eb_5db3_61c1_0621 "b1eb5db361c10621": ".tabled", "";
    0xc078_2359_1d4c_66c0 "c07823591d4c66c0": ".tabled", "";
};

/// `CLANCY_NATIVE_LAMP_SHADOWS=0`: the pack's own programs of the lamps' shadows run.
fn plain_lamps() -> bool {
    static IS: OnceLock<bool> = OnceLock::new();
    *IS.get_or_init(|| {
        let is = !is_off(std::env::var("CLANCY_NATIVE_LAMP_SHADOWS").ok().as_deref());
        if !is {
            tracing::info!("PC renderer: the lamps' shadows are the pack's own (CLANCY_NATIVE_LAMP_SHADOWS=0)");
        }
        is
    })
}

/// `CLANCY_GTX_FAST_GI=0`: the pack's own full GI temporal shader runs even on non-RT cards.
fn gtx_fast_gi() -> bool {
    static IS: OnceLock<bool> = OnceLock::new();
    *IS.get_or_init(|| {
        let is = !is_off(std::env::var("CLANCY_GTX_FAST_GI").ok().as_deref());
        if !is {
            tracing::info!("PC renderer: no-RT fast GI shader disabled (CLANCY_GTX_FAST_GI=0)");
        }
        is
    })
}

/// `CLANCY_GTX_OPT_SHADERS=0`: disables the 43 bit-exact optimized native shaders ported from Tequila v1.0.0.
fn opt_shaders_on() -> bool {
    static IS: OnceLock<bool> = OnceLock::new();
    *IS.get_or_init(|| {
        let is = !is_off(std::env::var("CLANCY_GTX_OPT_SHADERS").ok().as_deref());
        if !is {
            tracing::info!("PC renderer: optimized native shader overrides disabled (CLANCY_GTX_OPT_SHADERS=0)");
        }
        is
    })
}

/// A precompiled non-RT optimized shader ported from Tequila v1.0.0 (GPL-3.0-or-later).
/// Applied only when the pack entry's serialized `VSH5` binding bytes match `expected_binds`
/// bit-for-bit (BLAKE3 prefix) and its declared `PSV0` bindings are a subset of the pack's.
struct OptShader {
    hash: u64,
    stage: Stage,
    expected_binds: &'static str,
    nvidia_only: bool,
    dxil: &'static [u8],
}

static OPT_SHADERS: &[OptShader] = &[
    OptShader { hash: 0x0d9d_1c59_733d_6340, stage: Stage::Mesh, expected_binds: "70d04ed6ba0cf474", nvidia_only: false, dxil: include_bytes!("../../shaders/programs/opt/0d9d1c59733d6340.mesh.dxil") },
    OptShader { hash: 0x18bb_b989_c875_c8fb, stage: Stage::Mesh, expected_binds: "1ba8627acbc9b0ea", nvidia_only: false, dxil: include_bytes!("../../shaders/programs/opt/18bbb989c875c8fb.mesh.dxil") },
    OptShader { hash: 0x2f03_a2df_1050_3cef, stage: Stage::Compute, expected_binds: "262d988e35347c52", nvidia_only: true, dxil: include_bytes!("../../shaders/programs/opt/2f03a2df10503cef.compute.dxil") },
    OptShader { hash: 0x321d_411b_20a3_5ef9, stage: Stage::Mesh, expected_binds: "6243898db34608ec", nvidia_only: false, dxil: include_bytes!("../../shaders/programs/opt/321d411b20a35ef9.mesh.dxil") },
    OptShader { hash: 0x3711_fdad_4565_38a1, stage: Stage::Pixel, expected_binds: "29de5d2dc6a5a9cc", nvidia_only: true, dxil: include_bytes!("../../shaders/programs/opt/3711fdad456538a1.pixel.dxil") },
    OptShader { hash: 0x3711_fdad_4565_38a1, stage: Stage::Quad, expected_binds: "2b5a498b7e774c44", nvidia_only: true, dxil: include_bytes!("../../shaders/programs/opt/3711fdad456538a1.quad-mask-pixel.dxil") },
    OptShader { hash: 0x3b47_1c12_2be7_9b3e, stage: Stage::Compute, expected_binds: "2b5799969c905409", nvidia_only: false, dxil: include_bytes!("../../shaders/programs/opt/3b471c122be79b3e.compute.dxil") },
    OptShader { hash: 0x3e69_92c0_64c7_2c10, stage: Stage::Mesh, expected_binds: "57c21e5923ad785c", nvidia_only: false, dxil: include_bytes!("../../shaders/programs/opt/3e6992c064c72c10.mesh.dxil") },
    OptShader { hash: 0x41b1_fbed_3ee9_b8ff, stage: Stage::Mesh, expected_binds: "6ff622d7dfe76b91", nvidia_only: false, dxil: include_bytes!("../../shaders/programs/opt/41b1fbed3ee9b8ff.mesh.dxil") },
    OptShader { hash: 0x422b_8982_321f_5205, stage: Stage::Compute, expected_binds: "1de968086fdc61b2", nvidia_only: true, dxil: include_bytes!("../../shaders/programs/opt/422b8982321f5205.compute.dxil") },
    OptShader { hash: 0x488b_335d_556e_f168, stage: Stage::Pixel, expected_binds: "da0336e6bc753d99", nvidia_only: false, dxil: include_bytes!("../../shaders/programs/opt/488b335d556ef168.pixel.dxil") },
    OptShader { hash: 0x488b_335d_556e_f168, stage: Stage::Quad, expected_binds: "8b0a24977a5f5db1", nvidia_only: false, dxil: include_bytes!("../../shaders/programs/opt/488b335d556ef168.quad-mask-pixel.dxil") },
    OptShader { hash: 0x4ee6_e34d_8e00_8c63, stage: Stage::Mesh, expected_binds: "6ff622d7dfe76b91", nvidia_only: false, dxil: include_bytes!("../../shaders/programs/opt/4ee6e34d8e008c63.mesh.dxil") },
    OptShader { hash: 0x573d_1857_e903_fab5, stage: Stage::Pixel, expected_binds: "bc2092d74ff1fcac", nvidia_only: false, dxil: include_bytes!("../../shaders/programs/opt/573d1857e903fab5.pixel.dxil") },
    OptShader { hash: 0x573d_1857_e903_fab5, stage: Stage::Quad, expected_binds: "f42cabc3002da2bd", nvidia_only: false, dxil: include_bytes!("../../shaders/programs/opt/573d1857e903fab5.quad-mask-pixel.dxil") },
    OptShader { hash: 0x5c62_24a6_bc3a_4066, stage: Stage::Compute, expected_binds: "26d9d6d93414a1d9", nvidia_only: false, dxil: include_bytes!("../../shaders/programs/opt/5c6224a6bc3a4066.compute.dxil") },
    OptShader { hash: 0x5cde_73a5_84c9_955a, stage: Stage::Mesh, expected_binds: "796bde05973fe1f7", nvidia_only: false, dxil: include_bytes!("../../shaders/programs/opt/5cde73a584c9955a.mesh.dxil") },
    OptShader { hash: 0x64ea_0f34_28db_6a24, stage: Stage::Pixel, expected_binds: "2c31cb2df531d714", nvidia_only: false, dxil: include_bytes!("../../shaders/programs/opt/64ea0f3428db6a24.pixel.dxil") },
    OptShader { hash: 0x64ea_0f34_28db_6a24, stage: Stage::Quad, expected_binds: "420737f8a32d2ece", nvidia_only: false, dxil: include_bytes!("../../shaders/programs/opt/64ea0f3428db6a24.quad-mask-pixel.dxil") },
    OptShader { hash: 0x6539_386a_badf_88c7, stage: Stage::Pixel, expected_binds: "fe1dde6629a58531", nvidia_only: true, dxil: include_bytes!("../../shaders/programs/opt/6539386abadf88c7.pixel.dxil") },
    OptShader { hash: 0x6539_386a_badf_88c7, stage: Stage::Quad, expected_binds: "d7b4eda29c838200", nvidia_only: true, dxil: include_bytes!("../../shaders/programs/opt/6539386abadf88c7.quad-mask-pixel.dxil") },
    OptShader { hash: 0x6800_ca45_31a4_15e8, stage: Stage::Quad, expected_binds: "a00ff4bc84da1c5b", nvidia_only: false, dxil: include_bytes!("../../shaders/programs/opt/6800ca4531a415e8.quad-mask-pixel.dxil") },
    OptShader { hash: 0x7923_14ea_e4f7_da77, stage: Stage::Mesh, expected_binds: "57c21e5923ad785c", nvidia_only: false, dxil: include_bytes!("../../shaders/programs/opt/792314eae4f7da77.mesh.dxil") },
    OptShader { hash: 0x7bde_fdfd_e461_f6e3, stage: Stage::Pixel, expected_binds: "424d2e3960730684", nvidia_only: true, dxil: include_bytes!("../../shaders/programs/opt/7bdefdfde461f6e3.pixel.dxil") },
    OptShader { hash: 0x7bde_fdfd_e461_f6e3, stage: Stage::Quad, expected_binds: "06273df02bf5ba90", nvidia_only: true, dxil: include_bytes!("../../shaders/programs/opt/7bdefdfde461f6e3.quad-mask-pixel.dxil") },
    OptShader { hash: 0x84ca_b312_955c_0693, stage: Stage::Compute, expected_binds: "abc0ab29a968e087", nvidia_only: false, dxil: include_bytes!("../../shaders/programs/opt/84cab312955c0693.compute.dxil") },
    OptShader { hash: 0x9037_76ba_469c_8bac, stage: Stage::Mesh, expected_binds: "6dcbfb955968451d", nvidia_only: false, dxil: include_bytes!("../../shaders/programs/opt/903776ba469c8bac.mesh.dxil") },
    OptShader { hash: 0x9146_291b_38ea_9ce1, stage: Stage::Compute, expected_binds: "0e5f8ae5df1a1bca", nvidia_only: false, dxil: include_bytes!("../../shaders/programs/opt/9146291b38ea9ce1.compute.dxil") },
    OptShader { hash: 0x93cb_d0fb_e56c_13e3, stage: Stage::Compute, expected_binds: "9abbfed6490d9af0", nvidia_only: false, dxil: include_bytes!("../../shaders/programs/opt/93cbd0fbe56c13e3.compute.dxil") },
    OptShader { hash: 0xadb3_ace5_98f9_5ee2, stage: Stage::Mesh, expected_binds: "f70a7a1b8bf530f5", nvidia_only: false, dxil: include_bytes!("../../shaders/programs/opt/adb3ace598f95ee2.mesh.dxil") },
    OptShader { hash: 0xb36c_288f_ccc7_67b0, stage: Stage::Pixel, expected_binds: "e8a59a624a5e5615", nvidia_only: false, dxil: include_bytes!("../../shaders/programs/opt/b36c288fccc767b0.pixel.dxil") },
    OptShader { hash: 0xb36c_288f_ccc7_67b0, stage: Stage::Quad, expected_binds: "d689bb90d49978ec", nvidia_only: false, dxil: include_bytes!("../../shaders/programs/opt/b36c288fccc767b0.quad-mask-pixel.dxil") },
    OptShader { hash: 0xb7a8_1f5b_96f4_ca93, stage: Stage::Mesh, expected_binds: "efd5dfb6620129fb", nvidia_only: false, dxil: include_bytes!("../../shaders/programs/opt/b7a81f5b96f4ca93.mesh.dxil") },
    OptShader { hash: 0xc944_3dc5_23f5_1e29, stage: Stage::Pixel, expected_binds: "0dab370b0cb23469", nvidia_only: false, dxil: include_bytes!("../../shaders/programs/opt/c9443dc523f51e29.pixel.dxil") },
    OptShader { hash: 0xc944_3dc5_23f5_1e29, stage: Stage::Quad, expected_binds: "308f379835fde5ee", nvidia_only: false, dxil: include_bytes!("../../shaders/programs/opt/c9443dc523f51e29.quad-mask-pixel.dxil") },
    OptShader { hash: 0xc962_201c_ddbd_d7dd, stage: Stage::Mesh, expected_binds: "04bbb28c82742bd2", nvidia_only: false, dxil: include_bytes!("../../shaders/programs/opt/c962201cddbdd7dd.mesh.dxil") },
    OptShader { hash: 0xca2e_b17e_bc82_d5bf, stage: Stage::Mesh, expected_binds: "1f074af35dc199ca", nvidia_only: false, dxil: include_bytes!("../../shaders/programs/opt/ca2eb17ebc82d5bf.mesh.dxil") },
    OptShader { hash: 0xd9fc_b8a4_425f_c59b, stage: Stage::Quad, expected_binds: "18a7f39701bc0114", nvidia_only: true, dxil: include_bytes!("../../shaders/programs/opt/d9fcb8a4425fc59b.quad-mask-pixel.dxil") },
    OptShader { hash: 0xda22_b2ad_fd4f_76d3, stage: Stage::Mesh, expected_binds: "61c30b48f019d267", nvidia_only: false, dxil: include_bytes!("../../shaders/programs/opt/da22b2adfd4f76d3.mesh.dxil") },
    OptShader { hash: 0xe5e9_af2b_bd2c_006a, stage: Stage::Pixel, expected_binds: "98e705dc77e77434", nvidia_only: true, dxil: include_bytes!("../../shaders/programs/opt/e5e9af2bbd2c006a.pixel.dxil") },
    OptShader { hash: 0xe5e9_af2b_bd2c_006a, stage: Stage::Quad, expected_binds: "9b1b8957a1868ca4", nvidia_only: true, dxil: include_bytes!("../../shaders/programs/opt/e5e9af2bbd2c006a.quad-mask-pixel.dxil") },
    OptShader { hash: 0xe6d8_226a_6870_f577, stage: Stage::Compute, expected_binds: "7a24bd7ee69b7b4a", nvidia_only: false, dxil: include_bytes!("../../shaders/programs/opt/e6d8226a6870f577.compute.dxil") },
    OptShader { hash: 0xea2e_adde_5509_0b27, stage: Stage::Mesh, expected_binds: "57c21e5923ad785c", nvidia_only: false, dxil: include_bytes!("../../shaders/programs/opt/ea2eadde55090b27.mesh.dxil") },
];

fn is_off(value: Option<&str>) -> bool {
    value.is_some_and(|v| matches!(v.trim().to_ascii_lowercase().as_str(), "0" | "off" | "false" | "no"))
}

/// The renderer's card is AMD's, and this is Wine.
static RADV: AtomicBool = AtomicBool::new(false);
/// It is an RTX 50 with one of the drivers [`TILED_SHADOWS`] is for.
static SHORT_OF_MEMORY: AtomicBool = AtomicBool::new(false);
/// The renderer's card and its driver are such that [`SUN_ON_NVIDIA`] runs.
static SUN: AtomicBool = AtomicBool::new(false);
/// The renderer's card has no DXR 1.1 ray tracing, so [`GTX_FAST_GI`] runs.
static NO_RAYS_GI: AtomicBool = AtomicBool::new(false);
/// Whether [`OPT_SHADERS`] overrides are enabled for this run.
static OPT_ENABLED: AtomicBool = AtomicBool::new(false);
/// Whether the renderer's card is NVIDIA (gates `nvidia_only` entries in [`OPT_SHADERS`]).
static IS_NVIDIA: AtomicBool = AtomicBool::new(false);

/// Says what the renderer draws with: the maker of its card, its name and driver (as Windows counts them), whether this is Wine, and whether it traces rays.
/// Before the first program is asked for.
pub(super) fn drawn_with(vendor: u32, name: &str, driver: u64, wine: bool, traces: bool) {
    let short = vendor == NVIDIA && !wine && super::mfg::classify_adapter_description(name) == super::mfg::Arch::Blackwell && runs_out(driver);
    SHORT_OF_MEMORY.store(short, Relaxed);
    if short {
        tracing::info!("PC renderer: an RTX 50 with one of the drivers 616 to 620: the sun's shadows run in the form these can compile");
    }
    RADV.store(is_radv(vendor, wine), Relaxed);
    if is_radv(vendor, wine) {
        tracing::info!("PC renderer: an AMD card under Wine: the animation graphs' program is our own");
    }
    SUN.store(sun_holds(vendor, name, driver, wine), Relaxed);
    let fast_gi = !traces && gtx_fast_gi();
    NO_RAYS_GI.store(fast_gi, Relaxed);
    if fast_gi {
        tracing::info!("PC renderer: no hardware DXR 1.1 rays: using Clancy for GTX fast GI shaders (34fb51b8a0312e82, 2dc364df5d3278b8, 940c2635dc1312f4; CLANCY_GTX_FAST_GI=0 disables)");
    }
    let nvidia = vendor == NVIDIA;
    let opt = opt_shaders_on();
    IS_NVIDIA.store(nvidia, Relaxed);
    OPT_ENABLED.store(opt, Relaxed);
    if opt {
        let active = OPT_SHADERS.iter().filter(|s| !s.nvidia_only || nvidia).count();
        tracing::info!("PC renderer: {active} optimized native shader overrides enabled (CLANCY_GTX_OPT_SHADERS=0 disables)");
    }
}

/// Whether an NVIDIA driver is one of 616.00 to 620.99 (32.0.16.1692 is 616.92).
fn runs_out(driver: u64) -> bool {
    let (build, revision) = ((driver >> 16 & 0xffff) as u32, (driver & 0xffff) as u32);
    revision < 10_000 && (61_600..62_100).contains(&(build % 10 * 10_000 + revision))
}

fn is_radv(vendor: u32, wine: bool) -> bool {
    vendor == AMD && wine
}

/// NVIDIA's compiler of the drivers 616 to 620 makes this program wrong for Blackwell cards.
/// Under Wine another compiler makes it, and nobody has looked.
fn sun_holds(vendor: u32, name: &str, driver: u64, wine: bool) -> bool {
    // (32.0.16.2147 is NVIDIA's 621.47.)
    let (build, revision) = (driver >> 16 & 0xffff, driver & 0xffff);
    let wrong = driver == 0 || (61600..62100).contains(&(build % 10 * 10_000 + revision));
    vendor == NVIDIA && !wine && !(wrong && classify_adapter_description(name) == Arch::Blackwell)
}

fn word(bytes: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(bytes.get(at..at.checked_add(4)?)?.try_into().ok()?))
}

/// A part of a program's container.
fn part<'a>(code: &'a [u8], name: &[u8; 4]) -> Option<&'a [u8]> {
    let parts = word(code, 28)?.min(64) as usize;
    let part = (0..parts).filter_map(|i| word(code, 32 + 4 * i)).map(|at| at as usize).find(|&at| code.get(at..at + 4) == Some(name))?;
    code.get(part + 8..part + 8 + word(code, part + 4)? as usize)
}

/// Whether a program wants a card that traces rays out of it (`D3D_SHADER_REQUIRES_RAYTRACING_TIER_1_1`). A pack for a card without has none.
fn traces(code: &[u8]) -> bool {
    part(code, b"SFI0").and_then(|wants| word(wants, 0)).is_some_and(|wants| wants & 0x10_0000 != 0)
}

/// Kind, space, first and last register of everything a program declares to bind (the `PSV0` part of its container), in order.
fn declared(code: &[u8]) -> Option<Vec<[u32; 4]>> {
    let data = part(code, b"PSV0")?;
    let list = 4 + word(data, 0)? as usize;
    let count = word(data, list)? as usize;
    if count == 0 {
        return Some(Vec::new());
    }
    let size = word(data, list + 4)? as usize;
    let mut all = (0..count)
        .map(|n| {
            let at = list + 8 + n * size;
            Some([word(data, at)?, word(data, at + 4)?, word(data, at + 8)?, word(data, at + 12)?])
        })
        .collect::<Option<Vec<_>>>()?;
    all.sort_unstable();
    Some(all)
}

/// Matches an entry in [`OPT_SHADERS`] when enabled, requiring bit-exact BLAKE3 `VSH5` binding bytes,
/// no new DXR 1.1 requirement, and `declared(opt) ⊆ declared(pack)`.
fn opt_match(shaders: &[OptShader], enabled: bool, is_nvidia: bool, hash: u64, stage: Stage, code: &[u8], bindings_bytes: &[u8]) -> Option<&'static [u8]> {
    if !enabled || bindings_bytes.is_empty() {
        return None;
    }
    let s = shaders.iter().find(|s| s.hash == hash && s.stage == stage && (!s.nvidia_only || is_nvidia))?;
    let digest = blake3::hash(bindings_bytes).to_hex();
    if &digest[..16] != s.expected_binds || (!traces(code) && traces(s.dxil)) {
        return None;
    }
    let pack_decl = declared(code)?;
    let opt_decl = declared(s.dxil)?;
    opt_decl.iter().all(|b| pack_decl.binary_search(b).is_ok()).then_some(s.dxil)
}

/// The newer code for program `hash`, of which a pack has `code` and serialized `bindings_bytes`.
pub(super) fn of(hash: u64, stage: Stage, code: &[u8], bindings_bytes: &[u8]) -> Option<&'static [u8]> {
    on(here(), hash, stage, code)
        .or_else(|| opt_match(OPT_SHADERS, OPT_ENABLED.load(Relaxed), IS_NVIDIA.load(Relaxed), hash, stage, code, bindings_bytes))
}

/// Another name when other programs of ours run in the place of the pack's: what was compiled of those before is of no use, and the pack's file says
/// nothing of it.
pub(super) fn named() -> super::compiled::Name {
    let base = named_by(here());
    let opt = OPT_ENABLED.load(Relaxed);
    if !opt {
        return base;
    }
    let nvidia = IS_NVIDIA.load(Relaxed);
    named_opt(base, OPT_SHADERS, nvidia)
}

fn named_opt(base: super::compiled::Name, shaders: &[OptShader], nvidia: bool) -> super::compiled::Name {
    use super::compiled::name;
    shaders.iter().filter(|s| !s.nvidia_only || nvidia).fold(base, |of, s| {
        let of = name(name(of, &s.hash.to_le_bytes()), &[s.stage as u8, u8::from(s.nvidia_only)]);
        name(name(of, s.expected_binds.as_bytes()), blake3::hash(s.dxil).as_bytes())
    })
}

type Program = (u64, &'static [&'static [u8]]);

/// Those for this PC.
fn here() -> impl Iterator<Item = &'static Program> {
    all(RADV.load(Relaxed), plain_lamps())
        .chain(SHORT_OF_MEMORY.load(Relaxed).then_some(&TILED_SHADOWS))
        .chain(SUN.load(Relaxed).then_some(&SUN_ON_NVIDIA))
        .chain(NO_RAYS_GI.load(Relaxed).then_some(GTX_FAST_GI.as_slice()).into_iter().flatten())
}

/// Those that run in the place of the pack's.
fn all(radv: bool, lamps: bool) -> impl Iterator<Item = &'static Program> {
    RENEWED.iter().chain(radv.then_some(&ROUNDS_ON_RADV)).chain(lamps.then_some(&LAMPS).into_iter().flatten())
}

fn named_by<'a>(programs: impl Iterator<Item = &'a (u64, &'a [&'a [u8]])>) -> super::compiled::Name {
    use super::compiled::{NAMELESS, name};
    programs.fold(NAMELESS, |of, (hash, forms)| forms.iter().fold(name(of, &hash.to_le_bytes()), |of, form| name(of, blake3::hash(form).as_bytes())))
}

fn on(mut all: impl Iterator<Item = &'static Program>, hash: u64, stage: Stage, code: &[u8]) -> Option<&'static [u8]> {
    if stage != Stage::Compute {
        return None;
    }
    let forms = all.find(|r| r.0 == hash)?.1;
    let there = declared(code)?;
    forms.iter().copied().find(|new| declared(new).as_ref() == Some(&there) && (traces(code) || !traces(new)))
}

#[cfg(test)]
mod lamps;
#[cfg(test)]
mod leaves;
#[cfg(test)]
mod nearby;
#[cfg(test)]
mod rounds;
#[cfg(test)]
mod skin;
#[cfg(test)]
mod sun;
#[cfg(test)]
mod tiles;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_newer_program_takes_the_place_of_one_that_binds_the_same() {
        for &(hash, forms) in all(false, true) {
            for (n, form) in forms.iter().enumerate() {
                assert!(form.starts_with(b"DXBC") && u32::from_le_bytes(form[24..28].try_into().unwrap()) as usize == form.len(), "{hash:016x}");
                assert!(!declared(form).unwrap().is_empty());
                // Each form for its own kind of pack, whatever else is in the code there.
                assert_eq!(of(hash, Stage::Compute, form, &[]).unwrap().as_ptr(), forms[n].as_ptr(), "{hash:016x}");
            }
            assert!(of(hash, Stage::Pixel, forms[0], &[]).is_none());
        }
    }

    /// The shadows of local lights trace. In a pack for a card without rays that program does not, and stays, though it may bind the same.
    #[test]
    fn a_program_that_traces_takes_no_place_of_one_that_does_not() {
        let tracing: Vec<_> = LAMPS.iter().filter(|(_, forms)| traces(forms[0])).collect();
        assert_eq!(tracing.len(), 5);
        for (hash, forms) in tracing {
            let mut without = forms[0].to_vec();
            let wants = part(&without, b"SFI0").unwrap().as_ptr() as usize - without.as_ptr() as usize;
            without[wants + 2] &= !0x10;
            assert!(!traces(&without) && declared(&without) == declared(forms[0]));
            // (With no ray it binds other things, which has the form for that kind of pack taken.)
            assert!(of(*hash, Stage::Compute, &without, &[]).is_none() && of(*hash, Stage::Compute, forms[0], &[]).is_some(), "{hash:016x}");
        }
    }

    #[test]
    fn the_drivers_that_run_out_of_memory_are_known_by_their_number() {
        let version = |build: u64, revision: u64| 32 << 48 | build << 16 | revision;
        for (build, revision, is) in [(16, 1599, false), (16, 1600, true), (16, 1692, true), (16, 2099, true), (16, 2100, false), (16, 2147, false), (15, 9144, false), (0, 0, false)] {
            assert_eq!(runs_out(version(build, revision)), is, "{build} {revision}");
        }
        // One form, which binds something, and nobody gets it unless the card was said.
        let (hash, forms) = TILED_SHADOWS;
        assert!(!declared(forms[0]).unwrap().is_empty() && of(hash, Stage::Compute, forms[0], &[]).is_none());
        assert!(on([&TILED_SHADOWS].into_iter(), hash, Stage::Compute, forms[0]).is_some());
        assert_ne!(named_by(all(false, true).chain([&TILED_SHADOWS])), named_by(all(false, true)));
    }

    #[test]
    fn the_graphs_program_is_ours_on_an_amd_card_under_wine_alone() {
        let (hash, forms) = ROUNDS_ON_RADV;
        for (vendor, wine, ours) in [(AMD, true, true), (AMD, false, false), (0x10de, true, false), (0x10de, false, false), (0x8086, true, false), (0, true, false)] {
            assert_eq!(is_radv(vendor, wine), ours, "{vendor:#x} {wine}");
            let new = on(all(is_radv(vendor, wine), true), hash, Stage::Compute, forms[0]);
            assert_eq!(new.map(<[u8]>::as_ptr), ours.then_some(forms[0].as_ptr()), "{vendor:#x} {wine}");
            // The others do not ask for the card.
            assert!(RENEWED.iter().all(|(hash, forms)| on(all(is_radv(vendor, wine), true), *hash, Stage::Compute, forms[0]).is_some()));
        }
        // Nobody has said which card it is (and none of these tests does): the pack's.
        assert!(of(hash, Stage::Compute, forms[0], &[]).is_none());
        // Not where the pack's binds anything else, and not in another stage.
        assert!(on(all(true, true), hash, Stage::Compute, RENEWED[0].1[0]).is_none() && on(all(true, true), hash, Stage::Pixel, forms[0]).is_none());
    }

    /// What the converter's own binds in a pack for any card: the words, the constants of its table at a register, the tables' lists.
    #[test]
    fn the_graphs_program_binds_what_the_packs_does() {
        assert_eq!(declared(ROUNDS_ON_RADV.1[0]).unwrap(), [[2, 0, 0, 0], [2, 1, 128, 128], [4, 1, 252, 252]]);
    }

    /// On NVIDIA's Blackwell cards the drivers 616 to 620 are said to make it wrong: there, and wherever nobody has seen it, the pack's runs.
    #[test]
    fn the_suns_program_is_ours_on_nvidias_cards_with_a_driver_that_makes_it_right() {
        let of = |n: u64| 32 << 48 | (10 + n / 10_000) << 16 | n % 10_000;
        for (vendor, name, driver, wine, ours) in [
            (NVIDIA, "NVIDIA GeForce RTX 3060 Ti", of(62147), false, true),
            (NVIDIA, "NVIDIA GeForce RTX 3060 Ti", of(61742), false, true),
            (NVIDIA, "NVIDIA GeForce RTX 4070 Ti", of(61742), false, true),
            (NVIDIA, "NVIDIA RTX 5000 Ada Generation", of(61742), false, true),
            (NVIDIA, "NVIDIA GeForce RTX 5070", of(61599), false, true),
            (NVIDIA, "NVIDIA GeForce RTX 5070", of(61600), false, false),
            (NVIDIA, "NVIDIA GeForce RTX 5090 Laptop GPU", of(61742), false, false),
            (NVIDIA, "NVIDIA RTX PRO 6000 Blackwell Workstation Edition", of(62099), false, false),
            (NVIDIA, "NVIDIA GeForce RTX 5070", of(62100), false, true),
            // (A driver that does not say which it is.)
            (NVIDIA, "NVIDIA GeForce RTX 5070", 0, false, false),
            (NVIDIA, "NVIDIA GeForce RTX 3060 Ti", of(62147), true, false),
            (AMD, "AMD Radeon RX 9070 XT", of(62147), false, false),
            (0x8086, "Intel(R) Arc(TM) B580 Graphics", of(62147), false, false),
        ] {
            assert_eq!(sun_holds(vendor, name, driver, wine), ours, "{name} {driver:#x} {wine}");
        }
        let (hash, forms) = SUN_ON_NVIDIA;
        assert_eq!(on(std::iter::once(&SUN_ON_NVIDIA), hash, Stage::Compute, forms[0]).map(<[u8]>::as_ptr), Some(forms[0].as_ptr()));
        assert!(on(all(true, false), hash, Stage::Compute, forms[0]).is_none());
        // Nobody has said which card it is (and none of these tests does): the pack's.
        assert!(super::of(hash, Stage::Compute, forms[0], &[]).is_none());
    }

    #[test]
    fn gtx_fast_gi_shaders_are_valid_dxbc_and_declare_bindings() {
        for &(hash, forms) in &GTX_FAST_GI {
            assert_eq!(forms.len(), 2, "{hash:016x} must have tabled and untabled forms");
            for (n, form) in forms.iter().enumerate() {
                assert!(
                    form.starts_with(b"DXBC") && u32::from_le_bytes(form[24..28].try_into().unwrap()) as usize == form.len(),
                    "{hash:016x} form {n}"
                );
                assert!(!declared(form).unwrap().is_empty(), "{hash:016x} form {n}");
                assert_eq!(
                    on(GTX_FAST_GI.iter(), hash, Stage::Compute, form).unwrap().as_ptr(),
                    form.as_ptr(),
                    "{hash:016x} form {n}"
                );
            }
            assert!(on(GTX_FAST_GI.iter(), hash, Stage::Pixel, forms[0]).is_none());
        }
    }

    /// When `CLANCY_TEST_PACK` points to a real `render.pack` on a D3D12 GPU, verifies that all 3
    /// `GTX_FAST_GI` overrides match `declared()` against the pack's real entries and compile cleanly
    /// into real D3D12 compute PSOs against the pack's exact root signatures with 0 debug complaints.
    #[test]
    fn gtx_fast_gi_matches_real_pack_and_compiles_on_gpu() {
        let Some(path) = std::env::var_os("CLANCY_TEST_PACK") else { return };
        let Some(gpu) = super::super::testgpu::Gpu::get() else { return };
        let pack = super::super::pack::Pack::open(std::path::Path::new(&path)).expect("open render.pack");
        for &(hash, _) in &GTX_FAST_GI {
            let prog = pack.program(hash, Stage::Compute).expect("program in render.pack");
            let ours = on(GTX_FAST_GI.iter(), hash, Stage::Compute, &prog.code)
                .unwrap_or_else(|| panic!("GTX_FAST_GI {hash:016x} did not match render.pack PSV0 bindings"));
            let sig = super::super::rootsig::build(&[(Stage::Compute, &prog.bindings)], false).expect("rootsig from pack bindings");
            let rs: windows::Win32::Graphics::Direct3D12::ID3D12RootSignature =
                unsafe { gpu.device.CreateRootSignature(0, &sig.bytes) }.expect("CreateRootSignature");
            let mut desc = windows::Win32::Graphics::Direct3D12::D3D12_COMPUTE_PIPELINE_STATE_DESC {
                pRootSignature: std::mem::ManuallyDrop::new(Some(rs)),
                CS: windows::Win32::Graphics::Direct3D12::D3D12_SHADER_BYTECODE {
                    pShaderBytecode: ours.as_ptr().cast(),
                    BytecodeLength: ours.len(),
                },
                ..Default::default()
            };
            let pso = unsafe {
                gpu.device.CreateComputePipelineState::<windows::Win32::Graphics::Direct3D12::ID3D12PipelineState>(&desc)
            };
            unsafe { std::mem::ManuallyDrop::drop(&mut desc.pRootSignature) };
            pso.unwrap_or_else(|e| panic!("CreateComputePipelineState failed for {hash:016x}: {e}"));
            println!(
                "Verified live GTX_FAST_GI {hash:016x}: pack={}B -> ours={}B, PSO compiled with 0 errors",
                prog.code.len(),
                ours.len()
            );
        }
        assert!(gpu.complaints().is_empty(), "D3D12 debug complaints: {:?}", gpu.complaints());
    }

    #[test]
    fn one_that_binds_anything_else_stays() {
        let (hash, forms) = RENEWED[0];
        let mut other = forms[0].to_vec();
        let part = other.windows(4).position(|w| w == b"PSV0").unwrap() + 8;
        let list = part + 4 + u32::from_le_bytes(other[part..part + 4].try_into().unwrap()) as usize;
        other[list + 8 + 8] ^= 1;
        assert!(of(hash, Stage::Compute, &other, &[]).is_none());
        assert!(of(hash, Stage::Compute, b"no container", &[]).is_none());
        assert!(of(hash ^ 1, Stage::Compute, forms[0], &[]).is_none());
        for n in 0..forms[0].len().min(4096) {
            let _ = declared(&forms[0][..n]);
        }
    }

    #[test]
    fn opt_shaders_are_valid_non_rt_dxbc() {
        assert_eq!(OPT_SHADERS.len(), 43);
        let fast_gi_hashes: Vec<u64> = GTX_FAST_GI.iter().map(|(h, _)| *h).collect();
        for s in OPT_SHADERS {
            assert!(
                s.dxil.starts_with(b"DXBC") && u32::from_le_bytes(s.dxil[24..28].try_into().unwrap()) as usize == s.dxil.len(),
                "{:016x} {:?}",
                s.hash,
                s.stage
            );
            assert!(!traces(s.dxil), "{:016x} must be non-RT", s.hash);
            assert!(!declared(s.dxil).unwrap().is_empty(), "{:016x} empty PSV0", s.hash);
            assert!(!fast_gi_hashes.contains(&s.hash), "{:016x} overlaps GTX_FAST_GI", s.hash);
            assert_eq!(s.expected_binds.len(), 16);
        }
        assert_ne!(named_opt(super::super::compiled::NAMELESS, OPT_SHADERS, true), named_opt(super::super::compiled::NAMELESS, OPT_SHADERS, false));
    }

    #[test]
    fn opt_shaders_match_real_pack_and_compile_on_gpu() {
        let Some(path) = std::env::var_os("CLANCY_TEST_PACK") else { return };
        let Some(gpu) = super::super::testgpu::Gpu::get() else { return };
        let pack = super::super::pack::Pack::open(std::path::Path::new(&path)).expect("open render.pack");
        let mut compute_compiled = 0usize;
        for s in OPT_SHADERS {
            let entry = pack.programs_entry_for_test(s.hash, s.stage).expect("program in render.pack");
            let matched = opt_match(OPT_SHADERS, true, true, s.hash, s.stage, entry.0, entry.1)
                .unwrap_or_else(|| panic!("OPT_SHADER {:016x} {:?} failed match against render.pack", s.hash, s.stage));
            assert_eq!(matched.as_ptr(), s.dxil.as_ptr());
            if s.stage == Stage::Compute {
                let prog = pack.program(s.hash, s.stage).expect("compute program");
                let sig = super::super::rootsig::build(&[(Stage::Compute, &prog.bindings)], false).expect("rootsig");
                let rs: windows::Win32::Graphics::Direct3D12::ID3D12RootSignature =
                    unsafe { gpu.device.CreateRootSignature(0, &sig.bytes) }.expect("CreateRootSignature");
                let mut desc = windows::Win32::Graphics::Direct3D12::D3D12_COMPUTE_PIPELINE_STATE_DESC {
                    pRootSignature: std::mem::ManuallyDrop::new(Some(rs)),
                    CS: windows::Win32::Graphics::Direct3D12::D3D12_SHADER_BYTECODE {
                        pShaderBytecode: matched.as_ptr().cast(),
                        BytecodeLength: matched.len(),
                    },
                    ..Default::default()
                };
                let pso = unsafe {
                    gpu.device.CreateComputePipelineState::<windows::Win32::Graphics::Direct3D12::ID3D12PipelineState>(&desc)
                };
                unsafe { std::mem::ManuallyDrop::drop(&mut desc.pRootSignature) };
                pso.unwrap_or_else(|e| panic!("CreateComputePipelineState failed for {:016x}: {e}", s.hash));
                compute_compiled += 1;
            }
        }
        println!("Verified all {} OPT_SHADERS against live render.pack; compiled {compute_compiled} compute PSOs on GPU with 0 errors", OPT_SHADERS.len());
        assert!(gpu.complaints().is_empty(), "D3D12 debug complaints: {:?}", gpu.complaints());
    }

    /// The pack of this PC has every one of them in a form there is a newer one for.
    #[test]
    #[ignore = "needs the pack of the game's programs"]
    fn every_one_has_its_place_in_the_real_pack() {
        let pack = super::super::pack::Pack::open(&super::super::pack::tests::real()).unwrap();
        for &(hash, forms) in all(false, true) {
            let program = pack.program(hash, Stage::Compute).unwrap();
            assert!(forms.iter().any(|f| **f == program.code[..]), "{hash:016x}");
        }
    }
}
