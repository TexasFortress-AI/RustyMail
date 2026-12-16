// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

// The description of a task and, folded away until asked for, its qualities:
// the planned day, flag, energy, estimate, tags and gain.

import React, { useState } from 'react';
import { ChevronDown, ChevronRight } from 'lucide-react';
import { ENERGIES, estimateProblem, type TaskDetailsDraft } from './taskDetails';
import type { Energy } from './processTypes';

const FIELD = 'w-full rounded-md border border-input bg-background px-2.5 text-sm outline-none focus-visible:ring-2 focus-visible:ring-ring';
const LINE = `h-8 ${FIELD}`;
const LABEL = 'block text-xs text-muted-foreground';

interface TaskDetailsFieldsProps {
  draft: TaskDetailsDraft;
  onChange: (draft: TaskDetailsDraft) => void;
}

const TaskDetailsFields: React.FC<TaskDetailsFieldsProps> = ({ draft, onChange }) => {
  const [isOpen, setIsOpen] = useState(false);
  const set = <K extends keyof TaskDetailsDraft>(key: K, value: TaskDetailsDraft[K]) => onChange({ ...draft, [key]: value });
  const wrongEstimate = estimateProblem(draft.estimate);
  const Arrow = isOpen ? ChevronDown : ChevronRight;
  return (
    <div className="space-y-2" data-testid="task-details">
      <textarea
        className={`${FIELD} min-h-[3.5rem] py-1.5`}
        placeholder="Description (optional)"
        aria-label="Description"
        value={draft.notes}
        onChange={(event) => set('notes', event.target.value)}
      />
      <button type="button" className="flex items-center gap-1 text-xs text-muted-foreground hover:text-foreground" aria-expanded={isOpen} onClick={() => setIsOpen(!isOpen)}>
        <Arrow className="h-3.5 w-3.5" />
        More: planned day, flag, energy, estimate, tags, gain
      </button>
      {isOpen && (
        <div className="grid grid-cols-2 gap-2 sm:grid-cols-4">
          <label className={LABEL}>
            Planned for
            <input className={LINE} type="date" aria-label="Planned for" value={draft.plannedOn} onChange={(event) => set('plannedOn', event.target.value)} />
          </label>
          <label className={LABEL}>
            Energy
            <select className={LINE} aria-label="Energy" value={draft.energy} onChange={(event) => set('energy', event.target.value as Energy | '')}>
              <option value="">Not set</option>
              {ENERGIES.map((energy) => (
                <option key={energy} value={energy}>
                  {energy[0].toUpperCase() + energy.slice(1)}
                </option>
              ))}
            </select>
          </label>
          <label className={LABEL}>
            Estimate (min)
            <input className={LINE} inputMode="numeric" aria-label="Estimate in minutes" value={draft.estimate} aria-invalid={wrongEstimate !== null} onChange={(event) => set('estimate', event.target.value)} />
          </label>
          <label className="flex items-end gap-2 pb-1.5 text-sm">
            <input type="checkbox" aria-label="Flagged" checked={draft.flagged} onChange={(event) => set('flagged', event.target.checked)} />
            Flagged
          </label>
          <label className={`${LABEL} col-span-2`}>
            Tags, separated by commas
            <input className={LINE} aria-label="Tags" value={draft.tags} onChange={(event) => set('tags', event.target.value)} />
          </label>
          <label className={`${LABEL} col-span-2`}>
            What do you gain by doing it?
            <input className={LINE} aria-label="What you gain by doing it" value={draft.gain} onChange={(event) => set('gain', event.target.value)} />
          </label>
          {wrongEstimate && <p className="col-span-full text-xs text-destructive">{wrongEstimate}</p>}
        </div>
      )}
    </div>
  );
};

export default TaskDetailsFields;
