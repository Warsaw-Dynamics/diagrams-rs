//! The order of the lines in a graph.
//! Follows PlantUML MIT CucaDiagram.addLink. Copyright 2009-2024 Arnaud Roques.

/// Puts lines between the same ends together, behind the first of them, and gives their places in `ends`.
pub(crate) fn pair_up(ends: &[(usize, usize)]) -> Vec<usize> {
    let couple = |at: usize| (ends[at].0.min(ends[at].1), ends[at].0.max(ends[at].1));
    let mut ordered: Vec<usize> = Vec::with_capacity(ends.len());
    for at in 0..ends.len() {
        let is_twin = |other: &&usize| couple(**other) == couple(at);
        let after_twins = ordered
            .iter()
            .position(|other| is_twin(&other))
            .map(|first| first + ordered[first..].iter().take_while(is_twin).count());
        ordered.insert(after_twins.unwrap_or(ordered.len()), at);
    }
    ordered
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn should_put_lines_between_the_same_ends_together() {
        // given
        let ends = [(0, 1), (1, 2), (1, 0), (2, 3), (0, 1)];
        // when
        let order = pair_up(&ends);
        // then
        assert_eq!(order, [0, 2, 4, 1, 3]);
    }
}
