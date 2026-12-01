// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Folder paths from a LIST response, as the folder tree
//! (`list_folders_hierarchical`) holds them.

use super::types::Folder;

/// Every folder the server listed, selectable or not.
pub fn listed_paths(roots: &[Folder]) -> Vec<String> {
    roots
        .iter()
        .flat_map(Folder::flatten)
        .map(|folder| folder.full_path.clone())
        .collect()
}

/// The folders that can be opened. A `\Noselect` folder, such as Gmail's
/// "[Gmail]" container, holds no messages and refuses SELECT.
pub fn selectable_paths(roots: &[Folder]) -> Vec<String> {
    roots
        .iter()
        .flat_map(Folder::flatten)
        .filter(|folder| folder.selectable)
        .map(|folder| folder.full_path.clone())
        .collect()
}
