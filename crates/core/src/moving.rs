//! Moving a studio between hosts: the ticket, where each side stands, and what one side tells the
//! other.

pub mod fault;
pub mod new_side;
pub mod old_side;
pub mod passed_on;
pub mod ticket;

pub use fault::{MoveFault, word_of_reason};
pub use new_side::{MoveReport, NewSide, NewState};
pub use old_side::{CLAIM_LASTS, No, OldSide, OldState, STOP_LASTS, TICKET_LASTS};
pub use passed_on::{PassedOn, Question, check_other, prove_other};
pub use ticket::{MoveTicket, is_good_origin};
