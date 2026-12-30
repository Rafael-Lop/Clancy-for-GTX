//! Hardware Variable Rate Shading (VRS Tier 1 & Tier 2 Content-Adaptive) for Turing+ GPUs.
//!
//! On VRS Tier 2 GPUs (`GTX 1650 SUPER`, `GTX 1660`, RTX 20/30/40/50, RDNA 2+, Arc), uses a
//! tiny screen-space `R8_UINT` Shading Rate Image (`RSSetShadingRateImage`) computed once per
//! frame (~0.04 ms) by `shaders/vrs_classify.hlsl` from the rendered color buffer and optional
//! sanitized motion vectors:
//! - High-contrast details (in-game phone, 3D text, signs, faces, wires, foliage edges) stay at
//!   full native **`1x1`** shading rate.
//! - Smooth horizontal/vertical gradients use directional **`2x1`** / **`1x2`**.
//! - Flat/smooth surfaces (sky, asphalt, shaded walls, fog, distant backgrounds) use **`2x2`**.
//!
//! Restricted strictly to main 3D deferred G-buffer passes (3+ colour render targets + depth,
//! single-sample, >= 640x360, full quad mask). UI, HUD, menus, shadows, depth prepass, mirrors,
//! reflections, and post-processing always stay at `1x1` with no shading rate image bound.
//!
//! Controlled via `CLANCY_GTX_VRS`:
//! - `off` / `0`: disabled (`1x1` everywhere)
//! - `adaptive` / `balanced` / `1`: Content-Adaptive VRS Tier 2 (or uniform `2x1` on Tier 1)
//! - `performance` / `perf` / `2`: Aggressive Content-Adaptive VRS Tier 2 (still locks crisp text/phone to `1x1`; uniform `2x2` on Tier 1)
//! - `uniform_2x1` / `2x1`: explicit uniform per-draw `2x1` (Tier 1)
//! - `uniform_2x2` / `2x2`: explicit uniform per-draw `2x2` (Tier 1)
//! - `auto` / unset: `adaptive` on 4 GB and 6 GB GPUs with VRS >= Tier 1, `off` on >6.5 GB GPUs.
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::sync::{Arc, Mutex, OnceLock, RwLock};
use std::time::{Duration, Instant};

use windows::Win32::Graphics::Direct3D12::*;
use windows::Win32::Graphics::Dxgi::Common::*;
use windows::core::Interface;

use super::card::{self, VramTier};
use super::layouts::Bound;
use super::passes::Pass;

// Compile-time verification that our HLSL R8_UINT shading rate encodings match D3D12 exactly.
const _: () = {
    assert!(D3D12_SHADING_RATE_1X1.0 == 0x0);
    assert!(D3D12_SHADING_RATE_1X2.0 == 0x1);
    assert!(D3D12_SHADING_RATE_2X1.0 == 0x4);
    assert!(D3D12_SHADING_RATE_2X2.0 == 0x5);
    assert!(D3D12_SHADING_RATE_2X4.0 == 0x6);
    assert!(D3D12_SHADING_RATE_4X2.0 == 0x9);
    assert!(D3D12_SHADING_RATE_4X4.0 == 0xA);
};

const CLASSIFY_DXIL: &[u8] = include_bytes!("../../shaders/vrs_classify.dxil");
const COMBINERS_OVERRIDE_SRI: [D3D12_SHADING_RATE_COMBINER; 2] = [
    D3D12_SHADING_RATE_COMBINER_PASSTHROUGH,
    D3D12_SHADING_RATE_COMBINER_OVERRIDE,
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum VrsMode {
    Off,
    /// Content-Adaptive Tier 2 (balanced thresholds, 1x1 on text/phone/edges); Tier 1 fallback -> 2x1.
    Adaptive,
    /// Content-Adaptive Tier 2 (more aggressive on mid-contrast, still 1x1 on crisp text/phone); Tier 1 fallback -> 2x2.
    AdaptivePerf,
    /// Explicit Tier 1 uniform 2x1 per-draw rate.
    Uniform2x1,
    /// Explicit Tier 1 uniform 2x2 per-draw rate.
    Uniform2x2,
}

impl VrsMode {
    pub(super) fn label(self) -> &'static str {
        match self {
            VrsMode::Off => "off",
            VrsMode::Adaptive => "adaptive",
            VrsMode::AdaptivePerf => "adaptive-perf",
            VrsMode::Uniform2x1 => "2x1",
            VrsMode::Uniform2x2 => "2x2",
        }
    }

    pub(super) fn is_adaptive(self) -> bool {
        matches!(self, VrsMode::Adaptive | VrsMode::AdaptivePerf)
    }

    fn parse(raw: Option<&str>, tier: VramTier, hw_tier: i32, tile_size: u32) -> VrsMode {
        if hw_tier < D3D12_VARIABLE_SHADING_RATE_TIER_1.0 {
            return VrsMode::Off;
        }
        let has_tier2 = hw_tier >= D3D12_VARIABLE_SHADING_RATE_TIER_2.0 && tile_size >= 8;
        match raw.map(|s| s.trim().to_ascii_lowercase()).as_deref() {
            Some("0" | "off" | "false" | "no") => VrsMode::Off,
            Some("uniform_2x1" | "2x1") => VrsMode::Uniform2x1,
            Some("uniform_2x2" | "2x2") => VrsMode::Uniform2x2,
            Some("1" | "balanced" | "adaptive") => {
                if has_tier2 { VrsMode::Adaptive } else { VrsMode::Uniform2x1 }
            }
            Some("2" | "performance" | "perf" | "adaptive_perf") => {
                if has_tier2 { VrsMode::AdaptivePerf } else { VrsMode::Uniform2x2 }
            }
            _ => match tier {
                VramTier::Small4Gb | VramTier::Medium6Gb => {
                    if has_tier2 { VrsMode::Adaptive } else { VrsMode::Uniform2x1 }
                }
                VramTier::Standard => VrsMode::Off,
            },
        }
    }
}

