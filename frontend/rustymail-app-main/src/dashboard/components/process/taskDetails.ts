// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

// What the owner types about a task beyond its title and dates: from the form's
// text to what the server takes, and back to words for showing it.

import type { CardQualities, Energy } from './processTypes';

export const ENERGIES: Energy[] = ['low', 'medium', 'high'];
const TAG_SEPARATOR = ',';
const MINUTES_IN_HOUR = 60;

// The form's fields, as typed.
export interface TaskDetailsDraft {
  notes: string;
  plannedOn: string;
  flagged: boolean;
  energy: Energy | '';
  // Minutes, as typed.
  estimate: string;
  // Separated by commas.
  tags: string;
  gain: string;
}

export const EMPTY_DETAILS: TaskDetailsDraft = {
  notes: '',
  plannedOn: '',
  flagged: false,
  energy: '',
  estimate: '',
  tags: '',
  gain: '',
};

export function tagsFrom(text: string): string[] {
  return text
    .split(TAG_SEPARATOR)
    .map((tag) => tag.trim())
    .filter((tag) => tag !== '');
}

// Why the estimate cannot be taken; null when it can, or when there is none.
export function estimateProblem(text: string): string | null {
  if (text.trim() === '') return null;
  const minutes = Number(text);
  return Number.isInteger(minutes) && minutes > 0 ? null : 'The estimate is a whole number of minutes.';
}

// What was set, leaving out everything left blank; undefined when nothing was.
export function qualitiesFrom(draft: TaskDetailsDraft): CardQualities | undefined {
  const qualities: CardQualities = {};
  if (draft.plannedOn) qualities.planned_on = draft.plannedOn;
  if (draft.flagged) qualities.flagged = true;
  if (draft.energy) qualities.energy = draft.energy;
  if (draft.estimate.trim() !== '' && estimateProblem(draft.estimate) === null) {
    qualities.estimate_minutes = Number(draft.estimate);
  }
  const tags = tagsFrom(draft.tags);
  if (tags.length > 0) qualities.tags = tags;
  if (draft.gain.trim()) qualities.gain = draft.gain.trim();
  return Object.keys(qualities).length > 0 ? qualities : undefined;
}

function estimateLabel(minutes: number): string {
  if (minutes < MINUTES_IN_HOUR) return `${minutes} min`;
  const rest = minutes % MINUTES_IN_HOUR;
  const hours = `${Math.floor(minutes / MINUTES_IN_HOUR)} h`;
  return rest === 0 ? hours : `${hours} ${rest} min`;
}

// The qualities in a few words each, for a row of labels. The gain is a
// sentence of its own and is not among them.
export function qualityLabels(qualities: CardQualities): string[] {
  const labels: string[] = [];
  if (qualities.flagged) labels.push('Flagged');
  if (qualities.planned_on) labels.push(`Planned ${qualities.planned_on}`);
  if (qualities.energy) labels.push(`${qualities.energy[0].toUpperCase()}${qualities.energy.slice(1)} energy`);
  if (qualities.estimate_minutes) labels.push(estimateLabel(qualities.estimate_minutes));
  for (const tag of qualities.tags ?? []) labels.push(`#${tag}`);
  return labels;
}
