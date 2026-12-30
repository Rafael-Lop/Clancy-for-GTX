//! Keep space for the next allocation before Windows starts demoting local heaps.
//! Adapted from LarpSandwich Native's governor.rs (MochaMishu, GPL-3.0-or-later) via Tequila v1.0.0,
//! with 4 GB / 6 GB VRAM tier thresholds tuned for GTX 16-series cards.

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

use super::residency::{self, Local};
use super::{VramTier, tier_for};

const MIB: u64 = 1 << 20;
const EVERY: Duration = Duration::from_millis(50);
const RETRY: Duration = Duration::from_secs(30);
const CALM: Duration = Duration::from_millis(750);
const FRESH: Duration = Duration::from_millis(500);

fn unless_off(setting: Option<&str>) -> bool {
    !setting.is_some_and(|v| matches!(v.trim().to_ascii_lowercase().as_str(), "0" | "off" | "false" | "no"))
}

/// Per-VRAM-tier WDDM residency thresholds.
#[derive(Clone, Copy, Debug)]
struct Thresholds {
    reserve: u64,
    tight_exit_extra: u64,
    tight_demoted: u64,
    urgent_enter: u64,
    urgent_exit: u64,
}

fn thresholds(dedicated: u64) -> Thresholds {
    match tier_for(dedicated) {
        VramTier::Small4Gb => Thresholds {
            reserve: 320 * MIB,
            tight_exit_extra: 128 * MIB,
            tight_demoted: 16 * MIB,
            urgent_enter: 192 * MIB,
            urgent_exit: 352 * MIB,
        },
        VramTier::Medium6Gb => Thresholds {
            reserve: 512 * MIB,
            tight_exit_extra: 192 * MIB,
            tight_demoted: 12 * MIB,
            urgent_enter: 320 * MIB,
            urgent_exit: 576 * MIB,
        },
        VramTier::Standard => Thresholds {
            reserve: if (10..=13).contains(&(dedicated >> 30)) { 1536 * MIB } else { 960 * MIB },
            tight_exit_extra: 256 * MIB,
            tight_demoted: 8 * MIB,
            urgent_enter: 400 * MIB,
            urgent_exit: 750 * MIB,
        },
    }
}

#[derive(Clone, Copy, Debug)]
struct Look {
    local: Local,
    /// How much the process can occupy once its demoted heaps are back.
    ceiling: u64,
    limits: Thresholds,
    free: u64,
}

impl Look {
    fn of(dedicated: u64, [used, budget]: [u64; 2], local: Local) -> Option<Self> {
        if budget == 0 || local.all > dedicated {
            return None;
        }
        // A 32 MiB heap can fail to land locally before the last 5% is used.
        // Subtract only other residents. Our demotions are already in Requested.
        let others = local.all.checked_sub(local.resident())?;
        let fits = dedicated / 20 * 19;
        let ceiling = budget.min(fits.saturating_sub(others));
        let free = ceiling.saturating_sub(local.requested.max(used));
        Some(Self {
            local,
            ceiling,
            limits: thresholds(dedicated),
            free,
        })
    }

    fn target(self) -> u64 {
        self.ceiling.saturating_sub(self.limits.reserve)
    }
}

#[derive(Default)]
struct Rule {
    tight: bool,
    urgent: bool,
    calm: Option<Instant>,
}

impl Rule {
    fn step(&mut self, now: Instant, look: Look) {
        let l = look.limits;
        if look.free < l.reserve || look.local.demoted >= l.tight_demoted {
            self.tight = true;
            self.calm = None;
        } else if look.free < l.reserve + l.tight_exit_extra {
            self.calm = None;
        } else if self.tight && now.saturating_duration_since(*self.calm.get_or_insert(now)) >= CALM {
            self.tight = false;
            self.calm = None;
        }
        // Only the second stage also gives up idle buffer and ray heaps early.
        let least = if self.urgent { l.urgent_exit } else { l.urgent_enter };
        self.urgent = look.local.demoted >= 32 * MIB || look.free < least;
    }
}

#[derive(Default)]
struct Watch {
    next: Option<Instant>,
    last: Option<(Instant, Local)>,
    rule: Rule,
    look: Option<Look>,
}

