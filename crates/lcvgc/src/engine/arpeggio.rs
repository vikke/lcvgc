//! アルペジオの展開規則（音の並び・ステップ割り・候補の整理）を担う純関数。
//! Pure functions for arpeggio expansion: note order, step layout, candidates.

use crate::ast::clip_arpeggio::ArpeggioDirection;

/// 全体の長さの中での 1 ステップの位置と長さ（tick）。
/// Position and length of one step within the total length, in ticks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StepSpan {
    /// 先頭からの位置
    /// Offset from the start
    pub offset: u64,
    /// ステップの長さ
    /// Step length
    pub len: u64,
}

/// 全体の長さをステップで埋める。割り切れない場合、最後のステップを短くして収める。
///
/// Fill the total length with steps. When it does not divide evenly, the last
/// step is shortened to fit.
///
/// # Arguments
/// * `total_ticks` - 全体の長さ / Total length
/// * `step_ticks` - 1 ステップの長さ / Length of one step
///
/// # Returns
/// ステップの列。`step_ticks` が 0 なら埋められないので `None`
/// The steps, or `None` when `step_ticks` is 0 and nothing can be filled
pub fn plan_steps(total_ticks: u64, step_ticks: u64) -> Option<Vec<StepSpan>> {
    if step_ticks == 0 {
        return None;
    }
    let count = total_ticks.div_ceil(step_ticks);
    Some(
        (0..count)
            .map(|i| {
                let offset = i * step_ticks;
                StepSpan {
                    offset,
                    len: step_ticks.min(total_ticks - offset),
                }
            })
            .collect(),
    )
}

/// 構成音を、方向に従って 1 巡分の並びにする。
///
/// - `Up` / `Down`: 音高の昇順 / 降順
/// - `UpDown`: 昇順のあと降順。両端は重ねない（ド ミ ソ ミ）
/// - `Random`: 記譜順のまま（どれを鳴らすかは再生時に抽選する）
///
/// Arrange chord tones into one cycle for the direction. `UpDown` does not
/// repeat either end (C E G E). `Random` keeps notation order, since the notes
/// are drawn at playback.
///
/// # Arguments
/// * `notes` - 構成音の MIDI ノート番号 / MIDI note numbers of the chord
/// * `direction` - 方向 / Direction
///
/// # Returns
/// 1 巡分のノート番号 / Note numbers of one cycle
pub fn arpeggio_cycle(notes: &[u8], direction: ArpeggioDirection) -> Vec<u8> {
    let mut cycle = notes.to_vec();
    match direction {
        ArpeggioDirection::Up => cycle.sort_unstable(),
        ArpeggioDirection::Down => cycle.sort_unstable_by(|a, b| b.cmp(a)),
        ArpeggioDirection::UpDown => {
            cycle.sort_unstable();
            let inner: Vec<u8> = cycle.iter().rev().skip(1).copied().collect();
            // 降りる側から最低音を除く。次の巡の先頭と重なるため。
            // Drop the lowest note on the way down; the next cycle starts with it.
            cycle.extend(inner.iter().take(inner.len().saturating_sub(1)));
        }
        ArpeggioDirection::Random => {}
    }
    cycle
}

/// 重複するノートを除く。順序は最初に現れた順を保つ。
/// Remove duplicate notes, keeping the order of first appearance.
pub fn distinct_notes(notes: &[u8]) -> Vec<u8> {
    let mut distinct = Vec::with_capacity(notes.len());
    for &note in notes {
        if !distinct.contains(&note) {
            distinct.push(note);
        }
    }
    distinct
}

#[cfg(test)]
mod tests {
    use super::*;

    /// (offset, len) の列にする。
    /// Flatten steps into (offset, len) pairs.
    fn spans(total: u64, step: u64) -> Vec<(u64, u64)> {
        plan_steps(total, step)
            .unwrap()
            .iter()
            .map(|s| (s.offset, s.len))
            .collect()
    }

    /// 割り切れる・端数・1ステップが全体より長い・長さ 0 の各場合。
    /// Even fit, remainder, a step longer than the total, and zero length.
    #[test]
    fn plan_fills_total_exactly() {
        assert_eq!(
            spans(480, 120),
            [(0, 120), (120, 120), (240, 120), (360, 120)]
        );
        assert_eq!(spans(480, 180), [(0, 180), (180, 180), (360, 120)]);
        assert_eq!(spans(480, 1920), [(0, 480)]);
        assert_eq!(spans(0, 120), []);
    }

    /// 長さ 0 のステップでは無限に続かず `None` になる。
    /// A zero-length step yields `None` instead of looping forever.
    #[test]
    fn plan_rejects_zero_step() {
        assert_eq!(plan_steps(480, 0), None);
    }

    /// 記譜順に関係なく音高順に並び、updown は両端を重ねない。
    /// Notes are ordered by pitch, and updown repeats neither end.
    #[test]
    fn cycle_follows_direction() {
        let notes = [67, 60, 64];
        assert_eq!(arpeggio_cycle(&notes, ArpeggioDirection::Up), [60, 64, 67]);
        assert_eq!(
            arpeggio_cycle(&notes, ArpeggioDirection::Down),
            [67, 64, 60]
        );
        assert_eq!(
            arpeggio_cycle(&notes, ArpeggioDirection::UpDown),
            [60, 64, 67, 64]
        );
        assert_eq!(
            arpeggio_cycle(&notes, ArpeggioDirection::Random),
            [67, 60, 64]
        );
    }

    /// updown は 2 音以下なら折り返しが無い。
    /// updown has no turn-around with two notes or fewer.
    #[test]
    fn updown_with_few_notes() {
        assert_eq!(
            arpeggio_cycle(&[64, 60], ArpeggioDirection::UpDown),
            [60, 64]
        );
        assert_eq!(arpeggio_cycle(&[60], ArpeggioDirection::UpDown), [60]);
        assert!(arpeggio_cycle(&[], ArpeggioDirection::UpDown).is_empty());
    }

    /// 同じノートだけを除き、オクターブ違いは残す。
    /// Only identical notes are removed; octaves apart are kept.
    #[test]
    fn distinct_keeps_octaves() {
        assert_eq!(distinct_notes(&[60, 72, 60, 64]), [60, 72, 64]);
    }
}
