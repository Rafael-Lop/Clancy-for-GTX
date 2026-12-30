//! What Windows has moved out of the card's memory (`docs/PC_RENDER.md`, "What Windows moved out comes back").
//!
//! For a moment the programs of a PC want more of the card than it has: Windows puts some of it into ordinary memory, where the card reads it over the
//! bus, and leaves it there when there is room again. Its answer to a program that asks how much it has (DXGI's) counts that as if it still lay on the card.
//! The counters Task Manager reads know better: the PC's memory that this process has in use for the card grows by it.
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};
use std::sync::{Mutex, Once, OnceLock};
use std::time::{Duration, Instant};

use windows::Win32::Foundation::LUID;
use windows::Win32::Graphics::Direct3D12::{ID3D12Device, ID3D12Pageable};
use windows_sys::Win32::System::Performance::*;

use super::card;

/// How often the counters are read.
const EVERY: Duration = Duration::from_secs(3);

/// Less than this is not spoken of: the two answers it is the difference of are not from the same moment.
pub(crate) const WORTH_A_WORD: u64 = 64 << 20;
/// Still outside the card after file textures moved: reclaim active render targets and ray heaps.
pub(super) const RECLAIM_OUTSIDE: u64 = 128 << 20;
/// Outside threshold that triggers a hot-resource residency reclaim even when VRAM is at/over budget
/// (e.g. 4/6/8 GB cards where WDDM demoted hot render targets during a spike and never promotes them back).
pub(super) const RECLAIM_FORCED_OUTSIDE: u64 = 256 << 20;
/// Room required under the card's budget to reclaim demoted allocations on the normal path.
pub(super) const RECLAIM_ROOM: u64 = 128 << 20;
/// Minimum interval between reclaim passes on Standard (8 GB+) GPUs.
const RECLAIM_COOLDOWN: Duration = Duration::from_secs(60);
/// Fast rescue cooldown on 4/6 GB GPUs when eviction spikes (+128 MiB) or after loading a save.
const RECLAIM_FAST_COOLDOWN: Duration = Duration::from_secs(8);
/// Cooldown when frame time degrades severely (>= 82 ms) with significant VRAM evicted on 4/6 GB GPUs.
const RECLAIM_SEVERE_COOLDOWN: Duration = Duration::from_secs(30);
/// Steady-state cooldown on 4/6 GB GPUs when eviction is flat and frame times are healthy (avoids 60s hitches).
const RECLAIM_STEADY_COOLDOWN: Duration = Duration::from_secs(180);
/// Brief retry backoff when `with_idle()` bailed out (e.g. pending async-compute wait).
const RECLAIM_RETRY_BACKOFF: Duration = Duration::from_millis(500);
/// Eviction jump above the last successful reclaim that triggers an immediate fast rescue.
const RECLAIM_SPIKE_DELTA: u64 = 128 << 20;
/// Pageables evicted and made resident together per batch.
const RECLAIM_CHUNK: usize = 16;

#[derive(Default)]
struct ReclaimState {
    last_ok: Option<Instant>,
    last_outside: u64,
    last_skip: Option<Instant>,
}

static BYTES: AtomicU64 = AtomicU64::new(0);
static RECLAIM_WANTED: AtomicBool = AtomicBool::new(false);
static LAST_RECLAIM: Mutex<ReclaimState> = Mutex::new(ReclaimState { last_ok: None, last_outside: 0, last_skip: None });

/// Bytes of ours that count as the card's and lie outside, when that was looked at last.
pub(crate) fn bytes() -> u64 {
    BYTES.load(Relaxed)
}

/// `CLANCY_CARD_RECLAIM=0`: never evict and re-make-resident active render targets/ray heaps.
pub(super) fn reclaim_on() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| !std::env::var("CLANCY_CARD_RECLAIM").is_ok_and(|v| matches!(v.trim(), "0" | "off")))
}

/// Schedules a one-shot residency reclaim at the next frame boundary (e.g. after save load / world re-entry).
pub(super) fn ask_reclaim() {
    if reclaim_on() {
        RECLAIM_WANTED.store(true, Relaxed);
    }
}

