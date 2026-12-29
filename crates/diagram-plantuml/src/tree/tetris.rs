//! Packs the branches of a mind map as tightly as their outlines allow.
//! Follows PlantUML MIT mindmap.Tetris and mindmap.StripeFrontier. Copyright 2009-2024 Arnaud Roques.

/// The outline of a branch: a node and, behind it, all that grows from it. Both have the same middle.
#[derive(Clone, Copy, Debug)]
pub(super) struct Outline {
    /// Along the branch: how far the node goes, and the rest from there.
    pub lengths: [f64; 2],
    /// Across the branch.
    pub widths: [f64; 2],
}

/// Branches side by side: where the middle of each is, counted from the middle of them all.
#[derive(Debug, Default)]
pub(super) struct Packed {
    pub middles: Vec<f64>,
    pub length: f64,
    pub width: f64,
}

/// A stretch along the branches that is taken up to `edge`.
struct Taken {
    from: f64,
    to: f64,
    edge: f64,
}

pub(super) fn pack(outlines: &[Outline]) -> Packed {
    let mut taken: Vec<Taken> = Vec::new();
    let mut middles = Vec::with_capacity(outlines.len());
    for outline in outlines {
        let [node, rest] = outline.stretches();
        let touching = [node, rest]
            .into_iter()
            .zip(outline.widths)
            .filter_map(|((from, to), width)| Some(touch(&taken, from, to)? + width / 2.));
        let middle = touching.reduce(f64::max).unwrap_or(0.);
        middles.push(middle);
        for ((from, to), width) in [node, rest].into_iter().zip(outline.widths) {
            if to > from {
                let edge = middle + width / 2.;
                taken.retain(|old| old.from < from || old.to > to || old.edge > edge);
                taken.push(Taken { from, to, edge });
            }
        }
    }
    balance(outlines, &middles)
}

impl Outline {
    fn stretches(&self) -> [(f64, f64); 2] {
        let [node, rest] = self.lengths;
        [(0., node), (node, node + rest)]
    }

    fn half_width(&self) -> f64 {
        self.widths[0].max(self.widths[1]) / 2.
    }
}

/// The edge a new outline between `from` and `to` touches first.
fn touch(taken: &[Taken], from: f64, to: f64) -> Option<f64> {
    let meets = |old: &&Taken| from < old.to && (old.from < to || old.from <= from);
    let edges = taken.iter().filter(meets).map(|old| old.edge);
    edges.reduce(f64::max)
}

fn balance(outlines: &[Outline], middles: &[f64]) -> Packed {
    let sides = || outlines.iter().map(Outline::half_width).zip(middles);
    let Some(top) = sides().map(|(half, middle)| middle - half).reduce(f64::min) else {
        return Packed::default();
    };
    let bottom = sides().map(|(half, middle)| middle + half);
    let bottom = bottom.fold(top, f64::max);
    let mean = f64::midpoint(top, bottom);
    let lengths = outlines.iter().map(|outline| outline.lengths.iter().sum());
    Packed {
        middles: middles.iter().map(|middle| middle - mean).collect(),
        length: lengths.fold(0., f64::max),
        width: bottom - top,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn should_let_a_leaf_slip_under_a_broad_branch() {
        // given
        let leaf = Outline {
            lengths: [10., 0.],
            widths: [20., 0.],
        };
        let broad = Outline {
            lengths: [20., 30.],
            widths: [20., 100.],
        };
        // when
        let packed = pack(&[broad, leaf]);
        // then
        assert_eq!(packed.middles, [0., 20.]);
        assert_eq!((packed.length, packed.width), (50., 100.));
    }

    #[test]
    fn should_place_branches_around_their_middle() {
        // given
        let leaf = Outline {
            lengths: [10., 0.],
            widths: [20., 0.],
        };
        // when
        let packed = pack(&[leaf; 3]);
        // then
        assert_eq!(packed.middles, [-20., 0., 20.]);
        assert!(pack(&[]).middles.is_empty());
    }
}
