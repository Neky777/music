// Playback always consumes the visible queue. Each occurrence has its own
// original position, even when a playlist contains the same recording twice.
use crate::model::{Row, State};
use rand::seq::SliceRandom;

impl State {
    pub fn shuffled(&self) -> bool {
        self.source_order.is_some()
    }

    pub fn toggle_shuffle(&mut self) {
        if let Some(order) = self.source_order.take() {
            if order.len() != self.queue.len() {
                return;
            }
            let mut rows: Vec<_> = order
                .into_iter()
                .zip(std::mem::take(&mut self.queue))
                .collect();
            let current = rows.get(self.at).map(|v| v.0);
            rows.sort_unstable_by_key(|v| v.0);
            self.at = rows.iter().position(|v| Some(v.0) == current).unwrap_or(0);
            self.queue = rows.into_iter().map(|(_, row)| row).collect();
        } else {
            self.source_order = Some((0..self.queue.len()).collect());
            self.mix_from(self.at.saturating_add(1));
        }
    }
    fn mix_from(&mut self, from: usize) {
        let Some(order) = self.source_order.as_mut() else {
            return;
        };
        if self.queue.len() != order.len() || self.queue.len().saturating_sub(from) < 2 {
            return;
        }
        let mut tail: Vec<_> = order[from..]
            .iter()
            .copied()
            .zip(self.queue[from..].iter().cloned())
            .collect();
        let mut rng = rand::rng();
        // With two or more upcoming songs, a toggle should visibly change the order.
        loop {
            tail.shuffle(&mut rng);
            if tail.iter().map(|(rank, _)| rank).ne(&order[from..]) {
                break;
            }
        }
        for (i, (rank, row)) in tail.into_iter().enumerate() {
            self.queue[from + i] = row;
            order[from + i] = rank;
        }
    }
    pub fn replace_queue(&mut self, rows: Vec<Row>, selected: usize) {
        self.queue = rows;
        self.at = selected.min(self.queue.len().saturating_sub(1));
        if self.shuffled() {
            let mut order: Vec<_> = (0..self.queue.len()).collect();
            if self.at > 0 {
                self.queue[..=self.at].rotate_right(1);
                order[..=self.at].rotate_right(1);
                self.at = 0;
            }
            self.source_order = Some(order);
            self.mix_from(1);
        }
    }
    // Preserve the service cursor even when the local Wave batch was shuffled.
    pub fn last_source(&self) -> Option<&Row> {
        self.source_order
            .as_ref()
            .and_then(|order| order.iter().enumerate().max_by_key(|x| x.1))
            .and_then(|(i, _)| self.queue.get(i))
            .or_else(|| self.queue.last())
    }
    pub fn append_batch(&mut self, rows: Vec<Row>) {
        let from = self.queue.len();
        if let Some(order) = self.source_order.as_mut() {
            let next = order.iter().max().map_or(0, |v| v + 1);
            order.extend(next..next + rows.len());
        }
        self.queue.extend(rows);
        self.mix_from(from);
    }
    pub fn insert_track(&mut self, track: Row, next: bool) {
        let i = if next {
            (self.at + 1).min(self.queue.len())
        } else {
            self.queue.len()
        };
        if let Some(order) = self.source_order.as_mut() {
            let rank = if next {
                order.get(self.at)
            } else {
                order.iter().max()
            }
            .map_or(0, |v| v + 1);
            for existing in order.iter_mut() {
                if *existing >= rank {
                    *existing += 1
                }
            }
            order.insert(i, rank);
        }
        self.queue.insert(i, track);
    }
    pub fn remove_track(&mut self, i: usize) {
        if let Some(order) = &mut self.source_order {
            order.remove(i);
        }
        self.queue.remove(i);
        if i < self.at {
            self.at -= 1
        }
    }
    pub fn swap_tracks(&mut self, i: usize, j: usize) {
        if let Some(order) = &mut self.source_order {
            order.swap(i, j)
        }
        self.queue.swap(i, j);
        if self.at == i {
            self.at = j
        } else if self.at == j {
            self.at = i
        }
    }
    pub fn clear_upcoming(&mut self) {
        self.queue.truncate(self.at + 1);
        if let Some(order) = &mut self.source_order {
            order.truncate(self.at + 1)
        }
    }
    pub fn trim_history(&mut self, n: usize) {
        self.queue.drain(..n);
        self.at -= n;
        if let Some(order) = &mut self.source_order {
            order.drain(..n);
        }
    }
}