/// Pure policy decision for whether a residency reclaim should be attempted now.
/// Does NOT stamp cooldown; the caller records success via [`note_reclaim_done`] or bailout via [`note_reclaim_skipped`].
fn should_reclaim_policy(
    tier: card::VramTier,
    outside: u64,
    used: u64,
    room: u64,
    frame_ms: f32,
    in_world: bool,
    requested: bool,
    state: &ReclaimState,
    now: Instant,
) -> bool {
    if state.last_skip.is_some_and(|t| now.saturating_duration_since(t) < RECLAIM_RETRY_BACKOFF) {
        return false;
    }
    let has_headroom = used + RECLAIM_ROOM <= room;
    if matches!(tier, card::VramTier::Standard) {
        let should = (requested && outside >= RECLAIM_OUTSIDE && has_headroom)
            || (outside >= RECLAIM_OUTSIDE && has_headroom)
            || outside >= RECLAIM_FORCED_OUTSIDE;
        return should && state.last_ok.is_none_or(|t| now.saturating_duration_since(t) >= RECLAIM_COOLDOWN);
    }
    // Never waste a reclaim pass (or burn its cooldown) on a loading screen where the new world's RTs aren't hot yet.
    if !in_world {
        return false;
    }
    let forced_outside = match tier {
        card::VramTier::Small4Gb => 192 << 20,
        card::VramTier::Medium6Gb | card::VramTier::Standard => RECLAIM_FORCED_OUTSIDE,
    };
    let significant = outside >= forced_outside || (outside >= RECLAIM_OUTSIDE && has_headroom);
    if !significant {
        return false;
    }
    let Some(last_ok) = state.last_ok else {
        return true;
    };
    let elapsed = now.saturating_duration_since(last_ok);
    // 1. Acute eviction spike (+128 MiB above previous reclaim) or explicit post-load world re-entry request.
    if (requested || outside >= state.last_outside.saturating_add(RECLAIM_SPIKE_DELTA)) && elapsed >= RECLAIM_FAST_COOLDOWN {
        return true;
    }
    // 2. Severe PCIe-eviction thrash (frame time >= 82 ms with significant VRAM outside): rescue promptly.
    if frame_ms >= 82.0 && elapsed >= RECLAIM_SEVERE_COOLDOWN {
        return true;
    }
    // 3. Steady-state maintenance: avoid minute-by-minute 100ms hitches when VRAM pressure is flat & smooth.
    if elapsed >= RECLAIM_STEADY_COOLDOWN && (outside > state.last_outside.saturating_add(32 << 20) || frame_ms >= 58.0) {
        return true;
    }
    false
}

/// Checks whether a residency reclaim should be attempted at this frame boundary.
/// Only consumes a pending `ask_reclaim()` once the reclaim actually succeeds via [`note_reclaim_done`].
pub(super) fn should_reclaim(outside: u64, used: u64, room: u64, frame_ms: f32, in_world: bool) -> bool {
    if !reclaim_on() {
        return false;
    }
    let requested = RECLAIM_WANTED.load(Relaxed);
    let state = LAST_RECLAIM.lock().unwrap_or_else(|e| e.into_inner());
    should_reclaim_policy(card::tier(), outside, used, room, frame_ms, in_world, requested, &state, Instant::now())
}

/// Records a completed residency reclaim so cooldown and eviction-spike baseline update only on success.
pub(super) fn note_reclaim_done(outside: u64) {
    RECLAIM_WANTED.store(false, Relaxed);
    let mut state = LAST_RECLAIM.lock().unwrap_or_else(|e| e.into_inner());
    state.last_ok = Some(Instant::now());
    state.last_outside = outside;
    state.last_skip = None;
}

/// Records a skipped/bailed reclaim attempt (e.g. async-compute cross-queue wait in flight) without
/// burning the main cooldown so the rescue retries cleanly a fraction of a second later.
pub(super) fn note_reclaim_skipped() {
    let mut state = LAST_RECLAIM.lock().unwrap_or_else(|e| e.into_inner());
    state.last_skip = Some(Instant::now());
}

