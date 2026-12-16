// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

import React, { useEffect, useRef, useState } from 'react';
import { AppWindow, Code, FileText, Forward, Image, Maximize, Printer, Reply, type LucideIcon } from 'lucide-react';
import { useToast } from '@/hooks/use-toast';

type Mode = 'window' | 'fullscreen' | 'print';
type Bridge = { postMessage: (payload: Record<string, unknown>) => Promise<unknown> };
interface Props {
  subject: string;
  from: string;
  to: string;
  date: string;
  html: HTMLElement | null;
  text: string;
  formatted: boolean;
  toggleFormat?: () => void;
  showImages?: () => void;
  reply: () => void;
  forward: () => void;
}

// Copy only the sanitized message. Never request another image when opening or printing.
// Transfer already visible pixels when WebKit lets us read them, otherwise use alt text.
function snapshot(body: HTMLElement) {
  const copy = body.cloneNode(true) as HTMLElement;
  const originals = body.querySelectorAll('img');
  copy.querySelectorAll('img').forEach((img, i) => {
    const source = originals[i];
    img.removeAttribute('data-auth-src');
    img.removeAttribute('src');
    if (source.complete && source.naturalWidth && source.naturalHeight) {
      const canvas = document.createElement('canvas');
      const scale = Math.min(1, 1600 / Math.max(source.naturalWidth, source.naturalHeight));
      canvas.width = Math.max(1, Math.round(scale * source.naturalWidth));
      canvas.height = Math.max(1, Math.round(scale * source.naturalHeight));
      try {
        const context = canvas.getContext('2d');
        if (context) {
          context.drawImage(source, 0, 0, canvas.width, canvas.height);
          img.src = canvas.toDataURL();
          return;
        }
      } catch { /* External pixels are unavailable. Keep the label instead. */ }
    }
    img.replaceWith(document.createTextNode(img.alt || '[Image omitted]'));
  });
  return copy.innerHTML;
}

function Tool({ label, icon: Icon, run, disabled, always = false }: {
  label: string; icon: LucideIcon; run: () => void; disabled?: boolean; always?: boolean;
}) {
  return (
    <button type="button" title={label} aria-label={label} onClick={run} disabled={disabled}
      className="reader-tool inline-flex h-8 items-center justify-center gap-1.5 rounded-md px-2 text-sm text-muted-foreground hover:bg-muted hover:text-foreground focus-visible:ring-2 focus-visible:ring-ring disabled:opacity-40">
      <Icon aria-hidden className="h-4 w-4 shrink-0" />
      <span className={always ? 'reader-action-name' : 'reader-tool-name'}>{label}</span>
    </button>
  );
}

export default function ReaderTools(props: Props) {
  const bridge = (window as Window & { webkit?: { messageHandlers?: { mailActions?: Bridge } } }).webkit?.messageHandlers?.mailActions;
  const [busy, setBusy] = useState(false);
  const tools = useRef<HTMLDivElement>(null);
  const { toast } = useToast();
  const open = async (mode: Mode) => {
    if (!bridge || busy || (props.formatted && !props.html)) return;
    setBusy(true);
    try {
      const printText = props.formatted ? props.html?.innerText.trim() || props.text : props.text;
      if (mode === 'print' && !printText.trim()) {
        toast({ title: 'This message has no printable text.' });
        return;
      }
      await bridge.postMessage({ op: 'reader', mode, subject: props.subject, from: props.from,
        to: props.to, date: props.date, formatted: props.formatted, printText,
        content: mode === 'print' ? printText : props.formatted && props.html ? snapshot(props.html) : props.text });
    } catch {
      toast({ title: 'Couldn’t prepare the message', description: 'Try again, or switch to Plain text.', variant: 'destructive' });
    } finally {
      setBusy(false);
    }
  };

  useEffect(() => {
    if (!bridge) return;
    const onKey = (event: KeyboardEvent) => {
      if (!event.metaKey || event.key.toLowerCase() !== 'p' || event.shiftKey || event.altKey ||
          !tools.current?.getClientRects().length || document.querySelector('[role="dialog"]')) return;
      event.preventDefault();
      void open('print');
    };
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
  });

  const disabled = busy || (props.formatted && !props.html);
  return (
    <div role="group" aria-label="Message actions" ref={tools} className="reader-tools flex shrink-0 flex-wrap items-center gap-0.5 border-b px-2 py-1.5">
      <Tool icon={Reply} label="Reply" run={props.reply} />
      <Tool icon={Forward} label="Forward" run={props.forward} />
      {props.toggleFormat && <Tool icon={props.formatted ? FileText : Code} label={props.formatted ? 'Plain text' : 'HTML'} run={props.toggleFormat} />}
      {props.showImages && <Tool icon={Image} label="Show images" run={props.showImages} />}
      {bridge && <>
        <span className="flex-1" />
        <Tool icon={AppWindow} label="Pop out" run={() => open('window')} disabled={disabled} always />
        <Tool icon={Maximize} label="Full screen" run={() => open('fullscreen')} disabled={disabled} always />
        <Tool icon={Printer} label="Print" run={() => open('print')} disabled={disabled} always />
      </>}
    </div>
  );
}
