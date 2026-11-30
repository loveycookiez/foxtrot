//! Play queue: ordering, shuffle (with restore of the original order), repeat-aware
//! navigation. Pure logic, no IO.

use crate::models::{RepeatMode, Track};

#[derive(Debug, Clone)]
pub struct Entry {
    pub uid: u64,
    pub track: Track,
}

#[derive(Debug, Clone)]
pub struct Queue {
    items: Vec<Entry>,
    current: Option<usize>,
    shuffle: bool,
    /// uids in the original (unshuffled) order; only meaningful while `shuffle` is on.
    original: Vec<u64>,
    next_uid: u64,
    rng: u64,
    /// Listening history, oldest first (browser-Back semantics).
    history: Vec<Track>,
    /// The track that was current when the history was last updated.
    anchor: Option<Track>,
    /// Set by a Previous navigation so the next current-change does not push history.
    suppress_push: bool,
}

pub const HISTORY_CAP: usize = 200;

/// Outcome of removing an entry.
#[derive(Debug, PartialEq, Eq)]
pub enum Removal {
    OutOfRange,
    /// Another entry was removed; the current one is unaffected.
    Other,
    /// The current entry was removed. `current()` now points at its successor, or is None.
    Current,
}

impl Default for Queue {
    fn default() -> Self {
        Self::new()
    }
}

fn seed() -> u64 {
    let t = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(0x9E37_79B9_7F4A_7C15);
    t | 1
}

impl Queue {
    pub fn new() -> Self {
        Self { items: vec![], current: None, shuffle: false, original: vec![], next_uid: 1, rng: seed(), history: vec![], anchor: None, suppress_push: false }
    }

