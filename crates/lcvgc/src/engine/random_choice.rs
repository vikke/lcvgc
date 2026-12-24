//! `arp(random:N)` の抽選グループ。1 ステップにつき 1 グループを持ち、ループごとに
//! 候補から 1 音を選ぶ。時間的に隣接するグループ同士は、同じ音程を続けて選ばない。
//!
//! Random-choice groups for `arp(random:N)`. Each step is a group from which one
//! note is drawn per loop. Groups adjacent in time never draw the same pitch in
//! a row.

use std::collections::HashMap;

use rand::Rng;

/// 抽選の候補となる 1 音。
/// One candidate note of a draw.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RandomChoiceCandidate {
    /// 音程の比較に使う MIDI ノート番号。clip のオクターブシフト前の値だが、全候補が
    /// 同じだけずれるので比較には影響しない
    /// MIDI note number used to compare pitches. This is the value before the
    /// clip's octave shift, which moves every candidate equally
    pub note: u8,
    /// この音の NoteOn / NoteOff の `CompiledClip.events` 上の index
    /// Indices of this note's NoteOn / NoteOff in `CompiledClip.events`
    pub event_indices: Vec<usize>,
}

/// 時間的に直前にあるグループ。
/// The group immediately before this one in time.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Predecessor {
    /// 無い（休符や普通の音符が挟まる場合を含む）
    /// None, including when a rest or a plain note is in between
    None,
    /// 同じ周のグループ
    /// A group in the same loop pass
    SameLoop(usize),
    /// 前の周の末尾のグループ
    /// The last group of the previous loop pass
    PreviousLoop(usize),
}

/// ループごとに候補から 1 つだけを鳴らすグループ。
/// A group of which exactly one candidate sounds per loop.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RandomChoiceGroup {
    /// 候補。ノート番号は重複しない
    /// Candidates with distinct note numbers
    pub candidates: Vec<RandomChoiceCandidate>,
    /// 属するレイヤーの番号。別レイヤーのグループとは隣接しない
    /// Layer number; groups in different layers are never adjacent
    pub layer: usize,
    /// ステップの開始 tick
    /// Start tick of the step
    pub start_tick: u64,
    /// ステップの終了 tick（ゲートではなく音価の終わり）
    /// End tick of the step (end of the note value, not of the gate)
    pub end_tick: u64,
    /// 直前のグループ。`link_groups` が決める
    /// The preceding group, set by `link_groups`
    pub predecessor: Predecessor,
}

/// イベント列の並び替えや削除に合わせて index を付け替える。鳴らせる候補が
/// 2 つ未満になったグループは、抽選が不要なので取り除く。
///
/// Rewrite event indices after events were reordered or removed. Groups left with
/// fewer than two candidates need no draw and are dropped.
///
/// # Arguments
/// * `groups` - 対象のグループ / Groups to update
/// * `new_index` - 旧 index から新 index への対応。削除されたイベントは `None`
///   / Maps an old index to the new one, or `None` for a removed event
pub fn remap_event_indices(
    groups: &mut Vec<RandomChoiceGroup>,
    new_index: impl Fn(usize) -> Option<usize>,
) {
    for group in groups.iter_mut() {
        for candidate in &mut group.candidates {
            candidate.event_indices = candidate
                .event_indices
                .iter()
                .filter_map(|&i| new_index(i))
                .collect();
            candidate.event_indices.sort_unstable();
        }
        group.candidates.retain(|c| !c.event_indices.is_empty());
    }
    groups.retain(|g| g.candidates.len() >= 2);
}

/// グループを時間順に並べ、隣接するグループをつなぐ。clip の末尾と先頭もつなぐ。
///
/// 並べ替えるので、`SameLoop` が指すグループは必ず自分より前に、`PreviousLoop` が
/// 指すグループは自分自身か自分より後ろに来る。
///
/// Sort groups by time and link adjacent ones, including the clip's end to its
/// start. After sorting, `SameLoop` always points to an earlier group and
/// `PreviousLoop` to the group itself or a later one.
///
/// # Arguments
/// * `groups` - 対象のグループ / Groups to link
/// * `total_ticks` - clip の全体の長さ / Total length of the clip
pub fn link_groups(groups: &mut [RandomChoiceGroup], total_ticks: u64) {
    groups.sort_by_key(|g| (g.layer, g.start_tick));

    // clip の末尾で切れたステップは、末尾で終わるものとして扱う。
    // A step cut by the end of the clip counts as ending there.
    let by_end: HashMap<(usize, u64), usize> = groups
        .iter()
        .enumerate()
        .filter(|(_, g)| g.start_tick < total_ticks)
        .map(|(i, g)| ((g.layer, g.end_tick.min(total_ticks)), i))
        .collect();

    for group in groups.iter_mut() {
        group.predecessor = if group.start_tick == 0 {
            by_end
                .get(&(group.layer, total_ticks))
                .map_or(Predecessor::None, |&i| Predecessor::PreviousLoop(i))
        } else {
            by_end
                .get(&(group.layer, group.start_tick))
                .map_or(Predecessor::None, |&i| Predecessor::SameLoop(i))
        };
    }
}

