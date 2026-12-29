//! Hardware Variable Rate Shading (VRS Tier 1/2) for Turing+ GPUs (`GTX 1650 SUPER` / `GTX 1660`).
//!
//! Applies coarse per-draw shading rates (`2x1` or `2x2`) ONLY on main 3D deferred G-buffer passes
//! (3+ colour render targets + depth buffer, single-sample, >= 640x360, full quad mask).
//! UI, HUD, text, menus, shadow maps, depth prepass, reflections, mirrors, and post-processing
//! always stay at full `1x1` native shading rate.
//!
//! Controlled via `CLANCY_GTX_VRS`:
//! - `off` / `0`: disabled (`1x1` everywhere)
//! - `balanced` / `1` / `2x1`: `2x1` on 3+ MRT G-buffer draws (default on 4 GB GPUs with VRS >= Tier 1)
//! - `performance` / `2` / `2x2`: `2x2` on 3+ MRT G-buffer draws (ideal for 1080p on 4 GB / 6 GB GTX)
//! - `auto` / unset: `balanced` on 4 GB GPUs with VRS >= Tier 1, `off` on 6 GB+ GPUs.
use std::sync::OnceLock;

use windows::Win32::Graphics::Direct3D12::*;

use super::card::{self, VramTier};
use super::layouts::Bound;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum VrsMode {
    Off,
    Balanced,
    Performance,
}

impl VrsMode {
    pub(super) fn label(self) -> &'static str {
        match self {
            VrsMode::Off => "off",
            VrsMode::Balanced => "2x1",
            VrsMode::Performance => "2x2",
        }
    }

    fn parse(raw: Option<&str>, tier: VramTier, hw_tier: i32) -> VrsMode {
        if hw_tier < D3D12_VARIABLE_SHADING_RATE_TIER_1.0 {
            return VrsMode::Off;
        }
        match raw.map(|s| s.trim().to_ascii_lowercase()).as_deref() {
            Some("0" | "off" | "false" | "no") => VrsMode::Off,
            Some("1" | "balanced" | "2x1") => VrsMode::Balanced,
            Some("2" | "performance" | "perf" | "2x2") => VrsMode::Performance,
            _ => match tier {
                VramTier::Small4Gb => VrsMode::Balanced,
                VramTier::Medium6Gb | VramTier::Standard => VrsMode::Off,
            },
        }
    }
}

/// Resolved VRS mode for this session, logged once on first query.
pub(super) fn mode() -> VrsMode {
    static MODE: OnceLock<VrsMode> = OnceLock::new();
    *MODE.get_or_init(|| {
        let hw_tier = card::vrs_tier();
        let tier = card::tier();
        let raw = std::env::var("CLANCY_GTX_VRS").ok();
        let chosen = VrsMode::parse(raw.as_deref(), tier, hw_tier);
        if chosen != VrsMode::Off {
            tracing::info!(
                "PC renderer: [GTX-VRS] hardware Variable Rate Shading Tier {hw_tier} active ({}, G-buffer 3+ MRT only; CLANCY_GTX_VRS=off|balanced|performance)",
                chosen.label()
            );
        } else if hw_tier >= D3D12_VARIABLE_SHADING_RATE_TIER_1.0 && !matches!(tier, VramTier::Standard) {
            tracing::info!("PC renderer: [GTX-VRS] hardware VRS Tier {hw_tier} available but off (CLANCY_GTX_VRS=balanced|performance enables)");
        }
        chosen
    })
}

/// Shading rate for the currently bound render targets (`bound`) and quad mask (`quad`).
#[inline]
pub(super) fn rate_for(mode: VrsMode, bound: &[Bound], quad: u32) -> D3D12_SHADING_RATE {
    if mode == VrsMode::Off || quad != 0xf {
        return D3D12_SHADING_RATE_1X1;
    }
    let mut colours = 0u32;
    let mut has_depth = false;
    let mut min_w = u64::MAX;
    let mut min_h = u32::MAX;
    for b in bound {
        if b.tex.title.samples != 1 || b.tex.title.volume() {
            return D3D12_SHADING_RATE_1X1;
        }
        if b.tex.depth() {
            has_depth = true;
        } else {
            colours += 1;
            min_w = min_w.min(b.tex.title.width);
            min_h = min_h.min(b.tex.title.height);
        }
    }
    // Restrict strictly to main deferred scene G-buffer passes (3+ colour RTs + depth, >= 640x360).
    // UI/HUD/text/menus (1 RT), shadows/depth-only (0 colour RTs), post-process/FSR/sky (1-2 RTs) stay 1x1!
    if colours >= 3 && has_depth && min_w >= 640 && min_h >= 360 {
        match mode {
            VrsMode::Balanced => D3D12_SHADING_RATE_2X1,
            VrsMode::Performance => D3D12_SHADING_RATE_2X2,
            VrsMode::Off => D3D12_SHADING_RATE_1X1,
        }
    } else {
        D3D12_SHADING_RATE_1X1
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::render::testgpu::Gpu;

    #[test]
    fn vrs_mode_defaults_and_overrides_match_policy() {
        assert_eq!(VrsMode::parse(None, VramTier::Small4Gb, 2), VrsMode::Balanced);
        assert_eq!(VrsMode::parse(None, VramTier::Medium6Gb, 2), VrsMode::Off);
        assert_eq!(VrsMode::parse(None, VramTier::Standard, 2), VrsMode::Off);
        assert_eq!(VrsMode::parse(Some("performance"), VramTier::Medium6Gb, 2), VrsMode::Performance);
        assert_eq!(VrsMode::parse(Some("off"), VramTier::Small4Gb, 2), VrsMode::Off);
        assert_eq!(VrsMode::parse(Some("2x2"), VramTier::Small4Gb, 0), VrsMode::Off, "no VRS hardware");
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
        println!("GPU reports VRS Tier {}", opts6.VariableShadingRateTier.0);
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
}
