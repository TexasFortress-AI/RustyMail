// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

import React from 'react';
import { useQuery } from '@tanstack/react-query';
import { useToast } from '@/hooks/use-toast';

type Action = 'reviewMoves' | 'setupClaude';
type Bridge = { postMessage: (request: { op: Action | 'suggestedMoveCount' }) => Promise<unknown> };
const bridge = () =>
  (window as Window & { webkit?: { messageHandlers?: { mailActions?: Bridge } } }).webkit?.messageHandlers?.mailActions;

// The native footer already reads the cache. Share its last count across both controls.
export function useSuggestedMoves() {
  const native = bridge();
  const { data } = useQuery({
    queryKey: ['native-suggested-moves'],
    enabled: !!native,
    retry: false,
    staleTime: 5000,
    refetchInterval: 15000,
    queryFn: async () => {
      const count = await native?.postMessage({ op: 'suggestedMoveCount' });
      return typeof count === 'number' && count > 0 ? count : 0;
    },
  });
  return native ? data ?? 0 : 0;
}

export function NativeTools({ action }: { action: Action }) {
  const { toast } = useToast();
  const count = useSuggestedMoves();
  const native = bridge();
  if (!native) return null;
  const open = async () => {
    try {
      await native.postMessage({ op: action });
    } catch {
      toast({ title: 'Couldn’t open this window', description: 'Try again from Local Mail.', variant: 'destructive' });
    }
  };
  if (action === 'setupClaude') {
    return <section className="rounded-lg border p-4 space-y-2">
      <h2 className="font-medium">Claude Code</h2>
      <p className="text-sm text-muted-foreground">
        Claude can search your mail and draft replies. What Claude reads goes to Anthropic.
        Opening settings won’t connect it.
      </p>
      <button type="button" className="text-sm text-primary hover:underline" onClick={open}>Set up Claude Code…</button>
    </section>;
  }
  return <button type="button" className="self-start text-sm py-1 text-primary hover:underline"
    title="Review suggestions across accounts. Opening the report won’t move mail." onClick={open}>
    {count ? `Review ${count} suggested ${count === 1 ? 'move' : 'moves'}` : 'Suggested moves…'}
  </button>;
}
