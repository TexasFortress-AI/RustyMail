// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

// First, previous, next and last page buttons for the email list.

import React from 'react';
import { Button } from '../../../components/ui/button';
import { ChevronLeft, ChevronRight, ChevronsLeft, ChevronsRight } from 'lucide-react';

interface EmailPaginationProps {
  currentPage: number;
  setCurrentPage: React.Dispatch<React.SetStateAction<number>>;
  totalPages: number;
}

export const EmailPagination: React.FC<EmailPaginationProps> = ({
  currentPage,
  setCurrentPage,
  totalPages,
}) => {
  return (
    <div className="flex items-center justify-between px-2 py-1.5 border-t flex-shrink-0 [container-type:inline-size]">
      <div className="flex gap-1">
        <Button
          onClick={() => setCurrentPage(1)}
          disabled={currentPage === 1}
          size="sm"
          variant="outline"
          className="h-7 px-2 text-xs"
          title="First page"
        >
          <ChevronsLeft className="h-4 w-4" />
        </Button>
        <Button
          aria-label="Previous page"
          onClick={() => setCurrentPage(p => Math.max(1, p - 1))}
          disabled={currentPage === 1}
          size="sm"
          variant="outline"
          className="h-7 px-2 text-xs"
        >
          <ChevronLeft className="h-4 w-4 mr-1" />
          <span className="hidden [@container(min-width:21rem)]:inline">Previous</span>
        </Button>
      </div>
      <span className="text-xs text-muted-foreground whitespace-nowrap">
        Page {currentPage} of {totalPages}
      </span>
      <div className="flex gap-1">
        <Button
          aria-label="Next page"
          onClick={() => setCurrentPage(p => Math.min(totalPages, p + 1))}
          disabled={currentPage >= totalPages}
          size="sm"
          variant="outline"
          className="h-7 px-2 text-xs"
        >
          <span className="hidden [@container(min-width:21rem)]:inline">Next</span>
          <ChevronRight className="h-4 w-4 ml-1" />
        </Button>
        <Button
          onClick={() => setCurrentPage(totalPages)}
          disabled={currentPage >= totalPages}
          size="sm"
          variant="outline"
          className="h-7 px-2 text-xs"
          title="Last page"
        >
          <ChevronsRight className="h-4 w-4" />
        </Button>
      </div>
    </div>
  );
};
