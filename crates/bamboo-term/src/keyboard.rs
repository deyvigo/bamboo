//! The flags of the kitty keyboard protocol and their stack.
//!
//! A program pushes the flags it wants (`CSI > flags u`) and pops them when it leaves
//! (`CSI < n u`). Each screen has its own stack; see
//! <https://sw.kovidgoyal.net/kitty/keyboard-protocol/>.

/// The most entries a stack keeps. Pushing on a full stack evicts the oldest one, so a
/// program that pushes without popping never makes it grow.
const STACK_LIMIT: usize = 16;

/// The flags this terminal implements: only "disambiguate escape codes". The others are
/// dropped when they are set, so the query reports what the terminal really does.
pub const SUPPORTED: u8 = 0b1;

/// The flags in force and the ones pushed before them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct KeyboardStack {
    flags: u8,
    /// A ring of pushed flags: `len` entries from `start`, the oldest first.
    saved: [u8; STACK_LIMIT],
    start: u8,
    len: u8,
}

impl KeyboardStack {
    /// The flags in force.
    pub fn flags(&self) -> u8 {
        self.flags
    }

    /// `CSI > flags u`: saves the flags in force and sets `flags`.
    pub fn push(&mut self, flags: u16) {
        let len = usize::from(self.len);
        let start = usize::from(self.start);
        if len == STACK_LIMIT {
            self.saved[start] = self.flags;
            self.start = ((start + 1) % STACK_LIMIT) as u8;
        } else {
            self.saved[(start + len) % STACK_LIMIT] = self.flags;
            self.len += 1;
        }
        self.flags = supported(flags);
    }

    /// `CSI < count u`: drops `count` entries and restores the last one dropped. Popping
    /// more than there are empties the stack and clears the flags.
    pub fn pop(&mut self, count: usize) {
        let len = usize::from(self.len);
        if count == 0 {
            return;
        }
        if count > len {
            *self = Self::default();
            return;
        }
        let index = (usize::from(self.start) + len - count) % STACK_LIMIT;
        self.flags = self.saved[index];
        self.len -= count as u8;
    }

    /// `CSI = flags ; mode u`: 1 replaces the flags, 2 sets the given bits and 3 clears
    /// them. Any other mode is ignored.
    pub fn set(&mut self, flags: u16, mode: usize) {
        let flags = supported(flags);
        match mode {
            1 => self.flags = flags,
            2 => self.flags |= flags,
            3 => self.flags &= !flags,
            _ => {}
        }
    }
}

fn supported(flags: u16) -> u8 {
    (flags & u16::from(SUPPORTED)) as u8
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_starts_with_no_flags() {
        assert_eq!(KeyboardStack::default().flags(), 0);
    }

    #[test]
    fn push_and_pop_restore_the_previous_flags() {
        let mut stack = KeyboardStack::default();
        stack.push(1);
        assert_eq!(stack.flags(), 1);
        stack.push(0);
        assert_eq!(stack.flags(), 0);
        stack.pop(1);
        assert_eq!(stack.flags(), 1);
        stack.pop(1);
        assert_eq!(stack.flags(), 0);
    }

    #[test]
    fn popping_several_restores_the_last_one_dropped() {
        let mut stack = KeyboardStack::default();
        stack.push(1); // saves 0
        stack.push(0); // saves 1
        stack.push(1); // saves 0
        stack.pop(2);
        assert_eq!(stack.flags(), 1);
    }

    #[test]
    fn popping_more_than_there_are_clears_everything() {
        let mut stack = KeyboardStack::default();
        stack.push(1);
        stack.pop(5);
        assert_eq!(stack, KeyboardStack::default());
        // Popping an empty stack keeps it empty.
        stack.pop(1);
        assert_eq!(stack, KeyboardStack::default());
    }

    #[test]
    fn unsupported_bits_are_dropped() {
        let mut stack = KeyboardStack::default();
        stack.push(0b11111);
        assert_eq!(stack.flags(), 1);
        stack.push(0b11110);
        assert_eq!(stack.flags(), 0);
        stack.set(0b101, 1);
        assert_eq!(stack.flags(), 1);
        stack.set(u16::MAX, 1);
        assert_eq!(stack.flags(), 1);
    }

    #[test]
    fn set_replaces_adds_or_removes_bits() {
        let mut stack = KeyboardStack::default();
        stack.set(1, 2);
        assert_eq!(stack.flags(), 1);
        stack.set(0, 2);
        assert_eq!(stack.flags(), 1);
        stack.set(1, 3);
        assert_eq!(stack.flags(), 0);
        stack.set(1, 1);
        assert_eq!(stack.flags(), 1);
        stack.set(0, 1);
        assert_eq!(stack.flags(), 0);
        stack.set(1, 4);
        assert_eq!(stack.flags(), 0);
    }

    #[test]
    fn set_does_not_touch_the_stack() {
        let mut stack = KeyboardStack::default();
        stack.set(1, 1);
        stack.pop(1);
        assert_eq!(stack.flags(), 0);
    }

    #[test]
    fn a_full_stack_evicts_the_oldest_entry() {
        let mut stack = KeyboardStack::default();
        // The first push saves 1 (set before), the rest save 0.
        stack.set(1, 1);
        stack.push(0);
        for _ in 1..STACK_LIMIT {
            stack.push(0);
        }
        // Full: one more push evicts the entry that held 1.
        stack.push(0);
        stack.pop(STACK_LIMIT);
        assert_eq!(stack.flags(), 0);

        // Without the eviction, popping all of them gives back the oldest one.
        let mut stack = KeyboardStack::default();
        stack.set(1, 1);
        for _ in 0..STACK_LIMIT {
            stack.push(0);
        }
        stack.pop(STACK_LIMIT);
        assert_eq!(stack.flags(), 1);
    }

    #[test]
    fn the_ring_wraps_around() {
        let mut stack = KeyboardStack::default();
        for _ in 0..STACK_LIMIT + 5 {
            stack.push(1);
        }
        stack.pop(STACK_LIMIT);
        assert_eq!(stack.flags(), 1);
        stack.pop(1);
        assert_eq!(stack, KeyboardStack::default());
    }

    #[test]
    fn it_is_small() {
        assert!(std::mem::size_of::<KeyboardStack>() <= 19);
    }
}