/// 1 周分の抽選を行い、選んだノートを更新する。
///
/// Draw one loop pass and update the chosen notes.
///
/// # Arguments
/// * `groups` - `link_groups` 済みのグループ / Groups processed by `link_groups`
/// * `chosen` - グループごとの前の周で選んだノート。今の周の結果で上書きする
///   / Notes chosen in the previous pass per group, overwritten with this pass
/// * `rng` - 乱数生成器 / Random number generator
/// * `on_rejected` - 選ばれなかった候補ごとに呼ばれる / Called for each candidate not chosen
pub fn draw_groups<R: Rng>(
    groups: &[RandomChoiceGroup],
    chosen: &mut [Option<u8>],
    rng: &mut R,
    mut on_rejected: impl FnMut(&RandomChoiceCandidate),
) {
    for (i, group) in groups.iter().enumerate() {
        // `PreviousLoop` の指す要素はまだ上書きされておらず、前の周の値が残っている。
        // The entry behind `PreviousLoop` is not overwritten yet and still holds
        // the previous pass.
        let previous = match group.predecessor {
            Predecessor::None => None,
            Predecessor::SameLoop(p) | Predecessor::PreviousLoop(p) => chosen[p],
        };
        let Some(picked) = choose_candidate(&group.candidates, previous, rng) else {
            continue;
        };
        chosen[i] = Some(group.candidates[picked].note);
        for (j, candidate) in group.candidates.iter().enumerate() {
            if j != picked {
                on_rejected(candidate);
            }
        }
    }
}

/// 直前のノートを除いた候補から等確率で 1 つ選ぶ。除くと候補が無くなるなら除かない。
/// Pick a candidate uniformly, excluding the previous note unless nothing is left.
///
/// # Returns
/// 選んだ候補の index。候補が空なら `None` / Index of the pick, or `None` when empty
fn choose_candidate<R: Rng>(
    candidates: &[RandomChoiceCandidate],
    previous: Option<u8>,
    rng: &mut R,
) -> Option<usize> {
    let allowed = |c: &RandomChoiceCandidate| Some(c.note) != previous;
    let count = candidates.iter().filter(|c| allowed(c)).count();
    if count == 0 {
        return (!candidates.is_empty()).then(|| rng.gen_range(0..candidates.len()));
    }
    let nth = rng.gen_range(0..count);
    candidates
        .iter()
        .enumerate()
        .filter(|(_, c)| allowed(c))
        .nth(nth)
        .map(|(i, _)| i)
}

#[cfg(test)]
mod tests {
    use super::*;
    use rand::rngs::StdRng;
    use rand::SeedableRng;

    /// 指定した音を候補に持つグループを作る。
    /// Build a group whose candidates are the given notes.
    fn group(layer: usize, start: u64, end: u64, notes: &[u8]) -> RandomChoiceGroup {
        RandomChoiceGroup {
            candidates: notes
                .iter()
                .enumerate()
                .map(|(i, &note)| RandomChoiceCandidate {
                    note,
                    event_indices: vec![i * 2, i * 2 + 1],
                })
                .collect(),
            layer,
            start_tick: start,
            end_tick: end,
            predecessor: Predecessor::None,
        }
    }

    /// つないだ結果の predecessor を並べる。
    /// List predecessors after linking.
    fn linked(mut groups: Vec<RandomChoiceGroup>, total: u64) -> Vec<Predecessor> {
        link_groups(&mut groups, total);
        groups.iter().map(|g| g.predecessor).collect()
    }

    /// 隣接とループ境界はつながり、隙間と別レイヤーはつながらない。
    /// Adjacent groups and the loop boundary link; gaps and other layers do not.
    #[test]
    fn links_only_adjacent_groups() {
        use Predecessor::{None, PreviousLoop, SameLoop};
        let g = |layer, start, end| group(layer, start, end, &[60, 64]);
        assert_eq!(
            linked(vec![g(0, 0, 120), g(0, 120, 240)], 240),
            [PreviousLoop(1), SameLoop(0)]
        );
        assert_eq!(
            linked(vec![g(0, 0, 120), g(0, 240, 360)], 480),
            [None, None]
        );
        assert_eq!(
            linked(vec![g(0, 0, 120), g(1, 120, 240)], 480),
            [None, None]
        );
        assert_eq!(linked(vec![g(0, 0, 480)], 480), [PreviousLoop(0)]);
        // 末尾で切れたステップと、clip の外に出たステップ
        // A step cut by the end, and a step entirely outside the clip
        assert_eq!(
            linked(vec![g(0, 0, 120), g(0, 120, 300), g(0, 300, 480)], 240),
            [PreviousLoop(1), SameLoop(0), None]
        );
    }

