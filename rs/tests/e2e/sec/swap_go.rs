//! kit tab use (swap.rs has the office it runs in): a cell to GPT and back.
use crate::ctx::Ctx;

pub fn run(t: &mut Ctx) {
    super::swap::go(t);
}
