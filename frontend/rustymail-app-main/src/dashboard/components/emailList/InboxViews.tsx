// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
import React, { useState } from 'react';
import { Bell, Check, ChevronDown, ChevronLeft, ChevronRight, Clock3, Ellipsis, Layers, Newspaper, Users } from 'lucide-react';
import { DropdownMenu, DropdownMenuContent, DropdownMenuItem, DropdownMenuLabel, DropdownMenuSeparator, DropdownMenuTrigger } from '@/components/ui/dropdown-menu';
import { groups, type Group, type InboxView, type Section } from './inbox';

const labels = { people: 'People', notifications: 'Notifications', newsletters: 'Newsletters' };
const icons = { people: Users, notifications: Bell, newsletters: Newspaper };
const accents = { people: 'text-primary', notifications: 'text-sky-600 dark:text-sky-400', newsletters: 'text-amber-700 dark:text-amber-400' };

export function InboxSwitch({ view, choose }: { view: InboxView; choose: (view: InboxView) => void }) {
  return (
    <div className="flex items-center gap-2 border-b px-3 py-2 [container-type:inline-size]" role="group" aria-label="Inbox view">
      <div className="flex shrink-0 gap-0.5 rounded-lg bg-muted p-1">
        {(['classic', 'focus'] as const).map(mode => {
          const Icon = mode === 'classic' ? Clock3 : Layers;
          return (
            <button type="button" key={mode} aria-pressed={mode === view} onClick={() => choose(mode)}
              title={mode === 'classic' ? 'All inbox mail, newest first' : 'Group mail on this Mac without moving messages'}
              className={'inline-flex items-center gap-1.5 rounded-md px-3 py-1 text-sm font-medium focus-visible:ring-2 focus-visible:ring-ring ' +
                (mode === view ? 'bg-background text-foreground shadow-sm' : 'text-muted-foreground hover:text-foreground')}>
              <Icon aria-hidden className="h-4 w-4" />{mode === 'classic' ? 'Classic' : 'Focus'}
            </button>
          );
        })}
      </div>
      <span className="ml-auto hidden whitespace-nowrap text-xs text-muted-foreground [@container(min-width:19rem)]:inline">
        {view === 'classic' ? 'Newest first' : 'People first'}
      </span>
    </div>
  );
}

export function SenderMenu({ rule, setRule }: { rule?: Group; setRule: (group?: Group) => void }) {
  return (
    <span onClick={e => e.stopPropagation()} onDoubleClick={e => e.stopPropagation()}>
      <DropdownMenu>
        <DropdownMenuTrigger asChild>
          <button className="flex rounded p-0.5 hover:bg-primary/10" title="Group this sender" aria-label="Group this sender">
            <Ellipsis className="h-4 w-4" />
          </button>
        </DropdownMenuTrigger>
        <DropdownMenuContent align="end">
          <DropdownMenuLabel>Group this sender in Focus</DropdownMenuLabel>
          <DropdownMenuSeparator />
          {([...groups, undefined]).map(group => (
            <DropdownMenuItem key={group ?? 'auto'} onSelect={() => setRule(group)}>
              <Check className={'mr-2 h-4 w-4 ' + (group === rule ? '' : 'invisible')} />
              {group ? labels[group] : 'Automatic'}
            </DropdownMenuItem>
          ))}
          <p className="px-2 py-1 text-xs text-muted-foreground">This account only. No mail moves.</p>
        </DropdownMenuContent>
      </DropdownMenu>
    </span>
  );
}

interface FocusGroupProps {
  section: Section;
  filtering: boolean;
  go: (page: number) => void;
  children: React.ReactNode;
}

export function FocusGroup({ section, filtering, go, children }: FocusGroupProps) {
  const { group, page, page_count, count, emails } = section;
  const [open, setOpen] = useState(group === 'people' || filtering);
  const Icon = icons[group];
  const title = labels[group];
  const latest = emails[0];
  return (
    <section aria-label={title} className="border-b last:border-b-0">
      <div className="flex items-center bg-muted/40">
        <button type="button" onClick={() => setOpen(!open)} aria-expanded={open} disabled={!count}
          className="flex min-w-0 flex-1 items-center gap-2 px-3 py-2.5 text-left hover:bg-muted focus-visible:ring-inset focus-visible:ring-2 focus-visible:ring-ring">
          <Icon className={'h-4 w-4 shrink-0 ' + accents[group]} aria-hidden />
          <span className="text-sm font-semibold">{title}</span>
          <span className="rounded-full bg-muted px-2 text-xs tabular-nums text-muted-foreground">{count.toLocaleString()}</span>
          <ChevronDown aria-hidden className={'ml-auto h-4 w-4 shrink-0 text-muted-foreground ' + (!count ? 'invisible' : open ? '' : '-rotate-90')} />
        </button>
        {open && page_count > 1 && (
          <div className="mr-1 flex items-center text-xs tabular-nums text-muted-foreground">
            <button className="rounded p-1 hover:bg-muted disabled:opacity-30" disabled={page <= 1} onClick={() => go(page - 1)} aria-label={'Newer ' + title}><ChevronLeft className="h-4 w-4" /></button>
            {page}/{page_count}
            <button className="rounded p-1 hover:bg-muted disabled:opacity-30" disabled={page >= page_count} onClick={() => go(page + 1)} aria-label={'Older ' + title}><ChevronRight className="h-4 w-4" /></button>
          </div>
        )}
      </div>
      {open ? children : latest && (
        <button type="button" onClick={() => setOpen(true)} className="block w-full truncate px-3 pb-2 pt-1 text-left text-xs text-muted-foreground hover:text-foreground">
          <span className="font-medium text-foreground">{latest.from_name || latest.from_address}</span> · {latest.subject || '(No subject)'}
        </button>
      )}
    </section>
  );
}
