// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Keeps the Waiting-for and Tasks lists in step with the owner's Todo Tooling:
//! every open entry gets a card there, a tick on either side reaches the other, and
//! a card's title and due date are taken over when they are changed there. A card
//! dropped there closes its entry here, and is never completed from here.
//!
//! Off until Todo Tooling is connected, on the dashboard's Connect screen or by
//! the server's settings (see `connection`). Todo Tooling never sends anything
//! itself, and neither does this.

pub mod board;
pub mod connection;
pub mod http_board;
pub mod reconcile;

pub use board::{BoardError, Card, NewCard, TaskBoard};
pub use reconcile::{MirrorReport, TodoMirror};
