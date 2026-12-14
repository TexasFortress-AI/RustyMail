// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

// The draggable bar between two panes that sit side by side.

import React from 'react';
import { GripVertical } from 'lucide-react';

interface ColumnSplitterProps {
  isResizing: boolean;
  onResizeStart: (e: React.MouseEvent) => void;
  className?: string;
}

const ColumnSplitter: React.FC<ColumnSplitterProps> = ({ isResizing, onResizeStart, className = '' }) => (
  <div
    className={`
      relative w-4 px-1 bg-muted/30 cursor-ew-resize flex items-center justify-center
      hover:bg-muted/50 transition-colors duration-150 select-none flex-shrink-0 ${className}
      ${isResizing ? 'bg-primary/20' : ''}
    `}
    onMouseDown={onResizeStart}
    title="Drag to resize panels"
  >
    <GripVertical className="h-4 w-4 text-muted-foreground pointer-events-none" />
  </div>
);

export default ColumnSplitter;
