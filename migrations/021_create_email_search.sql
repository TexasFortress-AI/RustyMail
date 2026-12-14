-- Full-text search over the cached mail (ranked, as-you-type, every folder and account).
--
-- email_search holds one row per email (rowid = emails.id) with the text that is
-- searched. The server fills it, because the body of an HTML-only mail has to be
-- turned into plain text first and SQL cannot do that. Triggers only note which
-- emails need (re)indexing in email_search_queue; the server drains the queue.
--
-- The triggers test for the queue row themselves: an OR IGNORE inside a trigger is
-- overridden by the statement that fired it, and mail is cached with an upsert.
CREATE VIRTUAL TABLE email_search USING fts5(
    subject,
    sender,
    recipients,
    body,
    attachments,
    tokenize = "unicode61 remove_diacritics 2",
    prefix = '2 3 4'
);

CREATE TABLE email_search_queue (
    email_id INTEGER PRIMARY KEY
);

CREATE TRIGGER email_search_queue_new_email
    AFTER INSERT ON emails
    BEGIN
        INSERT INTO email_search_queue (email_id)
        SELECT NEW.id
        WHERE NOT EXISTS (SELECT 1 FROM email_search_queue WHERE email_id = NEW.id);
    END;

-- A body fetch rewrites every column, and a flag refresh rewrites none of these:
-- only a change to the searched text queues the email again.
CREATE TRIGGER email_search_queue_changed_email
    AFTER UPDATE OF subject, from_address, from_name, to_addresses, cc_addresses,
                    body_text, body_html, attachment_parts ON emails
    WHEN OLD.subject IS NOT NEW.subject
      OR OLD.from_address IS NOT NEW.from_address
      OR OLD.from_name IS NOT NEW.from_name
      OR OLD.to_addresses IS NOT NEW.to_addresses
      OR OLD.cc_addresses IS NOT NEW.cc_addresses
      OR OLD.body_text IS NOT NEW.body_text
      OR OLD.body_html IS NOT NEW.body_html
      OR OLD.attachment_parts IS NOT NEW.attachment_parts
    BEGIN
        INSERT INTO email_search_queue (email_id)
        SELECT NEW.id
        WHERE NOT EXISTS (SELECT 1 FROM email_search_queue WHERE email_id = NEW.id);
    END;

CREATE TRIGGER email_search_forget_email
    AFTER DELETE ON emails
    BEGIN
        DELETE FROM email_search WHERE rowid = OLD.id;
        DELETE FROM email_search_queue WHERE email_id = OLD.id;
    END;

-- Every email already cached is indexed the first time the server starts.
INSERT INTO email_search_queue (email_id) SELECT id FROM emails;