    pub fn len(&self) -> usize {
        self.items.len()
    }
    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }
    pub fn items(&self) -> &[Entry] {
        &self.items
    }
    pub fn current_index(&self) -> Option<usize> {
        self.current
    }
    pub fn current(&self) -> Option<&Entry> {
        self.current.and_then(|i| self.items.get(i))
    }
    pub fn get(&self, i: usize) -> Option<&Entry> {
        self.items.get(i)
    }
    pub fn is_shuffled(&self) -> bool {
        self.shuffle
    }
    pub fn index_of_uid(&self, uid: u64) -> Option<usize> {
        self.items.iter().position(|e| e.uid == uid)
    }
    pub fn tracks(&self) -> Vec<Track> {
        self.items.iter().map(|e| e.track.clone()).collect()
    }

    fn rand(&mut self) -> u64 {
        // xorshift64*
        let mut x = self.rng;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.rng = x;
        x.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    fn shuffle_slice(&mut self, v: &mut [Entry]) {
        for i in (1..v.len()).rev() {
            let j = (self.rand() % (i as u64 + 1)) as usize;
            v.swap(i, j);
        }
    }

    fn make_entries(&mut self, tracks: Vec<Track>) -> Vec<Entry> {
        tracks
            .into_iter()
            .map(|track| {
                let uid = self.next_uid;
                self.next_uid += 1;
                Entry { uid, track }
            })
            .collect()
    }

    /// Replace the queue; `start` indexes `tracks` (clamped). With shuffle on, the start
    /// track goes first and the rest is shuffled.
    pub fn set(&mut self, tracks: Vec<Track>, start: usize) {
        let mut entries = self.make_entries(tracks);
        if entries.is_empty() {
            self.items.clear();
            self.original.clear();
            self.current = None;
            return;
        }
        let start = start.min(entries.len() - 1);
        if self.shuffle {
            self.original = entries.iter().map(|e| e.uid).collect();
            let first = entries.remove(start);
            let mut rest = entries;
            self.shuffle_slice(&mut rest);
            rest.insert(0, first);
            self.items = rest;
            self.current = Some(0);
        } else {
            self.original.clear();
            self.items = entries;
            self.current = Some(start);
        }
    }

    pub fn jump(&mut self, i: usize) -> bool {
        if i < self.items.len() {
            self.current = Some(i);
            self.commit();
            true
        } else {
            false
        }
    }

    /// Record the outgoing track in the history if the current track changed.
    fn commit(&mut self) {
        let Some(cur) = self.current().map(|e| e.track.clone()) else { return };
        let suppress = std::mem::take(&mut self.suppress_push);
        if let Some(a) = self.anchor.take() {
            if a.id != cur.id && !suppress && self.history.last().map(|h| h.id) != Some(a.id) {
                self.history.push(a);
                if self.history.len() > HISTORY_CAP {
                    let extra = self.history.len() - HISTORY_CAP;
                    self.history.drain(..extra);
                }
            }
        }
        self.anchor = Some(cur);
    }

    pub fn history(&self) -> &[Track] {
        &self.history
    }

    pub fn has_history(&self) -> bool {
        !self.history.is_empty()
    }

    pub fn set_history(&mut self, mut h: Vec<Track>) {
        if h.len() > HISTORY_CAP {
            h.drain(..h.len() - HISTORY_CAP);
        }
        let mut prev = None;
        h.retain(|t| {
            let keep = prev != Some(t.id);
            prev = Some(t.id);
            keep
        });
        self.history = h;
    }

    /// Drop deleted tracks from the history.
    pub fn forget_tracks(&mut self, ids: &[i64]) {
        self.history.retain(|t| !ids.contains(&t.id));
        if self.anchor.as_ref().is_some_and(|a| ids.contains(&a.id)) {
            self.anchor = None;
        }
        let mut prev = None;
        self.history.retain(|t| {
            let keep = prev != Some(t.id);
            prev = Some(t.id);
            keep
        });
    }

    /// Previous navigation: pops the history and returns the queue index to play (inserting
    /// the history track before the current one when it is not the queue neighbour). Falls
    /// back to the previous queue index. The change does not push history.
    pub fn prev_target(&mut self, repeat: RepeatMode) -> Option<usize> {
        let c = self.current?;
        let cur_id = self.items.get(c)?.track.id;
        while let Some(h) = self.history.pop() {
            if h.id == cur_id {
                continue;
            }
            self.suppress_push = true;
            if c > 0 && self.items[c - 1].track.id == h.id {
                return Some(c - 1);
            }
            let uid = self.next_uid;
            self.next_uid += 1;
            if self.shuffle {
                let cuid = self.items[c].uid;
                let p = self.original.iter().position(|u| *u == cuid).unwrap_or(self.original.len());
                self.original.insert(p, uid);
            }
            self.items.insert(c, Entry { uid, track: h });
            self.current = Some(c + 1);
            return Some(c);
        }
        let r = self.prev(repeat);
        if r.is_some() {
            self.suppress_push = true;
        }
        r
    }

    /// True when Previous would do something other than restart the track.
    pub fn can_go_back(&self, repeat: RepeatMode) -> bool {
        let cur = self.current().map(|e| e.track.id);
        self.history.iter().any(|t| Some(t.id) != cur) || self.prev(repeat).is_some()
    }

    /// The current track failed to load: do not let it enter the history when we move on.
    pub fn discard_anchor(&mut self) {
        self.anchor = None;
    }

    pub fn clear(&mut self) {
        self.items.clear();
        self.original.clear();
        self.current = None;
    }

    /// Keep only the current entry (or nothing if there is none).
    pub fn clear_keep_current(&mut self) {
        match self.current.and_then(|i| self.items.get(i).cloned()) {
            Some(cur) => {
                self.original = vec![cur.uid];
                self.items = vec![cur];
                self.current = Some(0);
            }
            None => self.clear(),
        }
    }

    /// Append, or insert right after the current entry when `play_next`.
    pub fn add(&mut self, tracks: Vec<Track>, play_next: bool) {
        if tracks.is_empty() {
            return;
        }
        let entries = self.make_entries(tracks);
        let was_empty = self.items.is_empty();
        let pos = if play_next { self.current.map(|c| c + 1).unwrap_or(0).min(self.items.len()) } else { self.items.len() };
        if self.shuffle {
            // Keep `original` consistent: after the current entry's original slot for
            // play-next, otherwise at the end.
            let opos = if play_next {
                self.current()
                    .and_then(|c| self.original.iter().position(|u| *u == c.uid))
                    .map(|p| p + 1)
                    .unwrap_or(self.original.len())
            } else {
                self.original.len()
            };
            let uids: Vec<u64> = entries.iter().map(|e| e.uid).collect();
            self.original.splice(opos..opos, uids);
        }
        self.items.splice(pos..pos, entries);
        if was_empty {
            self.current = None; // nothing playing; caller decides
        }
    }

    pub fn remove(&mut self, i: usize) -> Removal {
        if i >= self.items.len() {
            return Removal::OutOfRange;
        }
        let e = self.items.remove(i);
        if self.shuffle {
            self.original.retain(|u| *u != e.uid);
        }
        match self.current {
            Some(c) if c == i => {
                self.anchor = None;
                self.current = if i < self.items.len() { Some(i) } else { None };
                Removal::Current
            }
            Some(c) if i < c => {
                self.current = Some(c - 1);
                Removal::Other
            }
            _ => Removal::Other,
        }
    }

    pub fn move_item(&mut self, from: usize, to: usize) -> bool {
        let n = self.items.len();
        if from >= n || to >= n {
            return false;
        }
        if from == to {
            return true;
        }
        let e = self.items.remove(from);
        self.items.insert(to, e);
        if let Some(c) = self.current {
            self.current = Some(if c == from {
                to
            } else if from < c && to >= c {
                c - 1
            } else if from > c && to <= c {
                c + 1
            } else {
                c
            });
        }
        true
    }

    pub fn set_shuffle(&mut self, on: bool) {
        if on == self.shuffle {
            return;
        }
        self.shuffle = on;
        if on {
            self.original = self.items.iter().map(|e| e.uid).collect();
            if self.items.is_empty() {
                return;
            }
            let cur = self.current.filter(|c| *c < self.items.len());
            let first = cur.map(|c| self.items.remove(c));
            let mut items = std::mem::take(&mut self.items);
            self.shuffle_slice(&mut items);
            if let Some(f) = first {
                items.insert(0, f);
                self.current = Some(0);
            }
            self.items = items;
        } else {
            let cur_uid = self.current().map(|e| e.uid);
            let rank = |uid: u64, orig: &Vec<u64>| orig.iter().position(|u| *u == uid).unwrap_or(usize::MAX);
            let orig = std::mem::take(&mut self.original);
            self.items.sort_by_key(|e| rank(e.uid, &orig));
            self.current = cur_uid.and_then(|u| self.index_of_uid(u));
        }
    }

    /// Index to play when the current track ends by itself.
    pub fn next_auto(&self, repeat: RepeatMode) -> Option<usize> {
        let c = self.current?;
        let n = self.items.len();
        match repeat {
            RepeatMode::One => Some(c),
            RepeatMode::All => Some((c + 1) % n),
            RepeatMode::Off => (c + 1 < n).then_some(c + 1),
        }
    }

    /// Index for a user pressing "next". Repeat-one behaves like repeat-all here.
    pub fn next_user(&self, repeat: RepeatMode) -> Option<usize> {
        let c = self.current?;
        let n = self.items.len();
        match repeat {
            RepeatMode::One | RepeatMode::All => Some((c + 1) % n),
            RepeatMode::Off => (c + 1 < n).then_some(c + 1),
        }
    }

    /// Index for "previous" (the 3-second restart rule is applied by the caller).
    pub fn prev(&self, repeat: RepeatMode) -> Option<usize> {
        let c = self.current?;
        let n = self.items.len();
        if c > 0 {
            Some(c - 1)
        } else if repeat != RepeatMode::Off && n > 1 {
            Some(n - 1)
        } else {
            None
        }
    }

    /// For persistence: rank of each current-order entry in the original order.
    pub fn original_ranks(&self) -> Vec<usize> {
        if !self.shuffle {
            return vec![];
        }
        self.items
            .iter()
            .map(|e| self.original.iter().position(|u| *u == e.uid).unwrap_or(usize::MAX))
            .collect()
    }

    /// Rebuild from persisted data. `ranks` is empty or one entry per track.
    pub fn restore(&mut self, tracks: Vec<Track>, index: Option<usize>, shuffle: bool, ranks: &[usize]) {
        self.clear();
        self.items = self.make_entries(tracks);
        self.shuffle = shuffle && !self.items.is_empty();
        if self.shuffle {
            let mut order: Vec<(usize, u64)> = self
                .items
                .iter()
                .enumerate()
                .map(|(i, e)| (ranks.get(i).copied().filter(|_| ranks.len() == self.items.len()).unwrap_or(i), e.uid))
                .collect();
            order.sort_by_key(|(r, _)| *r);
            self.original = order.into_iter().map(|(_, u)| u).collect();
        }
        self.current = index.filter(|i| *i < self.items.len());
        self.anchor = self.current().map(|e| e.track.clone());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tr(id: i64) -> Track {
        Track { id, title: format!("t{id}"), ..Default::default() }
    }
    fn tracks(n: i64) -> Vec<Track> {
        (1..=n).map(tr).collect()
    }
    fn ids(q: &Queue) -> Vec<i64> {
        q.items().iter().map(|e| e.track.id).collect()
    }
    fn cur_id(q: &Queue) -> Option<i64> {
        q.current().map(|e| e.track.id)
    }

    #[test]
    fn set_and_navigate() {
        let mut q = Queue::new();
        q.set(tracks(4), 2);
        assert_eq!(cur_id(&q), Some(3));
        assert_eq!(q.next_auto(RepeatMode::Off), Some(3));
        q.jump(3);
        assert_eq!(q.next_auto(RepeatMode::Off), None);
        assert_eq!(q.next_auto(RepeatMode::All), Some(0));
        assert_eq!(q.next_auto(RepeatMode::One), Some(3));
        assert_eq!(q.next_user(RepeatMode::One), Some(0));
        assert_eq!(q.next_user(RepeatMode::Off), None);
        q.jump(0);
        assert_eq!(q.prev(RepeatMode::Off), None);
        assert_eq!(q.prev(RepeatMode::All), Some(3));
        q.jump(2);
        assert_eq!(q.prev(RepeatMode::Off), Some(1));
    }

    #[test]
    fn shuffle_keeps_current_first_and_restores_order() {
        let mut q = Queue::new();
        q.set(tracks(20), 7);
        q.set_shuffle(true);
        assert_eq!(q.current_index(), Some(0));
        assert_eq!(cur_id(&q), Some(8));
        let mut sorted = ids(&q);
        sorted.sort();
        assert_eq!(sorted, (1..=20).collect::<Vec<_>>());
        assert_ne!(ids(&q), (1..=20).collect::<Vec<_>>()); // overwhelmingly likely
        q.jump(5);
        let cur = cur_id(&q);
        q.set_shuffle(false);
        assert_eq!(ids(&q), (1..=20).collect::<Vec<_>>());
        assert_eq!(cur_id(&q), cur);
    }

    #[test]
    fn set_with_shuffle_on_starts_with_chosen_track() {
        let mut q = Queue::new();
        q.set_shuffle(true);
        q.set(tracks(10), 4);
        assert_eq!(cur_id(&q), Some(5));
        assert_eq!(q.current_index(), Some(0));
        q.set_shuffle(false);
        assert_eq!(ids(&q), (1..=10).collect::<Vec<_>>());
        assert_eq!(cur_id(&q), Some(5));
    }

    #[test]
    fn add_play_next_and_append() {
        let mut q = Queue::new();
        q.set(tracks(3), 0);
        q.add(vec![tr(10), tr(11)], true);
        assert_eq!(ids(&q), vec![1, 10, 11, 2, 3]);
        q.add(vec![tr(20)], false);
        assert_eq!(ids(&q), vec![1, 10, 11, 2, 3, 20]);
        assert_eq!(cur_id(&q), Some(1));
    }

    #[test]
    fn add_while_shuffled_survives_unshuffle() {
        let mut q = Queue::new();
        q.set(tracks(5), 0);
        q.set_shuffle(true);
        q.add(vec![tr(99)], false);
        q.add(vec![tr(98)], true);
        assert_eq!(q.get(1).map(|e| e.track.id), Some(98));
        q.set_shuffle(false);
        let got = ids(&q);
        assert_eq!(got, vec![1, 98, 2, 3, 4, 5, 99]);
    }

    #[test]
    fn remove_adjusts_current() {
        let mut q = Queue::new();
        q.set(tracks(5), 2); // current = 3
        assert_eq!(q.remove(0), Removal::Other);
        assert_eq!(cur_id(&q), Some(3));
        assert_eq!(q.remove(1), Removal::Current); // removes 3
        assert_eq!(cur_id(&q), Some(4));
        assert_eq!(q.remove(2), Removal::Other);
        assert_eq!(q.remove(9), Removal::OutOfRange);
        assert_eq!(q.remove(1), Removal::Current); // removes 4, nothing after
        assert_eq!(q.current_index(), None);
    }

    #[test]
    fn move_adjusts_current() {
        let mut q = Queue::new();
        q.set(tracks(5), 2); // current = 3 at idx 2
        q.move_item(2, 4);
        assert_eq!(ids(&q), vec![1, 2, 4, 5, 3]);
        assert_eq!(cur_id(&q), Some(3));
        q.move_item(0, 4); // item before current moved after it
        assert_eq!(cur_id(&q), Some(3));
        q.move_item(4, 0); // item after current moved before it
        assert_eq!(cur_id(&q), Some(3));
        assert_eq!(ids(&q)[q.current_index().unwrap_or(99)], 3);
        assert!(!q.move_item(0, 10));
    }

    #[test]
    fn clear_keeps_current() {
        let mut q = Queue::new();
        q.set(tracks(5), 3);
        q.set_shuffle(true);
        q.clear_keep_current();
        assert_eq!(ids(&q), vec![4]);
        assert_eq!(q.current_index(), Some(0));
        q.set_shuffle(false);
        assert_eq!(ids(&q), vec![4]);
    }

    #[test]
    fn restore_roundtrip() {
        let mut q = Queue::new();
        q.set(tracks(12), 3);
        q.set_shuffle(true);
        q.jump(4);
        let order = ids(&q);
        let ranks = q.original_ranks();
        let mut r = Queue::new();
        r.restore(q.tracks(), q.current_index(), true, &ranks);
        assert_eq!(ids(&r), order);
        r.set_shuffle(false);
        assert_eq!(ids(&r), (1..=12).collect::<Vec<_>>());
    }

    fn cur(q: &Queue) -> i64 {
        q.current().unwrap().track.id
    }

    /// Replace the queue and start its first track, like play_tracks does.
    fn play_new(q: &mut Queue, ts: Vec<Track>) {
        q.set(ts, 0);
        q.jump(q.current_index().unwrap());
    }

    fn go_prev(q: &mut Queue, repeat: RepeatMode) {
        let i = q.prev_target(repeat).unwrap();
        q.jump(i);
    }

    #[test]
    fn manual_play_then_prev_returns() {
        let mut q = Queue::new();
        play_new(&mut q, tracks(5));
        play_new(&mut q, vec![tr(10), tr(11)]);
        assert_eq!(cur(&q), 10);
        go_prev(&mut q, RepeatMode::Off);
        assert_eq!(cur(&q), 1);
        // next returns to the song we came from
        let n = q.next_user(RepeatMode::Off).unwrap();
        q.jump(n);
        assert_eq!(cur(&q), 10);
    }

    #[test]
    fn prev_twice_walks_back_two() {
        let mut q = Queue::new();
        play_new(&mut q, tracks(3));
        play_new(&mut q, vec![tr(20)]);
        play_new(&mut q, vec![tr(30)]);
        assert_eq!(q.history().len(), 2);
        go_prev(&mut q, RepeatMode::Off);
        assert_eq!(cur(&q), 20);
        go_prev(&mut q, RepeatMode::Off);
        assert_eq!(cur(&q), 1);
        assert!(q.history().is_empty());
    }

    #[test]
    fn natural_neighbour_just_steps_back() {
        let mut q = Queue::new();
        play_new(&mut q, tracks(4));
        q.jump(1);
        q.jump(2);
        let len = q.len();
        assert_eq!(q.prev_target(RepeatMode::Off), Some(1));
        assert_eq!(q.len(), len);
    }

    #[test]
    fn prev_with_shuffle_keeps_original_restore() {
        let mut q = Queue::new();
        q.set_shuffle(true);
        q.set(tracks(6), 2);
        q.jump(0);
        let first = cur(&q);
        play_new(&mut q, vec![tr(50), tr(51)]);
        go_prev(&mut q, RepeatMode::All);
        assert_eq!(cur(&q), first);
        q.set_shuffle(false);
        assert_eq!(cur(&q), first);
        assert_eq!(q.len(), 3);
    }

    #[test]
    fn history_capped_and_collapsed() {
        let mut q = Queue::new();
        play_new(&mut q, tracks(1));
        for n in 0..(HISTORY_CAP as i64 + 50) {
            play_new(&mut q, vec![tr(100 + n)]);
        }
        assert_eq!(q.history().len(), HISTORY_CAP);
        let mut q = Queue::new();
        play_new(&mut q, vec![tr(1)]);
        play_new(&mut q, vec![tr(1)]);
        assert!(q.history().is_empty());
    }

    #[test]
    fn deleted_tracks_skipped() {
        let mut q = Queue::new();
        play_new(&mut q, vec![tr(1)]);
        play_new(&mut q, vec![tr(2)]);
        play_new(&mut q, vec![tr(3)]);
        q.forget_tracks(&[2]);
        go_prev(&mut q, RepeatMode::Off);
        assert_eq!(cur(&q), 1);
    }

    #[test]
    fn prev_does_not_push_history() {
        let mut q = Queue::new();
        play_new(&mut q, vec![tr(1)]);
        play_new(&mut q, vec![tr(2)]);
        go_prev(&mut q, RepeatMode::Off);
        assert!(q.history().is_empty());
    }
    #[test]
    fn can_go_back_ignores_history_of_current() {
        let mut q = Queue::new();
        play_new(&mut q, vec![tr(1)]);
        q.set_history(vec![tr(1)]);
        assert!(!q.can_go_back(RepeatMode::Off));
    }

    #[test]
    fn failed_track_not_pushed() {
        let mut q = Queue::new();
        play_new(&mut q, vec![tr(1), tr(2)]);
        q.discard_anchor();
        q.jump(1);
        assert!(q.history().is_empty());
    }

    #[test]
    fn set_history_collapses_duplicates() {
        let mut q = Queue::new();
        q.set_history(vec![tr(1), tr(1), tr(2)]);
        assert_eq!(q.history().len(), 2);
    }
}