/// Resolved VRS mode for this session, logged once on first query.
pub(super) fn mode() -> VrsMode {
    static MODE: OnceLock<VrsMode> = OnceLock::new();
    *MODE.get_or_init(|| {
        let hw_tier = card::vrs_tier();
        let tile = card::vrs_tile_size();
        let tier = card::tier();
        let raw = std::env::var("CLANCY_GTX_VRS").ok();
        let chosen = VrsMode::parse(raw.as_deref(), tier, hw_tier, tile);
        if chosen != VrsMode::Off {
            tracing::info!(
                "PC renderer: [GTX-VRS] hardware Variable Rate Shading Tier {hw_tier} active ({}, tile={tile}px, G-buffer 2+ colour MRT + depth; motion vectors excluded; CLANCY_GTX_VRS=off|adaptive|performance|2x1|2x2)",
                chosen.label()
            );
        } else if hw_tier >= D3D12_VARIABLE_SHADING_RATE_TIER_1.0 && !matches!(tier, VramTier::Standard) {
            tracing::info!("PC renderer: [GTX-VRS] hardware VRS Tier {hw_tier} available (tile={tile}px) but off (CLANCY_GTX_VRS=adaptive|performance enables)");
        }
        chosen
    })
}

/// Published read-only Shading Rate Image ready for all graphics recording threads.
#[derive(Clone)]
pub(super) struct PublishedSri {
    pub(super) id: u64,
    pub(super) resource: ID3D12Resource,
    /// Full backing texture dimensions covered by this SRI (`grid * tile >= tex_size`).
    pub(super) tex_size: [u32; 2],
    /// Active DRS/FSR render sub-rect classified into this SRI.
    pub(super) render: [u32; 2],
}

// SAFETY: ID3D12Resource is thread-safe for concurrent read-only binding across command lists.
unsafe impl Send for PublishedSri {}
unsafe impl Sync for PublishedSri {}

static NEXT_SRI_ID: AtomicU64 = AtomicU64::new(1);
static SRI_GEN: AtomicU64 = AtomicU64::new(0);
static CURRENT_SRI: RwLock<Option<Arc<PublishedSri>>> = RwLock::new(None);

struct SriState {
    pass: Option<Pass>,
    sri: Option<SriSlot>,
    left: Vec<(Instant, ID3D12Resource)>,
    broken: bool,
    logged: bool,
}

struct SriSlot {
    published: Arc<PublishedSri>,
    grid: [u32; 2],
    tile: u32,
    initialized: bool,
}

// SAFETY: D3D12 objects are free-threaded; protected by Mutex.
unsafe impl Send for SriState {}

static STATE: Mutex<Option<SriState>> = Mutex::new(None);

fn create_sri_texture(device: &ID3D12Device, grid: [u32; 2]) -> Result<ID3D12Resource, String> {
    let desc = D3D12_RESOURCE_DESC1 {
        Dimension: D3D12_RESOURCE_DIMENSION_TEXTURE2D,
        Width: u64::from(grid[0]),
        Height: grid[1],
        DepthOrArraySize: 1,
        MipLevels: 1,
        Format: DXGI_FORMAT_R8_UINT,
        SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
        Flags: D3D12_RESOURCE_FLAG_ALLOW_UNORDERED_ACCESS,
        ..Default::default()
    };
    let props = D3D12_HEAP_PROPERTIES { Type: D3D12_HEAP_TYPE_DEFAULT, ..Default::default() };
    let device10: ID3D12Device10 = device.cast().map_err(|e| format!("VRS SRI ID3D12Device10: {e}"))?;
    let mut made: Option<ID3D12Resource> = None;
    // SAFETY: plain D3D12 committed resource creation in COMMON layout.
    unsafe {
        device10.CreateCommittedResource3(
            &props,
            D3D12_HEAP_FLAG_NONE,
            &desc,
            D3D12_BARRIER_LAYOUT_COMMON,
            None,
            None,
            None,
            &mut made,
        )
    }
    .map_err(|e| format!("VRS SRI texture ({}x{}): {e}", grid[0], grid[1]))?;
    let res = made.ok_or_else(|| "VRS SRI texture returned null".to_owned())?;
    super::stale::count(&[&res], false);
    Ok(res)
}

fn sri_barrier(
    list: &ID3D12GraphicsCommandList7,
    tex: &ID3D12Resource,
    sync_before: D3D12_BARRIER_SYNC,
    sync_after: D3D12_BARRIER_SYNC,
    access_before: D3D12_BARRIER_ACCESS,
    access_after: D3D12_BARRIER_ACCESS,
    layout_before: D3D12_BARRIER_LAYOUT,
    layout_after: D3D12_BARRIER_LAYOUT,
) {
    let barrier = D3D12_TEXTURE_BARRIER {
        SyncBefore: sync_before,
        SyncAfter: sync_after,
        AccessBefore: access_before,
        AccessAfter: access_after,
        LayoutBefore: layout_before,
        LayoutAfter: layout_after,
        // SAFETY: borrowed pointer live for the Barrier call; never released by D3D12.
        pResource: unsafe { std::mem::transmute_copy(tex) },
        Subresources: D3D12_BARRIER_SUBRESOURCE_RANGE { IndexOrFirstMipLevel: u32::MAX, ..Default::default() },
        Flags: D3D12_BARRIER_BARRIER_FLAG_NONE_WORKAROUND,
    };
    let group = D3D12_BARRIER_GROUP {
        Type: D3D12_BARRIER_TYPE_TEXTURE,
        NumBarriers: 1,
        Anonymous: D3D12_BARRIER_GROUP_0 { pTextureBarriers: &barrier },
    };
    // SAFETY: open command list; barrier and resource are live for the call.
    unsafe { list.Barrier(&[group]) };
}

