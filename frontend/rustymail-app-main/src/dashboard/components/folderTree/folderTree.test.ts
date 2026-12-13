// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

// Run with: node --test src/dashboard/components/folderTree/folderTree.test.ts
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { ancestorPaths, folderDelimiter, folderTree, visibleRows } from './folderTree.ts';
import type { FolderNode } from './folderTree.ts';

const folder = (name: string, unseen = 0) => ({ name, total_messages: unseen, unseen_messages: unseen });
const outline = (nodes: FolderNode[], depth = 0): string[] =>
  nodes.flatMap((node) => [`${'  '.repeat(depth)}${node.label}`, ...outline(node.children, depth + 1)]);

test('folder names become a tree, the inbox and the usual folders first', () => {
  const tree = folderTree([
    folder('Suppliers/Ready Mix'),
    folder('Trash'),
    folder('Jobs/2417 Hollis/Client'),
    folder('Jobs/2417 Hollis'),
    folder('Sent'),
    folder('Jobs'),
    folder('INBOX'),
    folder('Jobs/2398 Maple St'),
    folder('Accounting'),
  ]);
  assert.deepEqual(outline(tree), [
    'Inbox',
    'Sent',
    'Trash',
    'Accounting',
    'Jobs',
    '  2398 Maple St',
    '  2417 Hollis',
    '    Client',
    'Suppliers',
    '  Ready Mix',
  ]);
});

test('a level that is only part of other names is shown but is not a folder', () => {
  const [suppliers] = folderTree([folder('Suppliers/Ready Mix')]);
  assert.equal(suppliers.isFolder, false);
  assert.equal(suppliers.path, 'Suppliers');
  assert.equal(suppliers.children[0].isFolder, true);
  assert.equal(suppliers.children[0].path, 'Suppliers/Ready Mix');
});

test('unread mail counts for a folder and for everything under it', () => {
  const [jobs] = folderTree([folder('Jobs', 1), folder('Jobs/Hollis', 2), folder('Jobs/Hollis/Client', 4)]);
  assert.equal(jobs.unseen, 1);
  assert.equal(jobs.unseenWithin, 7);
  assert.equal(jobs.children[0].unseenWithin, 6);
});

test('dots separate the levels on a server that uses them', () => {
  assert.equal(folderDelimiter(['INBOX', 'INBOX.Sent', 'INBOX.Jobs.Hollis']), '.');
  assert.equal(folderDelimiter(['INBOX', 'Jobs/v1.2 plans']), '/');
  assert.equal(folderDelimiter(['INBOX']), '/');
  assert.deepEqual(outline(folderTree([folder('INBOX'), folder('INBOX.Jobs.Hollis'), folder('INBOX.Sent')])), [
    'Inbox',
    '  Sent',
    '  Jobs',
    '    Hollis',
  ]);
});

test('the folders above a folder are named outermost first', () => {
  assert.deepEqual(ancestorPaths('Jobs/2417 Hollis/Client', '/'), ['Jobs', 'Jobs/2417 Hollis']);
  assert.deepEqual(ancestorPaths('INBOX', '/'), []);
});

test('a collapsed folder hides what is inside it', () => {
  const tree = folderTree([folder('INBOX'), folder('Jobs/Hollis/Client'), folder('Legal')]);
  const shown = (collapsed: string[]) =>
    visibleRows(tree, new Set(collapsed)).map((row) => `${row.depth}:${row.node.label}`);
  assert.deepEqual(shown([]), ['0:Inbox', '0:Jobs', '1:Hollis', '2:Client', '0:Legal']);
  assert.deepEqual(shown(['Jobs/Hollis']), ['0:Inbox', '0:Jobs', '1:Hollis', '0:Legal']);
  assert.deepEqual(shown(['Jobs']), ['0:Inbox', '0:Jobs', '0:Legal']);
});
