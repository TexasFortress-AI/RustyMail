// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! A folder triage has never seen starts with recent mail, not its whole
//! history: a newly added account's first daily run must not walk years of
//! old mail. Later runs continue from the stopping point that run records.

use chrono::NaiveDate;
use rustymail::triage::scan::{plan_scan, scan_window};
use rustymail::triage::store::Watermark;

#[test]
fn a_never_triaged_folder_is_scanned_from_recent_mail_only() {
    // No stopping point yet: the first-run window applies.
    assert_eq!(scan_window(None, Some(30), false), Some(30));
    let today = NaiveDate::from_ymd_opt(2026, 11, 30).unwrap();
    let plan = plan_scan(None, 7, scan_window(None, Some(30), false), today);
    assert_eq!(plan.criteria, "SINCE 31-Oct-2026");
}

#[test]
fn a_folder_with_a_stopping_point_continues_from_it() {
    assert_eq!(scan_window(None, Some(30), true), None);
    let stored = Some(Watermark {
        uidvalidity: 7,
        last_uid: 500,
    });
    let today = NaiveDate::from_ymd_opt(2026, 11, 30).unwrap();
    let plan = plan_scan(stored, 7, scan_window(None, Some(30), true), today);
    assert_eq!(plan.criteria, "UID 501:*");
}

#[test]
fn since_days_wins_and_no_window_means_the_whole_folder() {
    assert_eq!(scan_window(Some(5), Some(30), true), Some(5));
    assert_eq!(scan_window(Some(5), Some(30), false), Some(5));
    // TRIAGE_FIRST_RUN_DAYS=0: the whole backlog, as before.
    assert_eq!(scan_window(None, None, false), None);
}