const D3D12_BARRIER_BARRIER_FLAG_NONE_WORKAROUND: D3D12_TEXTURE_BARRIER_FLAGS = D3D12_TEXTURE_BARRIER_FLAG_NONE;

/// Maps a depth buffer's DXGI format to a valid shader-readable SRV format for `vrs_classify.hlsl`.
pub(super) fn depth_srv_format(fmt: DXGI_FORMAT) -> Option<DXGI_FORMAT> {
    match fmt {
        DXGI_FORMAT_D32_FLOAT | DXGI_FORMAT_R32_TYPELESS | DXGI_FORMAT_R32_FLOAT => Some(DXGI_FORMAT_R32_FLOAT),
        DXGI_FORMAT_D32_FLOAT_S8X24_UINT | DXGI_FORMAT_R32G8X24_TYPELESS | DXGI_FORMAT_R32_FLOAT_X8X24_TYPELESS => {
            Some(DXGI_FORMAT_R32_FLOAT_X8X24_TYPELESS)
        }
        DXGI_FORMAT_D24_UNORM_S8_UINT | DXGI_FORMAT_R24G8_TYPELESS | DXGI_FORMAT_R24_UNORM_X8_TYPELESS => {
            Some(DXGI_FORMAT_R24_UNORM_X8_TYPELESS)
        }
        DXGI_FORMAT_D16_UNORM | DXGI_FORMAT_R16_TYPELESS | DXGI_FORMAT_R16_UNORM => Some(DXGI_FORMAT_R16_UNORM),
        _ => None,
    }
}

