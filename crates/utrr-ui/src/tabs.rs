/// The tabs of a window, in order, and which one is active.
///
/// It is never left with an active index outside the list: it is empty only after the
/// last tab is removed, and then there is no active one.
#[derive(Debug)]
pub struct Tabs<T> {
    items: Vec<T>,
    active: usize,
}

impl<T> Default for Tabs<T> {
    fn default() -> Self {
        Self {
            items: Vec::new(),
            active: 0,
        }
    }
}

impl<T> Tabs<T> {
    /// A list with one tab, the active one.
    pub fn new(first: T) -> Self {
        Self {
            items: vec![first],
            active: 0,
        }
    }

    pub fn len(&self) -> usize {
        self.items.len()
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    /// The index of the active tab. Meaningless while the list is empty.
    pub fn active_index(&self) -> usize {
        self.active
    }

    /// The active tab, unless the list is empty.
    pub fn active(&self) -> Option<&T> {
        self.items.get(self.active)
    }

    /// The active tab, unless the list is empty.
    pub fn active_mut(&mut self) -> Option<&mut T> {
        self.items.get_mut(self.active)
    }

    pub fn get(&self, index: usize) -> Option<&T> {
        self.items.get(index)
    }

    pub fn get_mut(&mut self, index: usize) -> Option<&mut T> {
        self.items.get_mut(index)
    }

    pub fn iter(&self) -> impl Iterator<Item = &T> {
        self.items.iter()
    }

    /// The index of the first tab that matches `predicate`.
    pub fn position(&self, predicate: impl FnMut(&T) -> bool) -> Option<usize> {
        self.items.iter().position(predicate)
    }

    /// Adds `item` at the end and makes it the active tab. Gives its index.
    pub fn push(&mut self, item: T) -> usize {
        self.items.push(item);
        self.active = self.items.len() - 1;
        self.active
    }

    /// Makes the tab at `index` the active one. Returns `false`, changing nothing, when
    /// there is no such tab.
    pub fn activate(&mut self, index: usize) -> bool {
        if index >= self.items.len() {
            return false;
        }
        self.active = index;
        true
    }

    /// Takes out the tab at `index`. When it was the active one, the tab on its right
    /// becomes active, or the one on its left when it was the last. The active tab stays
    /// the same otherwise.
    pub fn remove(&mut self, index: usize) -> Option<T> {
        if index >= self.items.len() {
            return None;
        }
        let item = self.items.remove(index);
        if index < self.active {
            self.active -= 1;
        } else if self.active >= self.items.len() {
            // The active one was the last tab: the one on its left takes its place.
            self.active = self.items.len().saturating_sub(1);
        }
        Some(item)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tabs(names: &[&'static str], active: usize) -> Tabs<&'static str> {
        let mut tabs = Tabs::new(names[0]);
        for name in &names[1..] {
            tabs.push(name);
        }
        assert!(tabs.activate(active));
        tabs
    }

    fn names(tabs: &Tabs<&'static str>) -> Vec<&'static str> {
        tabs.iter().copied().collect()
    }

    #[test]
    fn a_new_tab_goes_at_the_end_and_becomes_active() {
        let mut tabs = tabs(&["a", "b", "c"], 0);
        assert_eq!(tabs.push("d"), 3);
        assert_eq!(names(&tabs), ["a", "b", "c", "d"]);
        assert_eq!(tabs.active(), Some(&"d"));
        assert_eq!(tabs.active_index(), 3);
    }

    #[test]
    fn activating_a_tab_that_does_not_exist_changes_nothing() {
        let mut tabs = tabs(&["a", "b"], 1);
        assert!(!tabs.activate(2));
        assert_eq!(tabs.active(), Some(&"b"));
        assert!(tabs.activate(0));
        assert_eq!(tabs.active(), Some(&"a"));
    }

    #[test]
    fn removing_the_active_tab_activates_the_one_on_its_right() {
        let mut tabs = tabs(&["a", "b", "c"], 1);
        assert_eq!(tabs.remove(1), Some("b"));
        assert_eq!(names(&tabs), ["a", "c"]);
        assert_eq!(tabs.active(), Some(&"c"));
    }

    #[test]
    fn removing_the_last_tab_while_active_activates_the_one_on_its_left() {
        let mut tabs = tabs(&["a", "b", "c"], 2);
        assert_eq!(tabs.remove(2), Some("c"));
        assert_eq!(tabs.active(), Some(&"b"));
    }

    #[test]
    fn removing_another_tab_keeps_the_active_one() {
        let mut tabs = tabs(&["a", "b", "c"], 1);
        assert_eq!(tabs.remove(0), Some("a"));
        assert_eq!(tabs.active(), Some(&"b"));
        assert_eq!(tabs.active_index(), 0);
        let mut tabs = self::tabs(&["a", "b", "c"], 1);
        assert_eq!(tabs.remove(2), Some("c"));
        assert_eq!(tabs.active(), Some(&"b"));
    }

    #[test]
    fn removing_every_tab_leaves_the_list_empty() {
        let mut tabs = tabs(&["a", "b"], 0);
        assert_eq!(tabs.remove(5), None);
        tabs.remove(0);
        assert_eq!(tabs.active(), Some(&"b"));
        tabs.remove(0);
        assert!(tabs.is_empty());
        assert_eq!(tabs.active(), None);
        assert_eq!(tabs.remove(0), None);
    }

    #[test]
    fn a_tab_is_found_by_what_it_holds() {
        let tabs = tabs(&["a", "b", "c"], 0);
        assert_eq!(tabs.position(|name| *name == "c"), Some(2));
        assert_eq!(tabs.position(|name| *name == "x"), None);
    }
}
