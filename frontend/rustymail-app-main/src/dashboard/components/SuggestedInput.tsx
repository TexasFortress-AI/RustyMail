// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

import { Input } from '../../components/ui/input';

interface SuggestedInputProps {
  id: string;
  value: string;
  onChange: (value: string) => void;
  /** A value worth accepting; shown as the hint while the field is empty. */
  suggestion: string | null;
  /** The hint when there is no suggestion. */
  placeholder?: string;
}

/** A field whose hint can be accepted: "Use <suggestion>", or Tab while empty.
 *  The hint alone never counts as a value: an empty field stays empty. */
export function SuggestedInput({ id, value, onChange, suggestion, placeholder }: SuggestedInputProps) {
  const empty = !value.trim();
  const offer = empty && suggestion ? suggestion : null;
  return (
    <div className="space-y-1">
      <Input
        id={id}
        value={value}
        placeholder={offer ?? placeholder}
        onChange={(e) => onChange(e.target.value)}
        onKeyDown={(e) => {
          if (e.key === 'Tab' && !e.shiftKey && offer) onChange(offer);
        }}
      />
      {offer && (
        <button
          type="button"
          className="text-xs text-primary underline-offset-2 hover:underline"
          onClick={() => onChange(offer)}
        >
          Use {offer}
        </button>
      )}
    </div>
  );
}
