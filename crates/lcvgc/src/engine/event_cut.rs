//! 境界の tick でイベント列を切る規則を担う純関数。NoteOn と NoteOff を対として扱い、
//! 残す音には必ず NoteOff を残し、消す音は NoteOff ごと消す。
//!
//! Pure functions that decide how to cut an event list at a boundary tick.
//! NoteOn and NoteOff are treated as a pair: a kept note always keeps its
//! NoteOff, and a removed note loses both.

use std::collections::HashMap;
use std::hash::Hash;

/// 切り詰めの判定に必要なイベントの種別。`K` は同じ音かどうかを決めるキー
/// （チャンネル・ノート番号・デバイスなど）。
///
/// Kind of an event as far as cutting is concerned. `K` identifies the sounding
/// note (channel, note number, device, and so on).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EventKind<K> {
    /// 音の始まり
    /// Start of a note
    NoteOn(K),
    /// 音の終わり
    /// End of a note
    NoteOff(K),
    /// CC など、対を持たないイベント
    /// An event without a counterpart, such as a CC
    Other,
}

/// 切り詰めの規則。
/// How to cut an event list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CutRule {
    /// 境界の tick。ここ以降に始まる音は消す
    /// Boundary tick; notes starting at or past it are removed
    pub limit: u64,
    /// 境界を越えた NoteOff を、境界から何 tick 手前に置くか
    /// How many ticks before the boundary an overrunning NoteOff is placed
    pub gap: u64,
    /// 境界ちょうどの NoteOff を動かさずに残すか
    /// Whether a NoteOff exactly on the boundary stays where it is
    pub keep_at_limit: bool,
}

/// 1 つのイベントの扱い。
/// What to do with one event.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CutAction {
    /// そのまま残す
    /// Keep as is
    Keep,
    /// 指定の tick へ移して残す
    /// Keep, moved to the given tick
    MoveTo(u64),
    /// 消す
    /// Remove
    Drop,
}

/// 境界でイベント列を切るときの、イベントごとの扱いを決める。
///
/// NoteOff の相手は、列の中でそれより前にある同じキーの最後の NoteOn とする。
/// そのため、NoteOff は対応する NoteOn より後ろ、かつ同じキーの次の NoteOn より前に
/// 並んでいる必要がある（tick 順である必要は無い）。
///
/// Decide what to do with each event when cutting at the boundary. A NoteOff is
/// matched to the last preceding NoteOn with the same key, so each NoteOff must be
/// listed after its NoteOn and before the next NoteOn of that key. The list does
/// not need to be in tick order.
///
/// # Arguments
/// * `events` - (tick, 種別) の列 / (tick, kind) of each event
/// * `first_event` - 対象とする最初の index。これより前は必ず残す
///   / Index of the first event to consider; earlier ones are always kept
/// * `rule` - 切り詰めの規則 / How to cut
///
/// # Returns
/// `events` と同じ順・同じ数の扱い / One action per event, in the same order
pub fn plan_cut<K: Eq + Hash>(
    events: impl IntoIterator<Item = (u64, EventKind<K>)>,
    first_event: usize,
    rule: CutRule,
) -> Vec<CutAction> {
    // キーごとの、最後に現れた NoteOn の tick。
    // Tick of the latest NoteOn seen for each key.
    let mut last_note_on: HashMap<K, u64> = HashMap::new();
    events
        .into_iter()
        .enumerate()
        .map(|(i, (tick, kind))| {
            if i < first_event {
                return CutAction::Keep;
            }
            match kind {
                EventKind::NoteOn(key) => {
                    last_note_on.insert(key, tick);
                    cut_by_tick(tick, rule.limit)
                }
                EventKind::NoteOff(key) => {
                    cut_note_off(tick, last_note_on.get(&key).copied(), rule)
                }
                EventKind::Other => cut_by_tick(tick, rule.limit),
            }
        })
        .collect()
}

/// 境界より前なら残し、境界以降なら消す。
/// Keep an event before the boundary and remove one at or past it.
fn cut_by_tick(tick: u64, limit: u64) -> CutAction {
    if tick < limit {
        CutAction::Keep
    } else {
        CutAction::Drop
    }
}