impl Watch {
    fn start(setting: Option<&str>, supported: impl FnOnce() -> bool) -> Option<Mutex<Self>> {
        (unless_off(setting) && supported()).then(Mutex::default)
    }

    fn update(&mut self, now: Instant, dedicated: u64, memory: Option<[u64; 2]>, read: impl FnOnce() -> Result<Option<Local>, i32>) {
        if memory.is_some_and(|[_, room]| room != 0) && self.next.is_none_or(|at| now >= at) {
            // A pause in sampling is not evidence of sustained headroom.
            if self.last.is_some_and(|(at, _)| now.saturating_duration_since(at) > FRESH) {
                self.rule.calm = None;
            }
            self.next = Some(now + EVERY);
            self.last = match read() {
                Ok(local) => local.map(|s| (now, s)),
                Err(status) => {
                    // Older WDDM versions do not recognize the group queries.
                    static SAID: std::sync::Once = std::sync::Once::new();
                    SAID.call_once(|| tracing::info!("PC renderer: WDDM residency unavailable ({status:#x}), using DXGI pressure"));
                    self.next = Some(now + RETRY);
                    None
                }
            };
        }
        self.look = memory.zip(self.last).and_then(|(m, (_, local))| Look::of(dedicated, m, local));
        if let Some(look) = self.look {
            self.rule.step(now, look);
        } else {
            self.rule = Rule::default();
        }
    }
}

static WATCH: OnceLock<Option<Mutex<Watch>>> = OnceLock::new();
// Worker and allocation paths never wait on a kernel query or take the frame lock.
static TARGET: AtomicU64 = AtomicU64::new(u64::MAX);
static DEMOTED: AtomicU64 = AtomicU64::new(0);
static TIGHT: AtomicBool = AtomicBool::new(false);
static URGENT: AtomicBool = AtomicBool::new(false);

/// Called at frame end, never from the file worker.
pub(super) fn frame(now: Instant, memory: Option<[u64; 2]>) {
    let Some(card) = super::get() else { return };
    let Some(watch) = WATCH.get_or_init(|| {
        Watch::start(std::env::var("CLANCY_MEMORY_GOVERNOR").ok().as_deref(), || {
            card.memory != 0
                && !crate::panels::on_wine()
                && !super::is_uma()
                // SAFETY: a plain query on the live device. The counters must cover all its nodes.
                && unsafe { card.device.GetNodeCount() } == 1
        })
    }) else {
        return;
    };
    let Ok(mut watch) = watch.try_lock() else { return };
    watch.update(now, card.memory, memory, || residency::read(&card.device));
    TARGET.store(watch.look.map_or(u64::MAX, Look::target), Relaxed);
    DEMOTED.store(watch.look.map_or(0, |l| l.local.demoted), Relaxed);
    TIGHT.store(watch.rule.tight, Relaxed);
    URGENT.store(watch.rule.urgent, Relaxed);
}

/// The worker can see local growth between two frame samples.
#[allow(dead_code)]
pub(in crate::render) fn target() -> u64 {
    TARGET.load(Relaxed)
}

#[allow(dead_code)]
pub(in crate::render) fn demoted() -> u64 {
    DEMOTED.load(Relaxed)
}

pub(in crate::render) fn tight() -> bool {
    TIGHT.load(Relaxed)
}

pub(super) fn urgent() -> bool {
    URGENT.load(Relaxed)
}

/// `(resident_mib, demoted_mib, tight, urgent)` for `[GTX-DIAG]`.
pub(in crate::render) fn diag() -> Option<(u64, u64, bool, bool)> {
    let watch = WATCH.get()?.as_ref()?.try_lock().ok()?;
    if watch.last?.0.elapsed() > FRESH {
        return None;
    }
    let look = watch.look?;
    Some((look.local.resident() >> 20, look.local.demoted >> 20, watch.rule.tight, watch.rule.urgent))
}

