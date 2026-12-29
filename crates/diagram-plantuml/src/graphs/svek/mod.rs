//! The graph PlantUML asks dot to lay out, and what it reads from the answer.
//! Follows PlantUML MIT svek. Copyright 2009-2024 Arnaud Roques.
mod frontier;
mod gather;
pub(crate) mod graph;
mod lay;
mod markup;
mod measure;
mod order;
pub(crate) mod plan;
pub(crate) mod solution;
mod solve;
mod write;

pub(crate) use lay::lay_out;
pub(crate) use order::pair_up;
pub(crate) use solve::settle;
