use std::{collections::VecDeque, sync::Arc};

use rand::seq::SliceRandom;

use crate::library::Track;

#[derive(Clone, Copy, PartialEq, Default)]
pub enum Repeat {
    #[default]
    Off,
    All,
    One,
}

#[derive(Default)]
pub struct Queue {
    context: Vec<Arc<Track>>,
    order: Vec<usize>,
    cursor: usize,
    from_user: bool,
    pub current: Option<Arc<Track>>,
    pub upcoming: VecDeque<Arc<Track>>,
    pub shuffle: bool,
    pub repeat: Repeat,
}

impl Queue {
    pub fn load(&mut self, tracks: Vec<Arc<Track>>, start: usize) {
        self.context = tracks;
        self.from_user = false;
        self.reorder(start.min(self.context.len().saturating_sub(1)));
        self.current = self.at(self.cursor);
    }

    fn reorder(&mut self, keep: usize) {
        self.order = (0..self.context.len()).collect();
        if self.shuffle && !self.order.is_empty() {
            self.order.swap(0, keep);
            self.order[1..].shuffle(&mut rand::rng());
            self.cursor = 0;
        } else {
            self.cursor = keep;
        }
    }

    pub fn set_shuffle(&mut self, on: bool) {
        let keep = self.order.get(self.cursor).copied().unwrap_or(0);
        self.shuffle = on;
        self.reorder(keep);
    }

    fn at(&self, cursor: usize) -> Option<Arc<Track>> {
        self.order.get(cursor).map(|&i| self.context[i].clone())
    }

    fn next_cursor(&self) -> Option<usize> {
        if self.cursor + 1 < self.order.len() {
            Some(self.cursor + 1)
        } else {
            (self.repeat == Repeat::All && !self.order.is_empty()).then_some(0)
        }
    }

    pub fn peek_next(&self, automatic: bool) -> Option<Arc<Track>> {
        if automatic && self.repeat == Repeat::One {
            return self.current.clone();
        }
        self.upcoming
            .front()
            .cloned()
            .or_else(|| self.next_cursor().and_then(|c| self.at(c)))
    }

    pub fn advance(&mut self, automatic: bool) -> Option<Arc<Track>> {
        if automatic && self.repeat == Repeat::One {
            return self.current.clone();
        }
        if let Some(track) = self.upcoming.pop_front() {
            self.from_user = true;
            self.current = Some(track.clone());
            return Some(track);
        }
        let cursor = self.next_cursor()?;
        self.cursor = cursor;
        self.from_user = false;
        self.current = self.at(cursor);
        self.current.clone()
    }

    pub fn jump(&mut self, index: usize) -> bool {
        let Some(track) = self.upcoming.remove(index) else { return false };
        self.from_user = true;
        self.current = Some(track);
        true
    }

    pub fn previous(&mut self) -> Option<Arc<Track>> {
        if !self.from_user {
            if self.cursor > 0 {
                self.cursor -= 1;
            } else if self.repeat == Repeat::All {
                self.cursor = self.order.len().saturating_sub(1);
            }
        }
        self.from_user = false;
        self.current = self.at(self.cursor).or_else(|| self.current.clone());
        self.current.clone()
    }
}
