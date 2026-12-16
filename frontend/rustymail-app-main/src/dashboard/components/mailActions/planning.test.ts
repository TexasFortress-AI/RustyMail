import { test } from 'node:test';
import assert from 'node:assert/strict';
import { localTime, messageKey, parsePlan, promptFor } from './planning.ts';

test('separate answers even when different mailboxes share a UID', () => {
  const keys = [
    messageKey('A', 'inbox', 5, null),
    messageKey('B', 'inbox', 5, null),
    messageKey('A', 'sent', 5, null),
    messageKey('A', 'inbox', 5, 'new'),
  ];
  assert.equal(new Set(keys).size, 4);
});
test('local meeting window and dates are validated, not executed', () => {
  const p = parsePlan(
    '{"title":"Walkthrough","minutes":-3,"start":"2027-02-30T12:00","end":"2027-03-10T11:00","due":"2027-02-30","save":true}',
  );
  assert.equal(p.minutes, 30);
  assert.equal(p.start, '');
  assert.equal(p.due, '');
  assert.equal(p.end, '2027-03-10T11:00');
  assert(!('save' in p));
  assert.equal(localTime(new Date(2027, 1, 9, 8, 15)), '2027-02-09T08:15');
  assert.throws(() => parsePlan('not JSON'));
});
test('limits mail text, does not leak unrelated fields or calendar data', () => {
  const source = {
    from: 'Grace',
    subject: 'Cabin',
    text: 'oak'.repeat(5000),
    date: '2027-03-01',
    account: 'not included',
  };
  const p = promptFor('meeting', [source], 'private.pdf', 'Can we meet?');
  assert(p.includes('Grace'));
  assert(!p.includes('not included'));
  assert(!p.includes('private.pdf'));
  assert(p.length < 6500);
  assert(promptFor('file', [source], 'private.pdf', '').includes('private.pdf'));
});