/// NoteOff の扱いを、相手の NoteOn に合わせて決める。
///
/// 相手が消えるなら一緒に消す。相手が残るなら必ず残し、境界を越えていれば手前へ移す。
/// 相手が無ければ tick だけで決める。
///
/// Decide what to do with a NoteOff based on its NoteOn: removed along with it, or
/// kept and moved before the boundary when it overruns. Without a NoteOn, the tick
/// alone decides.
///
/// # Arguments
/// * `tick` - NoteOff の tick / Tick of the NoteOff
/// * `note_on` - 相手の NoteOn の tick / Tick of its NoteOn, if any
/// * `rule` - 切り詰めの規則 / How to cut
fn cut_note_off(tick: u64, note_on: Option<u64>, rule: CutRule) -> CutAction {
    let fits = tick < rule.limit || (rule.keep_at_limit && tick == rule.limit);
    match note_on {
        Some(on) if on >= rule.limit => CutAction::Drop,
        _ if fits => CutAction::Keep,
        // NoteOn より前には置かない。
        // Never place it before its NoteOn.
        Some(on) => CutAction::MoveTo(on.max(rule.limit.saturating_sub(rule.gap))),
        None => CutAction::Drop,
    }
}

#[cfg(test)]
mod tests {
    use super::CutAction::{Drop, Keep, MoveTo};
    use super::EventKind::{NoteOff, NoteOn, Other};
    use super::*;

    /// 境界 480、手前 5 tick、境界ちょうどの NoteOff は残す規則（`|` と同じ形）。
    /// Boundary 480, gap 5, NoteOff on the boundary stays (the shape `|` uses).
    const SNAP: CutRule = CutRule {
        limit: 480,
        gap: 5,
        keep_at_limit: true,
    };

    /// 境界ちょうどの NoteOff も 1 tick 手前へ動かす規則（`bars` と同じ形）。
    /// A NoteOff on the boundary also moves, one tick back (the shape `bars` uses).
    const CLIP_END: CutRule = CutRule {
        limit: 480,
        gap: 1,
        keep_at_limit: false,
    };

    /// 境界の手前で終わる音は変わらない。
    /// A note ending before the boundary is untouched.
    #[test]
    fn note_inside_is_kept() {
        let events = [(0, NoteOn(60)), (479, NoteOff(60))];
        assert_eq!(plan_cut(events, 0, SNAP), [Keep, Keep]);
        assert_eq!(plan_cut(events, 0, CLIP_END), [Keep, Keep]);
    }

    /// 境界をまたぐ音は、NoteOff を境界の手前へ移して残す。
    /// A note crossing the boundary keeps its NoteOff, moved before the boundary.
    #[test]
    fn crossing_note_moves_note_off() {
        let events = [(0, NoteOn(60)), (576, NoteOff(60))];
        assert_eq!(plan_cut(events, 0, SNAP), [Keep, MoveTo(475)]);
        assert_eq!(plan_cut(events, 0, CLIP_END), [Keep, MoveTo(479)]);
    }

    /// 境界以降に始まる音は、対で消す。
    /// A note starting at or past the boundary is removed as a pair.
    #[test]
    fn note_starting_past_limit_is_dropped_as_a_pair() {
        for on in [480, 600] {
            let events = [(on, NoteOn(60)), (on + 100, NoteOff(60))];
            assert_eq!(plan_cut(events, 0, SNAP), [Drop, Drop]);
        }
        // 長さ 0 の音でも、NoteOff だけが境界に残らない。
        // Even a zero-length note leaves no NoteOff behind on the boundary.
        let events = [(480, NoteOn(60)), (480, NoteOff(60))];
        assert_eq!(plan_cut(events, 0, SNAP), [Drop, Drop]);
    }

    /// 境界ちょうどの NoteOff は、`keep_at_limit` に従って残すか動かす。
    /// A NoteOff on the boundary stays or moves according to `keep_at_limit`.
    #[test]
    fn note_off_on_limit_follows_the_rule() {
        let events = [(0, NoteOn(60)), (480, NoteOff(60))];
        assert_eq!(plan_cut(events, 0, SNAP), [Keep, Keep]);
        assert_eq!(plan_cut(events, 0, CLIP_END), [Keep, MoveTo(479)]);
    }