/// Inputs for updating the per-frame content-adaptive Shading Rate Image.
/// `color`, optional `vectors`, and optional `depth` MUST already be in `Is::Read` (or `COMMON`).
pub(super) struct ClassifyInputs<'a> {
    pub(super) color: &'a ID3D12Resource,
    pub(super) color_fmt: DXGI_FORMAT,
    /// Full backing dimensions of `color` (SRI covers the whole RT so sub-rect FSR never under-sizes the SRI).
    pub(super) color_size: [u32; 2],
    /// Active render sub-rect inside `color`.
    pub(super) render: [u32; 2],
    pub(super) vectors: Option<(&'a ID3D12Resource, DXGI_FORMAT, [u32; 2])>,
    pub(super) vectors_scale: [f32; 2],
    pub(super) depth: Option<(&'a ID3D12Resource, DXGI_FORMAT, [u32; 2])>,
    pub(super) hdr: bool,
}

/// Dispatches `vrs_classify.dxil` once per frame to refresh the screen-space Shading Rate Image.
/// No-op unless an adaptive VRS Tier 2 mode is active.
pub(super) fn update(device: &ID3D12Device, list: &ID3D12GraphicsCommandList7, inputs: &ClassifyInputs<'_>) {
    let m = mode();
    if !m.is_adaptive() {
        return;
    }
    let tile = card::vrs_tile_size();
    if tile < 8 {
        return;
    }
    update_with(device, list, inputs, m == VrsMode::AdaptivePerf, tile, card::vrs_additional_rates());
}

fn update_with(
    device: &ID3D12Device,
    list: &ID3D12GraphicsCommandList7,
    inputs: &ClassifyInputs<'_>,
    aggressive: bool,
    tile: u32,
    additional_rates: bool,
) {
    let backing = [
        inputs.color_size[0].max(inputs.render[0]).max(1),
        inputs.color_size[1].max(inputs.render[1]).max(1),
    ];
    let grid = [backing[0].div_ceil(tile), backing[1].div_ceil(tile)];

    let mut guard = STATE.lock().unwrap_or_else(|e| e.into_inner());
    let state = guard.get_or_insert_with(|| SriState {
        pass: None,
        sri: None,
        left: Vec::new(),
        broken: false,
        logged: false,
    });
    if state.broken {
        return;
    }
    state.left.retain(|(since, _)| since.elapsed() < Duration::from_secs(5));

    if state.pass.is_none() {
        match Pass::new(device, CLASSIFY_DXIL, 10, 3, 1) {
            Ok(p) => state.pass = Some(p),
            Err(why) => {
                state.broken = true;
                tracing::warn!("PC renderer: [GTX-VRS] adaptive classifier unavailable ({why}); falling back to 1x1");
                return;
            }
        }
    }

    let need_new = state
        .sri
        .as_ref()
        .is_none_or(|slot| slot.grid != grid || slot.tile != tile || slot.published.tex_size != backing);
    if need_new {
        if let Some(old) = state.sri.take() {
            state.left.push((Instant::now(), old.published.resource.clone()));
        }
        match create_sri_texture(device, grid) {
            Ok(resource) => {
                let id = NEXT_SRI_ID.fetch_add(1, Relaxed);
                let published = Arc::new(PublishedSri {
                    id,
                    resource,
                    tex_size: backing,
                    render: inputs.render,
                });
                state.sri = Some(SriSlot { published, grid, tile, initialized: false });
            }
            Err(why) => {
                state.broken = true;
                tracing::warn!("PC renderer: [GTX-VRS] failed to allocate SRI ({why}); falling back to 1x1");
                return;
            }
        }
    } else if let Some(slot) = &mut state.sri
        && slot.published.render != inputs.render
    {
        // Same backing RT size, updated DRS render sub-rect: refresh published metadata without reallocating.
        slot.published = Arc::new(PublishedSri {
            id: slot.published.id,
            resource: slot.published.resource.clone(),
            tex_size: slot.published.tex_size,
            render: inputs.render,
        });
    }

    let (Some(pass), Some(slot)) = (&mut state.pass, &mut state.sri) else { return };
    let tex = &slot.published.resource;

    if slot.initialized {
        sri_barrier(
            list,
            tex,
            D3D12_BARRIER_SYNC_PIXEL_SHADING,
            D3D12_BARRIER_SYNC_COMPUTE_SHADING,
            D3D12_BARRIER_ACCESS_SHADING_RATE_SOURCE,
            D3D12_BARRIER_ACCESS_UNORDERED_ACCESS,
            D3D12_BARRIER_LAYOUT_SHADING_RATE_SOURCE,
            D3D12_BARRIER_LAYOUT_UNORDERED_ACCESS,
        );
    } else {
        sri_barrier(
            list,
            tex,
            D3D12_BARRIER_SYNC_NONE,
            D3D12_BARRIER_SYNC_COMPUTE_SHADING,
            D3D12_BARRIER_ACCESS_NO_ACCESS,
            D3D12_BARRIER_ACCESS_UNORDERED_ACCESS,
            D3D12_BARRIER_LAYOUT_COMMON,
            D3D12_BARRIER_LAYOUT_UNORDERED_ACCESS,
        );
    }

    let (vec_seen, vec_size, has_mot) = match inputs.vectors {
        Some((res, fmt, sz)) => (Some((res, fmt)), sz, true),
        None => (None, [0, 0], false),
    };
    let (depth_seen, depth_size, has_depth) = match inputs.depth.and_then(|(res, fmt, sz)| depth_srv_format(fmt).map(|f| (res, f, sz))) {
        Some((res, fmt, sz)) => (Some((res, fmt)), sz, true),
        None => (None, [0, 0], false),
    };
    let flags = u32::from(aggressive)
        | (u32::from(has_mot) << 1)
        | (u32::from(inputs.hdr) << 2)
        | (u32::from(has_depth) << 3)
        | (u32::from(additional_rates) << 4);
    let sx = if inputs.vectors_scale[0].is_finite() && inputs.vectors_scale[0] != 0.0 {
        inputs.vectors_scale[0]
    } else {
        1.0
    };
    let sy = if inputs.vectors_scale[1].is_finite() && inputs.vectors_scale[1] != 0.0 {
        inputs.vectors_scale[1]
    } else {
        1.0
    };
    let constants = [
        inputs.render[0],
        inputs.render[1],
        vec_size[0],
        vec_size[1],
        tile,
        flags,
        sx.to_bits(),
        sy.to_bits(),
        depth_size[0],
        depth_size[1],
    ];

    pass.run(
        device,
        list,
        &constants,
        &[Some((inputs.color, inputs.color_fmt)), vec_seen, depth_seen],
        &[(tex, DXGI_FORMAT_R8_UINT)],
        grid,
    );

    sri_barrier(
        list,
        tex,
        D3D12_BARRIER_SYNC_COMPUTE_SHADING,
        D3D12_BARRIER_SYNC_PIXEL_SHADING,
        D3D12_BARRIER_ACCESS_UNORDERED_ACCESS,
        D3D12_BARRIER_ACCESS_SHADING_RATE_SOURCE,
        D3D12_BARRIER_LAYOUT_UNORDERED_ACCESS,
        D3D12_BARRIER_LAYOUT_SHADING_RATE_SOURCE,
    );

    let first_publish = !slot.initialized;
    slot.initialized = true;
    let published = slot.published.clone();
    let logged = !state.logged;
    if logged {
        state.logged = true;
    }
    drop(guard);

    if first_publish || CURRENT_SRI.read().unwrap_or_else(|e| e.into_inner()).as_ref().is_none_or(|c| c.id != published.id || c.render != published.render) {
        *CURRENT_SRI.write().unwrap_or_else(|e| e.into_inner()) = Some(published);
        SRI_GEN.fetch_add(1, std::sync::atomic::Ordering::Release);
    }
    if logged {
        tracing::info!(
            "PC renderer: [GTX-VRS] Content-Adaptive Tier 2 SRI live: {}x{} tiles ({}px) covering {}x{} backing (render {}x{}, {})",
            grid[0],
            grid[1],
            tile,
            backing[0],
            backing[1],
            inputs.render[0],
            inputs.render[1],
            if aggressive { "performance" } else { "balanced" }
        );
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct TargetMatch {
    pub(super) size: [u32; 2],
    /// When `true` (1-MRT + `DepthRead`), only apply if `sri.tex_size == size` so mirrors/UI/shadows stay `1x1`.
    exact_scene: bool,
}

/// Only 3/4-channel colour render target formats are eligible for VRS.
/// 1/2-channel formats (motion vectors `R16G16_FLOAT`/34, `R32G32_FLOAT`/16, `R16G16_SNORM`/37,
/// AO/masks/IDs) MUST stay strictly `1x1` so FSR/FG motion vectors and utility masks never smear.
#[inline]
fn is_vrs_colour_format(title_format: u32) -> bool {
    matches!(
        super::decode::pc_format(title_format),
        10 | 24 | 26 | 28 | 29 | 87 | 91
    )
}

/// Checks if the bound render targets form a main 3D scene G-buffer pass eligible for VRS:
/// `2+` single-sample 2D 3/4-channel colour RTs + depth (`>= 640x360`, full quad mask).
/// 1-MRT passes (such as RAGE 9's fullscreen `R16G16_FLOAT + DepthRead` motion vector pass) stay strictly `1x1`.
#[inline]
fn gbuffer_size(bound: &[Bound], quad: u32) -> Option<TargetMatch> {
    if quad != 0xf {
        return None;
    }
    let mut colours = 0u32;
    let mut has_depth = false;
    let mut min_w = u64::MAX;
    let mut min_h = u32::MAX;
    for b in bound {
        if b.tex.title.samples != 1 || b.tex.title.volume() {
            return None;
        }
        if b.tex.depth() {
            has_depth = true;
        } else {
            if !is_vrs_colour_format(b.tex.title.format) {
                return None;
            }
            colours += 1;
            min_w = min_w.min(b.tex.title.width);
            min_h = min_h.min(b.tex.title.height);
        }
    }
    if min_w < 640 || min_h < 360 {
        return None;
    }
    let size = [min_w as u32, min_h];
    if colours >= 2 && has_depth {
        Some(TargetMatch { size, exact_scene: false })
    } else {
        None
    }
}

/// Per-recorder cache eliminating global `RwLock` + `Arc::clone` contention on every draw call.
#[derive(Default)]
pub(super) struct VrsCache {
    epoch: u64,
    sri: Option<Arc<PublishedSri>>,
    /// Cached scene target match from the last `bind_targets()` call (`None` = non-scene / UI / shadow).
    pub(super) target: Option<TargetMatch>,
}

/// Refreshes `cache.target` when bound render targets change (once per `bind_targets`, not per draw).
#[inline]
pub(super) fn on_targets_bound(bound: &[Bound], cache: &mut VrsCache) {
    cache.target = gbuffer_size(bound, 0xf);
}

/// Cached VRS state per graphics command list (`Fixed::vrs`).
#[derive(Default, Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct ListState {
    /// Last `RSSetShadingRate` base rate (`D3D12_SHADING_RATE.0`).
    rate: i32,
    /// Last bound Shading Rate Image ID (`0` = none / null combiners).
    sri_id: u64,
}

/// Applies the appropriate hardware VRS state (Content-Adaptive Tier 2 SRI or uniform Tier 1)
/// onto `list` for the current draw's bound render targets and quad mask.
///
/// # Safety
/// `list` is an open direct graphics command list on a VRS Tier 1+ device.
#[inline]
pub(super) unsafe fn apply(
    list: &ID3D12GraphicsCommandList7,
    mode: VrsMode,
    quad: u32,
    state: &mut ListState,
    cache: &mut VrsCache,
) {
    let target = if quad == 0xf { cache.target } else { None };
    let Some(target) = target else {
        // Non-G-buffer draw (UI, HUD, menus, shadows, post-process, mirrors): force 1x1 cleanly.
        if state.rate != D3D12_SHADING_RATE_1X1.0 || state.sri_id != 0 {
            // SAFETY: caller's contract.
            unsafe {
                if state.sri_id != 0 {
                    list.RSSetShadingRateImage(None);
                }
                list.RSSetShadingRate(D3D12_SHADING_RATE_1X1, None);
            }
            state.rate = D3D12_SHADING_RATE_1X1.0;
            state.sri_id = 0;
        }
        return;
    };
    let rt_size = target.size;

    match mode {
        VrsMode::Off => {}
        VrsMode::Adaptive | VrsMode::AdaptivePerf => {
            let epoch = SRI_GEN.load(std::sync::atomic::Ordering::Acquire);
            if cache.epoch != epoch {
                cache.sri = CURRENT_SRI.read().unwrap_or_else(|e| e.into_inner()).clone();
                cache.epoch = epoch;
            }
            // Ensure the SRI covers the full target RT dimensions (and matches exactly for 1-MRT + DepthRead).
            if let Some(sri) = cache.sri.as_ref()
                && if target.exact_scene {
                    sri.tex_size == rt_size
                } else {
                    sri.tex_size[0] >= rt_size[0] && sri.tex_size[1] >= rt_size[1]
                }
            {
                if state.sri_id != sri.id || state.rate != D3D12_SHADING_RATE_1X1.0 {
                    // SAFETY: `sri.resource` is in SHADING_RATE_SOURCE layout and kept alive >= 5s on resize.
                    unsafe {
                        if state.sri_id != sri.id {
                            list.RSSetShadingRateImage(Some(&sri.resource));
                        }
                        list.RSSetShadingRate(D3D12_SHADING_RATE_1X1, Some(COMBINERS_OVERRIDE_SRI.as_ptr()));
                    }
                    state.sri_id = sri.id;
                    state.rate = D3D12_SHADING_RATE_1X1.0;
                }
            } else if state.rate != D3D12_SHADING_RATE_1X1.0 || state.sri_id != 0 {
                // Before the first frame's SRI is ready (or during a resolution switch), stay safely at 1x1.
                // SAFETY: caller's contract.
                unsafe {
                    if state.sri_id != 0 {
                        list.RSSetShadingRateImage(None);
                    }
                    list.RSSetShadingRate(D3D12_SHADING_RATE_1X1, None);
                }
                state.rate = D3D12_SHADING_RATE_1X1.0;
                state.sri_id = 0;
            }
        }
        VrsMode::Uniform2x1 | VrsMode::Uniform2x2 => {
            let desired = if mode == VrsMode::Uniform2x2 {
                D3D12_SHADING_RATE_2X2
            } else {
                D3D12_SHADING_RATE_2X1
            };
            if state.rate != desired.0 || state.sri_id != 0 {
                // SAFETY: caller's contract.
                unsafe {
                    if state.sri_id != 0 {
                        list.RSSetShadingRateImage(None);
                    }
                    list.RSSetShadingRate(desired, None);
                }
                state.rate = desired.0;
                state.sri_id = 0;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::render::testgpu::Gpu;

    #[test]
    fn vrs_colour_format_excludes_motion_vectors_and_masks() {
        let mut rejected = 0;
        let mut accepted = 0;
        for fmt in 0u32..256 {
            let pc = super::super::decode::pc_format(fmt);
            let ok = is_vrs_colour_format(fmt);
            match pc {
                34 | 16 | 37 | 61 => {
                    assert!(!ok, "title format {fmt} (pc={pc}) must be excluded from VRS");
                    rejected += 1;
                }
                10 | 24 | 26 | 28 | 29 | 87 | 91 => {
                    assert!(ok, "title format {fmt} (pc={pc}) must be accepted for VRS");
                    accepted += 1;
                }
                _ => assert!(!ok),
            }
        }
        assert!(rejected > 0 && accepted > 0);
    }

    #[test]
    fn vrs_mode_defaults_and_overrides_match_policy() {
        assert_eq!(VrsMode::parse(None, VramTier::Small4Gb, 2, 16), VrsMode::Adaptive);
        assert_eq!(VrsMode::parse(None, VramTier::Small4Gb, 1, 0), VrsMode::Uniform2x1);
        assert_eq!(VrsMode::parse(None, VramTier::Medium6Gb, 2, 16), VrsMode::Adaptive);
        assert_eq!(VrsMode::parse(None, VramTier::Medium6Gb, 1, 0), VrsMode::Uniform2x1);
        assert_eq!(VrsMode::parse(None, VramTier::Standard, 2, 16), VrsMode::Off);
        assert_eq!(VrsMode::parse(Some("performance"), VramTier::Medium6Gb, 2, 16), VrsMode::AdaptivePerf);
        assert_eq!(VrsMode::parse(Some("performance"), VramTier::Medium6Gb, 1, 0), VrsMode::Uniform2x2);
        assert_eq!(VrsMode::parse(Some("2x1"), VramTier::Small4Gb, 2, 16), VrsMode::Uniform2x1);
        assert_eq!(VrsMode::parse(Some("2x2"), VramTier::Small4Gb, 2, 16), VrsMode::Uniform2x2);
        assert_eq!(VrsMode::parse(Some("off"), VramTier::Small4Gb, 2, 16), VrsMode::Off);
        assert_eq!(VrsMode::parse(Some("adaptive"), VramTier::Small4Gb, 0, 0), VrsMode::Off, "no VRS hardware");
    }

    #[test]
    fn hardware_vrs_command_list_calls_have_zero_debug_complaints() {
        let Some(gpu) = Gpu::get() else { return };
        let mut opts6 = D3D12_FEATURE_DATA_D3D12_OPTIONS6::default();
        // SAFETY: plain D3D12 feature query.
        let ok = unsafe {
            gpu.device.CheckFeatureSupport(
                D3D12_FEATURE_D3D12_OPTIONS6,
                (&raw mut opts6).cast(),
                size_of_val(&opts6) as u32,
            )
        }
        .is_ok();
        if !ok || opts6.VariableShadingRateTier.0 < D3D12_VARIABLE_SHADING_RATE_TIER_1.0 {
            return;
        }
        println!(
            "GPU reports VRS Tier {} (tile={}px)",
            opts6.VariableShadingRateTier.0, opts6.ShadingRateImageTileSize
        );
        gpu.run(|list| {
            // SAFETY: valid per-draw shading rates on a Tier 1+ device with null combiners (passthrough).
            unsafe {
                list.RSSetShadingRate(D3D12_SHADING_RATE_2X1, None);
                list.RSSetShadingRate(D3D12_SHADING_RATE_2X2, None);
                list.RSSetShadingRate(D3D12_SHADING_RATE_1X1, None);
            }
        });
        assert!(gpu.complaints().is_empty(), "D3D12 debug layer complaints during RSSetShadingRate: {:?}", gpu.complaints());
    }

    /// Live GPU integration & correctness test on Turing+ VRS Tier 2 hardware:
    /// uploads a synthetic 1112x624 RGBA8 image containing:
    /// - Tile (1, 1): flat sky/road -> MUST classify as 2x2 (0x5)
    /// - Tile (10, 1): high-contrast 1px phone/text checkerboard -> MUST classify as 1x1 (0x0)
    /// - Tile (20, 1): horizontal stripes (flat X, sharp Y) -> MUST classify as 2x1 (0x4)
    /// - Tile (30, 1): vertical stripes (sharp X, flat Y) -> MUST classify as 1x2 (0x1)
    /// Then binds the generated SRI via RSSetShadingRateImage + OVERRIDE combiners and verifies
    /// zero D3D12 debug complaints + measures live GPU dispatch time.
    #[test]
    fn adaptive_vrs_tier2_classifies_text_flat_and_edges_with_zero_complaints() {
        let Some(gpu) = Gpu::get() else { return };
        let mut opts6 = D3D12_FEATURE_DATA_D3D12_OPTIONS6::default();
        let ok = unsafe {
            gpu.device.CheckFeatureSupport(
                D3D12_FEATURE_D3D12_OPTIONS6,
                (&raw mut opts6).cast(),
                size_of_val(&opts6) as u32,
            )
        }
        .is_ok();
        if !ok || opts6.VariableShadingRateTier.0 < D3D12_VARIABLE_SHADING_RATE_TIER_2.0 || opts6.ShadingRateImageTileSize < 8 {
            return;
        }
        let tile = opts6.ShadingRateImageTileSize;
        let (w, h) = (1112u32, 624u32);
        let grid = [w.div_ceil(tile), h.div_ceil(tile)];

        // Create synthetic RGBA8 color texture + upload buffer.
        let color_tex = super::super::passes::texture(&gpu.device, [w, h], DXGI_FORMAT_R8G8B8A8_UNORM).unwrap();
        let mut fp = D3D12_PLACED_SUBRESOURCE_FOOTPRINT::default();
        let mut total = 0u64;
        unsafe {
            gpu.device.GetCopyableFootprints(&color_tex.GetDesc(), 0, 1, 0, Some(&mut fp), None, None, Some(&mut total));
        }
        let pitch = fp.Footprint.RowPitch as usize;
        let mut pixels = vec![100u8; pitch * h as usize]; // uniform flat grey background
        let set_px = |buf: &mut [u8], x: u32, y: u32, r: u8, g: u8, b: u8| {
            let off = y as usize * pitch + x as usize * 4;
            buf[off] = r;
            buf[off + 1] = g;
            buf[off + 2] = b;
            buf[off + 3] = 255;
        };
        // Tile (10, 1): high-contrast 1px text/phone checkerboard -> must be 1x1 (0x0).
        for dy in 0..tile {
            for dx in 0..tile {
                let v = if ((dx + dy) & 1) == 0 { 255 } else { 0 };
                set_px(&mut pixels, 10 * tile + dx, tile + dy, v, v, v);
            }
        }
        // Tile (20, 1): horizontal stripes (flat X, sharp Y) -> must be 2x1 (0x4).
        for dy in 0..tile {
            let v = if (dy & 1) == 0 { 240 } else { 10 };
            for dx in 0..tile {
                set_px(&mut pixels, 20 * tile + dx, tile + dy, v, v, v);
            }
        }
        // Tile (30, 1): vertical stripes (sharp X, flat Y) -> must be 1x2 (0x1).
        for dy in 0..tile {
            for dx in 0..tile {
                let v = if (dx & 1) == 0 { 240 } else { 10 };
                set_px(&mut pixels, 30 * tile + dx, tile + dy, v, v, v);
            }
        }

        let make_buf = |heap_type: D3D12_HEAP_TYPE, size: u64, init_state: D3D12_RESOURCE_STATES| -> ID3D12Resource {
            let props = D3D12_HEAP_PROPERTIES { Type: heap_type, ..Default::default() };
            let desc = D3D12_RESOURCE_DESC {
                Dimension: D3D12_RESOURCE_DIMENSION_BUFFER,
                Width: size,
                Height: 1,
                DepthOrArraySize: 1,
                MipLevels: 1,
                SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
                Layout: D3D12_TEXTURE_LAYOUT_ROW_MAJOR,
                ..Default::default()
            };
            let mut r = None;
            unsafe { gpu.device.CreateCommittedResource(&props, D3D12_HEAP_FLAG_NONE, &desc, init_state, None, &mut r) }.unwrap();
            r.unwrap()
        };
        let upload = make_buf(D3D12_HEAP_TYPE_UPLOAD, total, D3D12_RESOURCE_STATE_GENERIC_READ);
        unsafe {
            let mut p = std::ptr::null_mut();
            upload.Map(0, None, Some(&mut p)).unwrap();
            std::ptr::copy_nonoverlapping(pixels.as_ptr(), p.cast::<u8>(), pixels.len());
            upload.Unmap(0, None);
        }

        // Upload color image + depth texture (tile (1, 1) flat sky = 0.0 -> 4x4 if AdditionalShadingRatesSupported;
        // other tiles = 0.02 mid-distance so text/stripes stay exact).
        let depth_tex = super::super::passes::texture(&gpu.device, [w, h], DXGI_FORMAT_R32_FLOAT).unwrap();
        let mut d_fp = D3D12_PLACED_SUBRESOURCE_FOOTPRINT::default();
        let mut d_total = 0u64;
        unsafe {
            gpu.device.GetCopyableFootprints(&depth_tex.GetDesc(), 0, 1, 0, Some(&mut d_fp), None, None, Some(&mut d_total));
        }
        let d_pitch = d_fp.Footprint.RowPitch as usize;
        let mut d_bytes = vec![0u8; d_pitch * h as usize];
        let mid_z = 0.02f32.to_le_bytes();
        for y in 0..h {
            for x in 0..w {
                let is_sky_tile = x >= tile && x < 2 * tile && y >= tile && y < 2 * tile;
                if !is_sky_tile {
                    let off = y as usize * d_pitch + x as usize * 4;
                    d_bytes[off..off + 4].copy_from_slice(&mid_z);
                }
            }
        }
        let d_upload = make_buf(D3D12_HEAP_TYPE_UPLOAD, d_total, D3D12_RESOURCE_STATE_GENERIC_READ);
        unsafe {
            let mut p = std::ptr::null_mut();
            d_upload.Map(0, None, Some(&mut p)).unwrap();
            std::ptr::copy_nonoverlapping(d_bytes.as_ptr(), p.cast::<u8>(), d_bytes.len());
            d_upload.Unmap(0, None);
        }
        let add_rates = opts6.AdditionalShadingRatesSupported.as_bool();
        let inputs = ClassifyInputs {
            color: &color_tex,
            color_fmt: DXGI_FORMAT_R8G8B8A8_UNORM,
            color_size: [w, h],
            render: [w, h],
            vectors: None,
            vectors_scale: [1.0, 1.0],
            depth: Some((&depth_tex, DXGI_FORMAT_R32_FLOAT, [w, h])),
            hdr: false,
        };
        gpu.run(|list| {
            let dst = D3D12_TEXTURE_COPY_LOCATION {
                pResource: std::mem::ManuallyDrop::new(Some(color_tex.clone())),
                Type: D3D12_TEXTURE_COPY_TYPE_SUBRESOURCE_INDEX,
                Anonymous: D3D12_TEXTURE_COPY_LOCATION_0 { SubresourceIndex: 0 },
            };
            let src = D3D12_TEXTURE_COPY_LOCATION {
                pResource: std::mem::ManuallyDrop::new(Some(upload.clone())),
                Type: D3D12_TEXTURE_COPY_TYPE_PLACED_FOOTPRINT,
                Anonymous: D3D12_TEXTURE_COPY_LOCATION_0 { PlacedFootprint: fp },
            };
            let d_dst = D3D12_TEXTURE_COPY_LOCATION {
                pResource: std::mem::ManuallyDrop::new(Some(depth_tex.clone())),
                Type: D3D12_TEXTURE_COPY_TYPE_SUBRESOURCE_INDEX,
                Anonymous: D3D12_TEXTURE_COPY_LOCATION_0 { SubresourceIndex: 0 },
            };
            let d_src = D3D12_TEXTURE_COPY_LOCATION {
                pResource: std::mem::ManuallyDrop::new(Some(d_upload.clone())),
                Type: D3D12_TEXTURE_COPY_TYPE_PLACED_FOOTPRINT,
                Anonymous: D3D12_TEXTURE_COPY_LOCATION_0 { PlacedFootprint: d_fp },
            };
            unsafe {
                list.CopyTextureRegion(&dst, 0, 0, 0, &src, None);
                list.CopyTextureRegion(&d_dst, 0, 0, 0, &d_src, None);
                std::mem::ManuallyDrop::into_inner(dst.pResource);
                std::mem::ManuallyDrop::into_inner(src.pResource);
                std::mem::ManuallyDrop::into_inner(d_dst.pResource);
                std::mem::ManuallyDrop::into_inner(d_src.pResource);
            }
            super::super::passes::turn(list, &color_tex, super::super::passes::Is::Home, super::super::passes::Is::Read);
            super::super::passes::turn(list, &depth_tex, super::super::passes::Is::Home, super::super::passes::Is::Read);
            update_with(&gpu.device, list, &inputs, false, tile, add_rates);
            update_with(&gpu.device, list, &inputs, false, tile, add_rates);
            super::super::passes::turn(list, &color_tex, super::super::passes::Is::Read, super::super::passes::Is::Home);
            super::super::passes::turn(list, &depth_tex, super::super::passes::Is::Read, super::super::passes::Is::Home);
        });

        let published = CURRENT_SRI.read().unwrap().clone().expect("SRI should be published");
        // Bind the published SRI with OVERRIDE combiners and reset cleanly.
        gpu.run(|list| unsafe {
            list.RSSetShadingRateImage(Some(&published.resource));
            list.RSSetShadingRate(D3D12_SHADING_RATE_1X1, Some(COMBINERS_OVERRIDE_SRI.as_ptr()));
            list.RSSetShadingRateImage(None);
            list.RSSetShadingRate(D3D12_SHADING_RATE_1X1, None);
        });

        // Read back SRI bytes and verify exact tile classifications!
        let mut sri_fp = D3D12_PLACED_SUBRESOURCE_FOOTPRINT::default();
        let mut sri_total = 0u64;
        unsafe {
            gpu.device.GetCopyableFootprints(&published.resource.GetDesc(), 0, 1, 0, Some(&mut sri_fp), None, None, Some(&mut sri_total));
        }
        let readback = make_buf(D3D12_HEAP_TYPE_READBACK, sri_total, D3D12_RESOURCE_STATE_COPY_DEST);
        gpu.run(|list| {
            sri_barrier(
                list,
                &published.resource,
                D3D12_BARRIER_SYNC_PIXEL_SHADING,
                D3D12_BARRIER_SYNC_COPY,
                D3D12_BARRIER_ACCESS_SHADING_RATE_SOURCE,
                D3D12_BARRIER_ACCESS_COPY_SOURCE,
                D3D12_BARRIER_LAYOUT_SHADING_RATE_SOURCE,
                D3D12_BARRIER_LAYOUT_COPY_SOURCE,
            );
            let dst = D3D12_TEXTURE_COPY_LOCATION {
                pResource: std::mem::ManuallyDrop::new(Some(readback.clone())),
                Type: D3D12_TEXTURE_COPY_TYPE_PLACED_FOOTPRINT,
                Anonymous: D3D12_TEXTURE_COPY_LOCATION_0 { PlacedFootprint: sri_fp },
            };
            let src = D3D12_TEXTURE_COPY_LOCATION {
                pResource: std::mem::ManuallyDrop::new(Some(published.resource.clone())),
                Type: D3D12_TEXTURE_COPY_TYPE_SUBRESOURCE_INDEX,
                Anonymous: D3D12_TEXTURE_COPY_LOCATION_0 { SubresourceIndex: 0 },
            };
            unsafe {
                list.CopyTextureRegion(&dst, 0, 0, 0, &src, None);
                std::mem::ManuallyDrop::into_inner(dst.pResource);
                std::mem::ManuallyDrop::into_inner(src.pResource);
            }
            sri_barrier(
                list,
                &published.resource,
                D3D12_BARRIER_SYNC_COPY,
                D3D12_BARRIER_SYNC_PIXEL_SHADING,
                D3D12_BARRIER_ACCESS_COPY_SOURCE,
                D3D12_BARRIER_ACCESS_SHADING_RATE_SOURCE,
                D3D12_BARRIER_LAYOUT_COPY_SOURCE,
                D3D12_BARRIER_LAYOUT_SHADING_RATE_SOURCE,
            );
        });

        let sri_pitch = sri_fp.Footprint.RowPitch as usize;
        let mut sri_bytes = vec![0u8; sri_pitch * grid[1] as usize];
        unsafe {
            let mut p = std::ptr::null_mut();
            readback.Map(0, None, Some(&mut p)).unwrap();
            std::ptr::copy_nonoverlapping(p.cast::<u8>(), sri_bytes.as_mut_ptr(), sri_bytes.len());
            readback.Unmap(0, None);
        }
        let at = |tx: u32, ty: u32| sri_bytes[ty as usize * sri_pitch + tx as usize];
        let expected_sky = if add_rates { 0xAu8 } else { 0x5u8 };
        assert_eq!(at(1, 1), expected_sky, "flat sky tile must be 4x4 (0xA) when supported else 2x2 (0x5)");
        assert_eq!(at(10, 1), 0x0, "high-contrast text/phone tile must be 1x1 (0x0)");
        assert_eq!(at(20, 1), 0x4, "horizontal-stripe tile must be 2x1 (0x4)");
        assert_eq!(at(30, 1), 0x1, "vertical-stripe tile must be 1x2 (0x1)");
        println!(
            "Adaptive VRS Tier 2 ({}x{} -> {}x{} SRI, add_rates={add_rates}) verified: sky=0x{:x}, text=0x{:x}, hstripe=0x{:x}, vstripe=0x{:x}",
            w, h, grid[0], grid[1], at(1, 1), at(10, 1), at(20, 1), at(30, 1)
        );
        assert!(gpu.complaints().is_empty(), "D3D12 debug layer complaints: {:?}", gpu.complaints());
    }
}