/// Evicts and immediately makes resident `items` (active per-frame hot RTs) in small batches while the GPU
/// is idle, prompting WDDM to promote demoted allocations back into local VRAM.
/// Applies 3-tier WDDM residency priorities: `cold` -> LOW, `normal` -> NORMAL, `items` -> HIGH, so only
/// genuinely active per-frame render targets compete for top GDDR6 residency.
/// Returns `(reclaimed_count, reclaimed_bytes)`.
pub(super) fn reclaim_pageables(
    device: &ID3D12Device,
    items: &[(ID3D12Pageable, u64)],
    normal: &[ID3D12Pageable],
    cold: &[ID3D12Pageable],
) -> (usize, u64) {
    use windows::Win32::Graphics::Direct3D12::{
        D3D12_RESIDENCY_PRIORITY_HIGH, D3D12_RESIDENCY_PRIORITY_LOW, D3D12_RESIDENCY_PRIORITY_NORMAL, ID3D12Device1,
    };
    use windows::core::Interface;
    if let Ok(dev1) = device.cast::<ID3D12Device1>() {
        if !cold.is_empty() {
            let list: Vec<Option<ID3D12Pageable>> = cold.iter().map(|p| Some(p.clone())).collect();
            let prios = vec![D3D12_RESIDENCY_PRIORITY_LOW; list.len()];
            // SAFETY: live pageables; both slices live for the call.
            let _ = unsafe { dev1.SetResidencyPriority(list.len() as u32, list.as_ptr(), prios.as_ptr()) };
        }
        if !normal.is_empty() {
            let list: Vec<Option<ID3D12Pageable>> = normal.iter().map(|p| Some(p.clone())).collect();
            let prios = vec![D3D12_RESIDENCY_PRIORITY_NORMAL; list.len()];
            // SAFETY: live pageables; both slices live for the call.
            let _ = unsafe { dev1.SetResidencyPriority(list.len() as u32, list.as_ptr(), prios.as_ptr()) };
        }
        if !items.is_empty() {
            let list: Vec<Option<ID3D12Pageable>> = items.iter().map(|(p, _)| Some(p.clone())).collect();
            let prios = vec![D3D12_RESIDENCY_PRIORITY_HIGH; list.len()];
            // SAFETY: live pageables; both slices live for the call.
            let _ = unsafe { dev1.SetResidencyPriority(list.len() as u32, list.as_ptr(), prios.as_ptr()) };
        }
    }
    let (mut count, mut bytes) = (0usize, 0u64);
    for chunk in items.chunks(RECLAIM_CHUNK) {
        let list: Vec<Option<ID3D12Pageable>> = chunk.iter().map(|(p, _)| Some(p.clone())).collect();
        // SAFETY: caller holds all queues idle; every pageable in `list` is live for the call.
        // Evict + MakeResident preserves contents and GPU VAs.
        if let Err(why) = unsafe { device.Evict(&list) } {
            tracing::warn!("PC renderer: residency reclaim Evict failed: {why}");
            break;
        }
        if let Err(why) = unsafe { device.MakeResident(&list) } {
            tracing::warn!("PC renderer: residency reclaim MakeResident failed: {why}");
            // Retry individually so nothing stays evicted if a single item cannot fit.
            for item in &list {
                let _ = unsafe { device.MakeResident(std::slice::from_ref(item)) };
            }
            break;
        }
        count += chunk.len();
        bytes += chunk.iter().map(|(_, b)| *b).sum::<u64>();
    }
    (count, bytes)
}

/// Looks at it from now on, on a thread of its own: Windows takes its time with its counters. (Wine and unified-memory cards have none to move back.)
pub(super) fn begin(card: LUID) {
    static BEGUN: Once = Once::new();
    BEGUN.call_once(|| {
        if !crate::panels::on_wine() && !card::is_uma() {
            let _ = std::thread::Builder::new().name("pc-strayed".into()).spawn(move || watch(card));
        }
    });
}

fn watch(luid: LUID) {
    let (mut counter, mut state) = (None, State::default());
    loop {
        std::thread::sleep(EVERY);
        // (By now there is a card.)
        if card::is_uma() {
            tracing::info!("PC renderer: the card shares the PC's memory: nothing counts as moved out of it");
            return;
        }
        // (There is no counter until the card has given this process something.)
        if counter.is_none() {
            counter = Counter::of(luid);
        }
        // Sample DXGI first so monotonic growth during loading leaves `dedicated >= used` instead of inflating `used - dedicated`.
        let Some([[raw_room, used], [non_local_room, beside]]) = card::groups() else { continue };
        let Some((shared, dedicated)) = counter.as_ref().and_then(Counter::read) else { continue };
        let room = super::limit::of(raw_room);
        let short = card::was_short() || room == 0 || card::short();
        let seen = sample(
            Sample { used, dedicated, shared, beside, non_local_room, uma: false, short },
            &mut state,
        );
        BYTES.store(seen, Relaxed);
    }
}

#[derive(Clone, Copy, Debug, Default)]
struct State {
    was_short: bool,
    usual_shared: Option<u64>,
}