    /// 境界の直前に始まる音でも、NoteOff は NoteOn より前に出ない。
    /// A NoteOff never moves before its NoteOn, even right before the boundary.
    #[test]
    fn note_off_never_precedes_note_on() {
        let events = [(478, NoteOn(60)), (600, NoteOff(60))];
        assert_eq!(plan_cut(events, 0, SNAP), [Keep, MoveTo(478)]);
    }

    /// 同じ音が続いても、消えた音の NoteOff は残らない。
    /// With repeated notes, the NoteOff of a removed note does not linger.
    #[test]
    fn repeated_note_leaves_no_extra_note_off() {
        let events = [
            (0, NoteOn(60)),
            (384, NoteOff(60)),
            (480, NoteOn(60)),
            (864, NoteOff(60)),
        ];
        assert_eq!(plan_cut(events, 0, SNAP), [Keep, Keep, Drop, Drop]);
        assert_eq!(plan_cut(events, 0, CLIP_END), [Keep, Keep, Drop, Drop]);
    }

    /// キーのどれか（ここではチャンネルとデバイス）が違えば別の音として扱う。
    /// Notes differing in any part of the key (channel, device) are distinct.
    #[test]
    fn keys_are_not_mixed_up() {
        let events = [
            (0, NoteOn((1, 60, "a"))),
            (480, NoteOn((2, 60, "a"))),
            (480, NoteOn((1, 60, "b"))),
            (576, NoteOff((1, 60, "a"))),
            (576, NoteOff((2, 60, "a"))),
            (576, NoteOff((1, 60, "b"))),
        ];
        assert_eq!(
            plan_cut(events, 0, SNAP),
            [Keep, Drop, Drop, MoveTo(475), Drop, Drop]
        );
    }

    /// 開始 index より前のイベントは、境界を越えていても触らない。
    /// Events before the start index are untouched, even past the boundary.
    #[test]
    fn events_before_first_event_are_kept() {
        let events = [
            (500, NoteOn(60)),
            (600, NoteOff(60)),
            (700, Other),
            (500, NoteOn(60)),
            (600, NoteOff(60)),
        ];
        assert_eq!(plan_cut(events, 3, SNAP), [Keep, Keep, Keep, Drop, Drop]);
    }

    /// 相手の NoteOn が無い NoteOff は、tick だけで判定する。
    /// A NoteOff without a NoteOn is judged by its tick alone.
    #[test]
    fn unpaired_note_off_is_judged_by_tick() {
        let events: [(u64, EventKind<u8>); 3] =
            [(479, NoteOff(60)), (480, NoteOff(61)), (481, NoteOff(62))];
        assert_eq!(plan_cut(events, 0, SNAP), [Keep, Keep, Drop]);
        assert_eq!(plan_cut(events, 0, CLIP_END), [Keep, Drop, Drop]);
    }

    /// 対を持たないイベントは、境界以降だけを消す。
    /// Events without a counterpart are removed at or past the boundary.
    #[test]
    fn other_events_are_judged_by_tick() {
        let events: [(u64, EventKind<u8>); 3] = [(479, Other), (480, Other), (481, Other)];
        assert_eq!(plan_cut(events, 0, SNAP), [Keep, Drop, Drop]);
        assert_eq!(plan_cut(events, 0, CLIP_END), [Keep, Drop, Drop]);
    }

    /// 境界が 0 や `gap` より小さくても桁あふれしない。
    /// A boundary of 0, or one smaller than `gap`, does not underflow.
    #[test]
    fn tiny_limit_does_not_underflow() {
        let events = [(0, NoteOn(60)), (100, NoteOff(60)), (0, Other)];
        let at = |limit| CutRule { limit, ..SNAP };
        assert_eq!(plan_cut(events, 0, at(0)), [Drop, Drop, Drop]);
        assert_eq!(plan_cut(events, 0, at(3)), [Keep, MoveTo(0), Keep]);
    }
}