/// Append to the existing frame report without another driver call. Ignore old
/// counters during a stall, when the last frame could be arbitrarily far away.
pub(super) fn line() -> Option<String> {
    let (look, tight) = {
        let watch = WATCH.get()?.as_ref()?.try_lock().ok()?;
        if watch.last?.0.elapsed() > FRESH {
            return None;
        }
        (watch.look?, watch.rule.tight)
    };
    Some(format!(
        "WDDM {} MiB requested, {} resident, {} demoted, {} local across all processes, {} allowed, {} free, cache pressure {}",
        look.local.requested >> 20,
        look.local.resident() >> 20,
        look.local.demoted >> 20,
        look.local.all >> 20,
        look.ceiling >> 20,
        look.free >> 20,
        tight,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn local(requested: u64, demoted: u64, all: u64) -> Local {
        Local {
            requested: requested * MIB,
            demoted: demoted * MIB,
            all: all * MIB,
        }
    }

    #[test]
    fn rollback_skips_device_probes_and_unsupported_devices_stay_on_dxgi() {
        for setting in ["0", " OFF ", "false", "no"] {
            assert!(Watch::start(Some(setting), || panic!("device probed")).is_none());
        }
        assert!(Watch::start(None, || true).is_some());
        assert!(Watch::start(Some("1"), || false).is_none());
    }

    #[test]
    fn tier_thresholds_match_4gb_6gb_and_standard_cards() {
        let now = Instant::now();
        // 4 GB GTX 1650 SUPER (3930 MiB dedicated)
        let mut r4 = Rule::default();
        let mut s4 = |ms, free: u64, demoted: u64| {
            let s = local(3200, demoted, 3200 - demoted);
            let look = Look::of(3930 * MIB, [s.requested, (3200 + free) * MIB], s).unwrap();
            r4.step(now + Duration::from_millis(ms), look);
            (r4.tight, r4.urgent)
        };
        assert_eq!(s4(0, 500, 0), (false, false));
        assert_eq!(s4(50, 319, 0), (true, false));
        assert_eq!(s4(100, 191, 0), (true, true));
        assert_eq!(s4(150, 351, 0), (true, true));
        assert_eq!(s4(200, 352, 0), (true, false));
        assert_eq!(s4(300, 448, 0), (true, false));
        assert_eq!(s4(1050, 448, 0), (false, false));
        // 12 MiB noise does not trigger tight on 4 GB (threshold is 16 MiB)
        assert_eq!(s4(1100, 500, 12), (false, false));
        assert_eq!(s4(1150, 500, 16), (true, false));
        assert_eq!(s4(1200, 500, 32), (true, true));

        // 6 GB GTX 1660 (5920 MiB dedicated)
        let t6 = thresholds(5920 * MIB);
        assert_eq!((t6.reserve / MIB, t6.tight_exit_extra / MIB, t6.tight_demoted / MIB, t6.urgent_enter / MIB, t6.urgent_exit / MIB), (512, 192, 12, 320, 576));

        // Standard (8 GB, 12 GB, 16 GB)
        assert_eq!([8018, 11943, 16045].map(|m| thresholds(m * MIB).reserve / MIB), [960, 1536, 960]);
    }

    #[test]
    fn competing_processes_and_demotions_count_once() {
        let look = |s: Local| Look::of(15_977 * MIB, [s.requested, 14_662 * MIB], s).unwrap();
        let full = look(local(14_589, 311, 15_178));
        let resident = look(local(14_589, 0, 15_489));
        assert_eq!(full.ceiling, resident.ceiling);
        assert_eq!((full.ceiling / MIB, full.free), (14_278, 0));
    }

    #[test]
    fn cache_rechecks_player_limit_and_forgets_bad_samples() {
        let start = Instant::now();
        let mut w = Watch::default();
        let card = 16_045 * MIB;
        let memory = Some([12_000 * MIB, 14_000 * MIB]);
        let read = || Ok(Some(local(12_000, 0, 13_000)));
        w.update(start, card, memory, read);
        assert!(!w.rule.tight);
        w.update(start + Duration::from_millis(49), card, Some([12_000 * MIB, 12_300 * MIB]), || panic!("early poll"));
        assert!(w.rule.urgent);
        w.update(start + EVERY, card, memory, || Err(-1));
        assert!(w.look.is_none() && !w.rule.tight && !w.rule.urgent);
        w.update(start + EVERY * 2, card, memory, || panic!("backoff"));
        let retry = start + EVERY + RETRY;
        w.update(retry, card, memory, read);
        assert!(w.look.is_some());
        w.update(retry + EVERY, card, None, || panic!("missing DXGI"));
        assert!(w.look.is_none());
        w.update(retry + EVERY * 2, card, memory, || Ok(None));
        assert!(w.look.is_none());
    }
}
