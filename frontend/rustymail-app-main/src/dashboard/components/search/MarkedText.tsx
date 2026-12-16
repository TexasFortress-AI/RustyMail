// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

// Text with its matched words highlighted.

import React from 'react';
import type { TextPart } from './searchTypes';

interface MarkedTextProps {
  parts: TextPart[];
}

const MarkedText: React.FC<MarkedTextProps> = ({ parts }) => (
  <>
    {parts.map((part, index) =>
      part.hit ? (
        <mark key={index} className="rounded-sm bg-primary/20 px-0.5 text-foreground">
          {part.text}
        </mark>
      ) : (
        <React.Fragment key={index}>{part.text}</React.Fragment>
      )
    )}
  </>
);

export default MarkedText;