#[derive(Clone, Copy, Debug)]
struct Sample {
    used: u64,
    dedicated: Option<u64>,
    shared: u64,
    beside: u64,
    non_local_room: u64,
    uma: bool,
    short: bool,
}

/// A real local-to-system demotion appears simultaneously as a deficit of `Dedicated Usage` below DXGI's `LOCAL` usage and as an excess of
/// `Shared Usage` above DXGI's `NON_LOCAL` usage plus the process's non-DXGI shared baseline. While no local deficit of [`WORTH_A_WORD`] exists,
/// any change in `shared - beside` (startup upscaler/driver buffers or later FSR/Frame Generation mode switches) updates that baseline.
/// Ported from Tequila PR #352 (MagdalenaBaie, GPL-3.0-or-later).
fn sample(s: Sample, state: &mut State) -> u64 {
    if card::shares_memory_of(s.uma, Some([[0, s.used], [s.non_local_room, s.beside]])) {
        return 0;
    }
    let Some(dedicated) = s.dedicated else {
        let mut fallback = (state.was_short, state.usual_shared);
        let bytes = outside(s.shared, s.beside, s.short, &mut fallback);
        (state.was_short, state.usual_shared) = fallback;
        return bytes;
    };
    let more = s.shared.saturating_sub(s.beside);
    state.was_short |= s.short;
    let local_deficit = s.used.saturating_sub(dedicated);
    if local_deficit < WORTH_A_WORD {
        state.usual_shared = Some(more);
        return 0;
    }
    let least = match state.usual_shared {
        Some(u) => u.min(more),
        None => more.saturating_sub(local_deficit),
    };
    state.usual_shared = Some(least);
    local_deficit.min(more - least)
}

/// Fallback when only `Shared Usage` is available: before the card's memory was ever short, nothing of ours was put away for want of room, so what
/// grows in `shared` while the game, FSR and the driver start is what is usually there. Once memory has been short, only a lower figure updates that
/// baseline, and anything above it counts as moved out by Windows.
fn outside(shared: u64, beside: u64, short: bool, state: &mut (bool, Option<u64>)) -> u64 {
    let more = shared.saturating_sub(beside);
    state.0 |= short;
    if !state.0 {
        state.1 = Some(more);
        return 0;
    }
    let least = state.1.map_or(more, |u| u.min(more));
    state.1 = Some(least);
    more - least
}

/// `\GPU Process Memory(..)\Shared Usage` and `Dedicated Usage` of this process, sampled in one query. Its query is closed with it.
struct Counter {
    query: PDH_HQUERY,
    shared: PDH_HCOUNTER,
    dedicated: Option<PDH_HCOUNTER>,
}

impl Counter {
    fn of(card: LUID) -> Option<Counter> {
        let prefix = format!(
            "\\GPU Process Memory(pid_{}_luid_0x{:08X}_0x{:08X}_phys_0)\\",
            std::process::id(),
            card.HighPart,
            card.LowPart
        );
        let wide = |name: &str| format!("{prefix}{name}\0").encode_utf16().collect::<Vec<u16>>();
        let shared_path = wide("Shared Usage");
        let dedicated_path = wide("Dedicated Usage");
        let mut it = Counter { query: std::ptr::null_mut(), shared: std::ptr::null_mut(), dedicated: None };
        // SAFETY: room for the handles, and null-terminated UTF-16 counter paths.
        unsafe {
            if PdhOpenQueryW(std::ptr::null(), 0, &mut it.query) != 0 {
                return None;
            }
            (PdhAddEnglishCounterW(it.query, shared_path.as_ptr(), 0, &mut it.shared) == 0).then_some(())?;
            let mut dedicated = std::ptr::null_mut();
            if PdhAddEnglishCounterW(it.query, dedicated_path.as_ptr(), 0, &mut dedicated) == 0 {
                it.dedicated = Some(dedicated);
            }
        }
        it.read().map(|_| it)
    }

    fn read(&self) -> Option<(u64, Option<u64>)> {
        let value_of = |counter: PDH_HCOUNTER| -> Option<u64> {
            let mut value = PDH_FMT_COUNTERVALUE::default();
            // SAFETY: a counter of `self.query` after `PdhCollectQueryData`, asked for as a 64-bit integer.
            unsafe {
                let good = PdhGetFormattedCounterValue(counter, PDH_FMT_LARGE, std::ptr::null_mut(), &mut value) == 0
                    && value.CStatus <= 1;
                good.then(|| value.Anonymous.largeValue.max(0) as u64)
            }
        };
        // SAFETY: `self.query` is open and read exclusively by its owner.
        if unsafe { PdhCollectQueryData(self.query) } != 0 {
            return None;
        }
        let shared = value_of(self.shared)?;
        let dedicated = self.dedicated.and_then(value_of);
        Some((shared, dedicated))
    }
}

