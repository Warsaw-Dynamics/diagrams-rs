//! What the two families of railroad diagrams have in common.

/// Refuses brackets nested deeper than `limit`; `steps` says how deep each token goes in or out.
pub(super) fn check_depth(steps: impl Iterator<Item = isize>, limit: usize) -> Result<(), String> {
    let depths = steps.scan(0_usize, |depth, step| {
        *depth = depth.saturating_add_signed(step);
        Some(*depth)
    });
    let deepest = depths.max().unwrap_or(0);
    if deepest <= limit {
        return Ok(());
    }
    // The first depth that is too much is what the limit speaks of.
    Err(format!(
        "nesting depth value {} exceeds limit {limit}",
        limit + 1
    ))
}
