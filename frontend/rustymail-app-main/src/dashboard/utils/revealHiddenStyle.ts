// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.
//
// An email can hide text from its reader with inline styles while an AI model
// reading the same email still sees it (and the text may be instructions to
// that model). Removing the hiding declarations shows the owner that text.
// The server drops the same declarations' text before a model reads an email
// (src/ai_text/visible_text.rs); keep the two lists in step.

/** Font sizes below these are unreadable: px/pt, em/rem, %. */
const TINY_FONT = { px: 2, pt: 2, em: 0.2, rem: 0.2, '%': 20 } as const;
const NEARLY_TRANSPARENT = 0.1;
const ZERO_SIZE_PROPERTIES = new Set(['height', 'max-height', 'width', 'max-width', 'line-height']);

function numberAndUnit(value: string): { size: number; unit: string } | null {
  const match = value.match(/^(-?[\d.]+)\s*([a-z%]*)$/);
  return match ? { size: Number(match[1]), unit: match[2] } : null;
}

function isTinyFont(value: string): boolean {
  const parsed = numberAndUnit(value);
  if (!parsed) return false;
  if (parsed.size === 0) return true;
  const limit = TINY_FONT[parsed.unit as keyof typeof TINY_FONT];
  return limit !== undefined && parsed.size < limit;
}

function isTransparentColor(value: string): boolean {
  if (value === 'transparent') return true;
  const alpha = value.match(/^rgba\([^)]*,\s*([\d.]+)\s*\)$/);
  return alpha !== null && Number(alpha[1]) === 0;
}

/** Whether one declaration hides the element's text. */
function hides(property: string, value: string): boolean {
  switch (property) {
    case 'display':
      return value === 'none';
    case 'visibility':
      return value === 'hidden' || value === 'collapse';
    case 'opacity':
      return Number(value) < NEARLY_TRANSPARENT;
    case 'font-size':
      return isTinyFont(value);
    case 'mso-hide':
      return value === 'all';
    case 'text-indent':
      return value.startsWith('-');
    case 'position':
      return value === 'absolute' || value === 'fixed';
    case 'clip':
    case 'clip-path':
      return true;
    case 'transform':
      return /scale[xy]?\(\s*0(\.0*)?\s*[,)]/.test(value);
    case 'color':
      return isTransparentColor(value);
    default:
      return ZERO_SIZE_PROPERTIES.has(property) && numberAndUnit(value)?.size === 0;
  }
}

/** The style with every declaration that hides text removed. */
export function revealHiddenStyle(style: string): string {
  return style
    .split(';')
    .map((part) => part.trim())
    .filter((part) => {
      if (!part) return false;
      const colon = part.indexOf(':');
      if (colon < 0) return true;
      const property = part.slice(0, colon).trim().toLowerCase();
      const value = part
        .slice(colon + 1)
        .replace(/!important/i, '')
        .trim()
        .toLowerCase();
      return !hides(property, value);
    })
    .join('; ');
}
