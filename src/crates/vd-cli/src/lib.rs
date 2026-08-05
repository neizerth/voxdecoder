//! Shared terminal UX primitives for VoxDecoder's CLI processes.

mod select;
mod table;

pub use select::{
    choose, choose_numbered, is_interactive_tty, run_select, select_on_terminal, ChooseError, Key,
    SelectOutcome,
};
pub use table::render_table;