    /// 時間が戻った場合も時間順に並べてからつなぐ。
    /// Groups are sorted by time before linking, even after a jump back.
    #[test]
    fn links_after_sorting_by_time() {
        let mut groups = vec![group(0, 120, 240, &[60, 64]), group(0, 0, 120, &[60, 64])];
        link_groups(&mut groups, 480);
        assert_eq!(groups[0].start_tick, 0);
        assert_eq!(groups[1].predecessor, Predecessor::SameLoop(0));
    }

    /// 削除されたイベントの候補と、抽選の要らなくなったグループを取り除く。
    /// Candidates of removed events and groups needing no draw are dropped.
    #[test]
    fn remap_drops_removed_candidates() {
        let mut groups = vec![group(0, 0, 1, &[60, 64, 67]), group(0, 1, 2, &[60, 64])];
        groups[1].candidates[0].event_indices = vec![6, 7];
        groups[1].candidates[1].event_indices = vec![0, 1];
        remap_event_indices(&mut groups, |i| (i < 4).then_some(i + 10));
        assert_eq!(groups.len(), 1);
        let indices: Vec<_> = groups[0]
            .candidates
            .iter()
            .map(|c| c.event_indices.clone())
            .collect();
        assert_eq!(indices, [[10, 11], [12, 13]]);
    }

    /// 何周しても、つながったグループの間で同じノートは続かない。
    /// Linked groups never repeat a note, over many passes.
    #[test]
    fn draw_never_repeats_across_steps_and_loops() {
        let mut groups: Vec<_> = (0..4)
            .map(|i| group(0, i * 120, (i + 1) * 120, &[60, 64, 67]))
            .collect();
        link_groups(&mut groups, 480);
        let mut rng = StdRng::seed_from_u64(1);
        let mut chosen = vec![None; groups.len()];
        let mut played = Vec::new();
        for _ in 0..500 {
            draw_groups(&groups, &mut chosen, &mut rng, |_| {});
            played.extend(chosen.iter().map(|n| n.unwrap()));
        }
        assert!(played.windows(2).all(|w| w[0] != w[1]));
        // 3 音とも選ばれる / Every note gets drawn
        assert!([60, 64, 67].iter().all(|n| played.contains(n)));
    }

    /// 同じグループだけの clip でも、周をまたいで同じノートは続かない。
    /// A clip with a single group does not repeat its note across passes.
    #[test]
    fn draw_never_repeats_with_single_group() {
        let mut groups = vec![group(0, 0, 480, &[60, 72])];
        link_groups(&mut groups, 480);
        let mut rng = StdRng::seed_from_u64(3);
        let mut chosen = vec![None];
        let mut played = Vec::new();
        for _ in 0..20 {
            draw_groups(&groups, &mut chosen, &mut rng, |_| {});
            played.push(chosen[0].unwrap());
        }
        // オクターブ違いは別の音程なので交互に鳴る
        // Octaves apart are different pitches, so they alternate
        assert!(played.windows(2).all(|w| w[0] != w[1]));
    }

    /// 選ばれなかった候補だけが通知される。
    /// Only candidates not chosen are reported.
    #[test]
    fn draw_reports_rejected_candidates() {
        let groups = vec![group(0, 0, 120, &[60, 64, 67])];
        let mut chosen = vec![None];
        let mut rejected = Vec::new();
        draw_groups(&groups, &mut chosen, &mut StdRng::seed_from_u64(5), |c| {
            rejected.push(c.note)
        });
        assert_eq!(rejected.len(), 2);
        assert!(!rejected.contains(&chosen[0].unwrap()));
    }

    /// 除外すると候補が無くなる場合は、同じノートを選ぶ。
    /// When exclusion leaves nothing, the same note is chosen.
    #[test]
    fn choose_falls_back_when_all_excluded() {
        let candidates = group(0, 0, 1, &[60]).candidates;
        let mut rng = StdRng::seed_from_u64(0);
        assert_eq!(choose_candidate(&candidates, Some(60), &mut rng), Some(0));
        assert_eq!(choose_candidate(&[], None, &mut rng), None);
    }
}
