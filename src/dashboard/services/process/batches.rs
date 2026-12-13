// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Mails that can be decided together: one group per sender, with the mail that
//! does not look like the rest of its group pointed out.

use super::{Batch, QueueItem};
use std::collections::HashMap;

/// A group has to be this large before one of its mails can be the odd one.
const MIN_GROUP_FOR_ODD_ONE: usize = 3;

/// A subject without the parts that change from mail to mail (numbers).
fn subject_shape(subject: &str) -> String {
    subject
        .to_lowercase()
        .split_whitespace()
        .filter(|word| !word.chars().any(|c| c.is_ascii_digit()))
        .collect::<Vec<_>>()
        .join(" ")
}

/// Marks the mails whose subject is unlike the subject most of the group shares.
/// A group without a shared subject has no odd one.
fn mark_odd_ones(items: &mut [QueueItem]) {
    if items.len() < MIN_GROUP_FOR_ODD_ONE {
        return;
    }
    let mut shapes: HashMap<String, usize> = HashMap::new();
    for item in items.iter() {
        *shapes.entry(subject_shape(&item.subject)).or_default() += 1;
    }
    let Some((usual, count)) = shapes.into_iter().max_by_key(|(_, count)| *count) else {
        return;
    };
    if count * 2 <= items.len() {
        return;
    }
    for item in items.iter_mut() {
        item.odd_one = subject_shape(&item.subject) != usual;
    }
}

/// Groups batch-lane mails by sender, largest group first. The group takes the
/// outcome and folders suggested for its newest mail.
pub fn into_batches(items: Vec<QueueItem>) -> Vec<Batch> {
    let mut order: Vec<String> = Vec::new();
    let mut groups: HashMap<String, Vec<QueueItem>> = HashMap::new();
    for item in items {
        let key = item.from_address.clone().unwrap_or_default().to_lowercase();
        if !groups.contains_key(&key) {
            order.push(key.clone());
        }
        groups.entry(key).or_default().push(item);
    }
    let mut batches: Vec<Batch> = order
        .into_iter()
        .filter_map(|key| groups.remove(&key).map(|items| (key, items)))
        .map(|(key, mut items)| {
            mark_odd_ones(&mut items);
            let newest = &items[0];
            Batch {
                label: newest.from_name.clone().unwrap_or_else(|| key.clone()),
                outcome: newest.outcome,
                folders: newest.folders.clone(),
                key,
                items,
            }
        })
        .collect();
    batches.sort_by_key(|batch| std::cmp::Reverse(batch.items.len()));
    batches
}
