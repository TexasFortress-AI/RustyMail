// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

// An answer's text cut at its citations, so each "[2]" can be shown as a button
// that opens the mail it names.

export interface AnswerPart {
  text: string;
  // The number of the cited mail, or null for plain text.
  source: number | null;
}

const CITATION = /\[(\d+(?:\s*,\s*\d+)*)\]/g;

// Numbers that name no source stay as the text they were.
export function answerParts(answer: string, sourceCount: number): AnswerPart[] {
  const parts: AnswerPart[] = [];
  let textStart = 0;
  for (const match of answer.matchAll(CITATION)) {
    const numbers = match[1].split(',').map((number) => Number(number.trim()));
    if (!numbers.every((number) => number >= 1 && number <= sourceCount)) continue;
    if (match.index > textStart) parts.push({ text: answer.slice(textStart, match.index), source: null });
    for (const number of numbers) parts.push({ text: String(number), source: number });
    textStart = match.index + match[0].length;
  }
  if (textStart < answer.length) parts.push({ text: answer.slice(textStart), source: null });
  return parts;
}
