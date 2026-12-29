//! PlantUML's preprocessor: variables, functions, conditions, loops and includes.
//! Follows the MIT edition's net.sourceforge.plantuml.tim. Copyright 2009-2024 Arnaud Roques.
mod builtin;
mod date;
mod expression;
mod line;
mod machine;
mod program;
mod value;

pub(super) use machine::run;