impl Drop for Counter {
    fn drop(&mut self) {
        if !self.query.is_null() {
            // SAFETY: opened above, and nobody has it any more.
            unsafe { PdhCloseQuery(self.query) };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::testgpu::Gpu;
    use super::*;

    const MIB: u64 = 1 << 20;

    #[test]
    fn what_is_always_there_does_not_count() {
        let mut state = (false, None);
        let seen = [(1748, 1720), (1717, 1689), (2607, 1745), (1773, 1745)].map(|(shared, beside)| outside(shared, beside, true, &mut state));
        assert_eq!(seen, [0, 0, 834, 0]);
    }

    #[test]
    fn what_grows_before_memory_was_ever_short_is_part_of_what_is_usually_there() {
        let mut state = (false, None);
        assert_eq!(outside(1538, 1510, false, &mut state), 0);
        assert_eq!(outside(2414, 1583, false, &mut state), 0);
        assert_eq!(outside(2617, 1786, true, &mut state), 0);
        assert_eq!(outside(2917, 1786, true, &mut state), 300);
        assert_eq!(outside(2617, 1786, false, &mut state), 0);
        assert_eq!(outside(1814, 1786, false, &mut state), 0);
        assert_eq!(outside(2014, 1786, true, &mut state), 200);
    }

    #[test]
    fn dedicated_usage_catches_never_short_eviction_and_ignores_post_short_shared_growth() {
        let mut state = State::default();
        let discrete = |used_mb, ded_mb: Option<u64>, shared_mb, beside_mb, short| Sample {
            used: used_mb * MIB,
            dedicated: ded_mb.map(|d| d * MIB),
            shared: shared_mb * MIB,
            beside: beside_mb * MIB,
            non_local_room: 16_384 * MIB,
            uma: false,
            short,
        };
        assert_eq!(sample(discrete(1981, Some(2010), 1538, 1510, false), &mut state), 0);
        assert_eq!(sample(discrete(2450, Some(2450), 2414, 1583, false), &mut state), 0);
        assert_eq!(sample(discrete(8000, Some(7616), 2798, 1583, false), &mut state), 384 * MIB);
        assert_eq!(sample(discrete(8000, Some(8000), 2414, 1583, false), &mut state), 0);
        assert_eq!(sample(discrete(6500, Some(6500), 2414, 1583, true), &mut state), 0);
        assert_eq!(sample(discrete(6650, Some(6660), 2664, 1583, false), &mut state), 0);
        assert_eq!(sample(discrete(6850, Some(6650), 2864, 1583, true), &mut state), 200 * MIB);
        assert_eq!(sample(discrete(6850, Some(6850), 2664, 1583, false), &mut state), 0);
        assert_eq!(sample(discrete(6978, Some(6850), 2664, 1583, false), &mut state), 0);
        let mut fallback = State::default();
        assert_eq!(sample(discrete(2000, None, 2414, 1583, false), &mut fallback), 0);
        assert_eq!(sample(discrete(6800, None, 2714, 1583, true), &mut fallback), 300 * MIB);
    }

    #[test]
    fn bios_carveout_uma_adapters_never_report_shared_overflow_as_evicted() {
        let mut state = State::default();
        let carveout_no_nonlocal = Sample {
            used: 5120 * MIB,
            dedicated: Some(2048 * MIB),
            shared: 3072 * MIB,
            beside: 0,
            non_local_room: 0,
            uma: false,
            short: true,
        };
        assert_eq!(sample(carveout_no_nonlocal, &mut state), 0);
        let explicit_uma = Sample { non_local_room: 8192 * MIB, uma: true, ..carveout_no_nonlocal };
        assert_eq!(sample(explicit_uma, &mut state), 0);
    }

    #[test]
    fn windows_knows_what_this_process_has() {
        let Some(gpu) = Gpu::get() else { return };
        // SAFETY: a plain question.
        let luid = unsafe { gpu.device.GetAdapterLuid() };
        let counter = Counter::of(luid).expect("the counter of this process");
        let (shared, dedicated) = counter.read().expect("its value");
        println!(
            "{} MiB of the PC's memory for the card, {:?} MiB on the card itself",
            shared >> 20,
            dedicated.map(|d| d >> 20)
        );
    }

    #[test]
    fn evict_and_make_resident_keeps_contents_and_address() {
        use windows::Win32::Graphics::Direct3D12::*;
        use windows::core::Interface;
        let Some(gpu) = Gpu::get() else { return };
        let props = D3D12_HEAP_PROPERTIES { Type: D3D12_HEAP_TYPE_DEFAULT, ..Default::default() };
        let desc = D3D12_RESOURCE_DESC {
            Dimension: D3D12_RESOURCE_DIMENSION_BUFFER,
            Width: 65536,
            Height: 1,
            DepthOrArraySize: 1,
            MipLevels: 1,
            SampleDesc: windows::Win32::Graphics::Dxgi::Common::DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
            Layout: D3D12_TEXTURE_LAYOUT_ROW_MAJOR,
            ..Default::default()
        };
        let mut res: Option<ID3D12Resource> = None;
        unsafe { gpu.device.CreateCommittedResource(&props, D3D12_HEAP_FLAG_NONE, &desc, D3D12_RESOURCE_STATE_COMMON, None, &mut res) }.unwrap();
        let res = res.unwrap();
        let va_before = unsafe { res.GetGPUVirtualAddress() };
        let pageable: ID3D12Pageable = res.cast().unwrap();
        let (n, b) = reclaim_pageables(&gpu.device, &[(pageable, 65536)], &[], &[]);
        assert_eq!((n, b), (1, 65536));
        assert_eq!(unsafe { res.GetGPUVirtualAddress() }, va_before);
        assert_eq!(gpu.complaints(), Vec::<String>::new());
    }

    #[test]
    fn small4gb_reclaim_policy_avoids_60s_hitches_and_rescues_save_load_spikes() {
        let t0 = Instant::now();
        let mut st = ReclaimState::default();
        // Loading screen (`in_world = false`): never burn reclaim on loading screen!
        assert!(!should_reclaim_policy(card::VramTier::Small4Gb, 400 * MIB, 4200 * MIB, 3100 * MIB, 33.0, false, false, &st, t0));
        // First time in world with 400 MiB outside: fires immediately.
        assert!(should_reclaim_policy(card::VramTier::Small4Gb, 400 * MIB, 4200 * MIB, 3100 * MIB, 50.0, true, false, &st, t0));
        st.last_ok = Some(t0);
        st.last_outside = 400 * MIB;
        // 60 seconds later, steady city gameplay (70ms, flat 420 MiB outside): MUST NOT hitch every 60s!
        assert!(!should_reclaim_policy(card::VramTier::Small4Gb, 420 * MIB, 4400 * MIB, 3100 * MIB, 70.0, true, false, &st, t0 + Duration::from_secs(60)));
        // Save-load eviction spike (+300 MiB -> 700 MiB) just 10s later: fast rescue fires!
        assert!(should_reclaim_policy(card::VramTier::Small4Gb, 700 * MIB, 4800 * MIB, 3100 * MIB, 90.0, true, false, &st, t0 + Duration::from_secs(10)));
        // Explicit post-load world re-entry request 10s later: fast rescue fires!
        assert!(should_reclaim_policy(card::VramTier::Small4Gb, 420 * MIB, 4400 * MIB, 3100 * MIB, 60.0, true, true, &st, t0 + Duration::from_secs(10)));
        // Severe PCIe eviction thrash (90ms) with flat eviction: rescues at 30s.
        assert!(should_reclaim_policy(card::VramTier::Small4Gb, 450 * MIB, 4500 * MIB, 3100 * MIB, 90.0, true, false, &st, t0 + Duration::from_secs(30)));
        // Brief skip backoff suppresses tight spinning for 500ms, then allows retry.
        st.last_skip = Some(t0 + Duration::from_secs(10));
        assert!(!should_reclaim_policy(card::VramTier::Small4Gb, 700 * MIB, 4800 * MIB, 3100 * MIB, 90.0, true, true, &st, t0 + Duration::from_secs(10) + Duration::from_millis(200)));
        assert!(should_reclaim_policy(card::VramTier::Small4Gb, 700 * MIB, 4800 * MIB, 3100 * MIB, 90.0, true, true, &st, t0 + Duration::from_secs(11)));
    }
}
