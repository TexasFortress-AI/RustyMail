-- Working through the inbox: what the owner decided for each mail, the things that
-- now wait on someone or on the owner, and the folders the owner chose over a suggestion.

-- One row per mail the owner decided on. It is the move log: `from_folder` and
-- `to_folder` are what an undo needs, and the Message-ID finds the mail again.
CREATE TABLE IF NOT EXISTS mail_decisions (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    account_id TEXT NOT NULL,
    message_id TEXT,
    subject TEXT NOT NULL DEFAULT '',
    from_address TEXT,
    from_name TEXT,
    outcome TEXT NOT NULL,          -- file | respond | defer | delegate | forward | trash
    from_folder TEXT NOT NULL,
    from_uid INTEGER NOT NULL,
    to_folder TEXT,                 -- NULL: the mail stayed where it was
    batch_id TEXT,                  -- the same for every mail of one approved batch
    decided_at TIMESTAMP NOT NULL,  -- RFC 3339 UTC
    undone_at TIMESTAMP             -- set once the mail is back where it was
);

CREATE INDEX IF NOT EXISTS idx_mail_decisions_account_time
    ON mail_decisions (account_id, decided_at);
CREATE INDEX IF NOT EXISTS idx_mail_decisions_batch
    ON mail_decisions (batch_id);

-- What a decision leaves to keep track of: something a person owes the owner
-- ('waiting') or something the owner means to do ('task').
CREATE TABLE IF NOT EXISTS follow_ups (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    kind TEXT NOT NULL,             -- waiting | task
    title TEXT NOT NULL,
    person_name TEXT,               -- who it waits on
    person_address TEXT,
    due_on TEXT,                    -- YYYY-MM-DD
    account_id TEXT NOT NULL,
    message_id TEXT,                -- the mail it came from
    folder TEXT,                    -- where that mail was filed
    decision_id INTEGER REFERENCES mail_decisions (id) ON DELETE SET NULL,
    todo_task_id TEXT,              -- its card in Todo Tooling, once it has one
    todo_synced_at TIMESTAMP,
    created_at TIMESTAMP NOT NULL,
    done_at TIMESTAMP
);

CREATE INDEX IF NOT EXISTS idx_follow_ups_kind_open
    ON follow_ups (kind, done_at);

-- The folder the owner filed a sender's mail in when asked to remember it. It
-- leads the suggestions for that sender's next mail.
CREATE TABLE IF NOT EXISTS folder_habits (
    account_id TEXT NOT NULL,
    sender_address TEXT NOT NULL,   -- lower case
    folder TEXT NOT NULL,
    updated_at TIMESTAMP NOT NULL,
    PRIMARY KEY (account_id, sender_address)
);
