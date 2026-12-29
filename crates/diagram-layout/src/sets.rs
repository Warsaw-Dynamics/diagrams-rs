/// Disjoint sets over `0..count`, each represented by its smallest member.
pub(crate) struct Sets(Vec<usize>);

impl Sets {
    pub(crate) fn new(count: usize) -> Self {
        Self((0..count).collect())
    }

    pub(crate) fn find(&mut self, member: usize) -> usize {
        let mut current = member;
        while self.0[current] != current {
            self.0[current] = self.0[self.0[current]];
            current = self.0[current];
        }
        current
    }

    /// Joins two sets; false when they were one already.
    pub(crate) fn join(&mut self, a: usize, b: usize) -> bool {
        let (a, b) = (self.find(a), self.find(b));
        self.0[a.max(b)] = a.min(b);
        a != b
    }

    pub(crate) fn join_all(&mut self, members: impl IntoIterator<Item = usize>) {
        let mut members = members.into_iter();
        if let Some(first) = members.next() {
            members.for_each(|member| {
                self.join(first, member);
            });
        }
    }
}
