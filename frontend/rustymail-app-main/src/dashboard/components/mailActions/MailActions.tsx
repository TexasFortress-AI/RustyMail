// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. https://mozilla.org/MPL/2.0/
import { useState } from 'react';
import { skipToken, useQuery, useQueryClient } from '@tanstack/react-query';
import { CalendarDays, FileText, ListChecks, Sparkles } from 'lucide-react';
import type { AttachmentInfo } from '../../../types';
import { API_BASE_URL } from '../../../config/api';
import { authFetch } from '../../api/authFetch';
import { fetchMailText } from '../process/useProcessQueue';
import { plainText, EMPTY_FILTERS } from '../search/searchQuery';
import { useMailSearch } from '../search/useMailSearch';
import { messageKey, parsePlan, promptFor, localTime } from './planning';
import type { Kind, Plan, Source } from './planning';

type Bridge = { postMessage: (payload: Record<string, unknown>) => Promise<unknown> };
type Props = {
  email: {
    uid: number;
    message_id: string | null;
    subject: string | null;
    from_address: string | null;
    from_name: string | null;
    date: string | null;
    body_text: string | null;
  };
  folder: string;
  account: string;
  messageId: string;
  html: string;
  attachments: AttachmentInfo[];
};
type FileResult = { id: string; name: string; folder: string };
type Selected = Source & { key: string; account: string };
type Draft = {
  mode: 'local' | 'online';
  question: string;
  plan: Plan;
  related: Selected[];
  error: string;
  busy: string;
  asked: boolean;
  calendar: boolean;
  free: number | null;
  receipt: string;
  notice: string;
};
const blank = (): Draft => ({
  mode: 'local',
  question: '',
  plan: parsePlan('{}'),
  related: [],
  error: '',
  busy: '',
  asked: false,
  calendar: true,
  free: null,
  receipt: '',
  notice: '',
});
const input = 'w-full min-w-0 rounded-md border border-input bg-background px-2 py-1.5 text-sm';
const btn =
  'inline-flex items-center justify-center gap-1.5 rounded-md border px-2.5 py-1.5 text-sm font-medium hover:bg-muted disabled:opacity-50';
const primary = btn + ' bg-primary text-primary-foreground hover:bg-primary/90';
const labels = { meeting: 'Find a time', file: 'File a copy', task: 'Draft a task' };
const nameOf = (error: unknown) => (error instanceof Error ? error.message : String(error));
const maxBytes = 20 * 1024 * 1024;

async function readAttachment(account: string, id: string, attachment: AttachmentInfo) {
  if (!id || !attachment || attachment.size_bytes > maxBytes)
    throw new Error('Use Download for attachments larger than 20 MB.');
  const path = [id, attachment.filename].map(encodeURIComponent).join('/');
  const res = await authFetch(
    API_BASE_URL + '/dashboard/attachments/' + path + '?account_id=' + encodeURIComponent(account),
  );
  if (!res.ok) throw new Error('Could not read the attachment.');
  const blob = await res.blob();
  if (blob.size > maxBytes || !blob.size) throw new Error('Select a nonempty file under 20 MB.');
  return new Promise<string>((resolve, reject) => {
    const reader = new FileReader();
    reader.onload = () => resolve(String(reader.result).split(',')[1]);
    reader.onerror = () => reject(new Error('Could not read the attachment.'));
    reader.readAsDataURL(blob);
  });
}

export default function MailActions(props: Props) {
  const bridge = (window as Window & { webkit?: { messageHandlers?: { mailActions?: Bridge } } }).webkit
    ?.messageHandlers?.mailActions;
  if (!bridge) return null;
  return <Panel {...props} bridge={bridge} />;
}

type WithBridge = Props & { bridge: Bridge };
function Panel(props: WithBridge) {
  const { email, account, folder, attachments } = props;
  const identity = messageKey(account, folder, email.uid, email.message_id);
  const client = useQueryClient();
  const selection = ['mail-action-kind', identity];
  const { data: kind } = useQuery<Kind>({
    queryKey: selection,
    queryFn: skipToken,
    enabled: false,
    initialData: () =>
      attachments.length
        ? 'file'
        : /meeting|appointment|schedule|walkthrough|availability|meet\b/i.test(email.subject || '')
          ? 'meeting'
          : 'task',
  });
  const [fileIndex, setFileIndex] = useState(0);
  const file = attachments[fileIndex];
  return (
    <section
      className="space-y-3 rounded-xl border border-primary/15 bg-primary/5 p-3 text-sm"
      aria-label="Ask about this email"
    >
      <h3 className="flex items-center gap-2 font-semibold">
        <Sparkles size={16} /> Ask about this email
      </h3>
      <div className="flex flex-wrap gap-2">
        {(['meeting', 'file', 'task'] as Kind[]).map((k) => {
          const Icon = { meeting: CalendarDays, file: FileText, task: ListChecks }[k];
          if (k === 'file' && !attachments.length) return null;
          return (
            <button
              key={k}
              type="button"
              className={kind === k ? primary : btn}
              aria-pressed={kind === k}
              onClick={() => client.setQueryData(selection, k)}
            >
              <Icon size={15} />
              {labels[k]}
            </button>
          );
        })}
      </div>
      {kind === 'file' && (
        <label className="block">
          Attachment
          <select className={input} value={fileIndex} onChange={(e) => setFileIndex(+e.target.value)}>
            {attachments.map((a, i) => (
              <option key={i} value={i}>
                {a.filename}
              </option>
            ))}
          </select>
        </label>
      )}
      {kind && (kind !== 'file' || file) && (
        <Planner
          {...props}
          key={JSON.stringify([identity, kind, file?.filename])}
          kind={kind}
          file={file}
          identity={identity}
        />
      )}
      <SavedFiles bridge={props.bridge} />
    </section>
  );
}

function Planner({
  email,
  account,
  folder,
  messageId,
  html,
  identity,
  kind,
  file,
  bridge,
}: WithBridge & { kind: Kind; file?: AttachmentInfo; identity: string }) {
  const key = ['mail-action', identity, kind, kind === 'file' ? file?.filename : ''];
  const client = useQueryClient();
  const { data: d } = useQuery<Draft>({
    queryKey: key,
    queryFn: skipToken,
    initialData: blank,
    enabled: false,
    gcTime: 30 * 60 * 1000,
  });
  const [terms, setTerms] = useState('');
  const results = useMailSearch(terms, EMPTY_FILTERS);
  // Each async completion writes to its own message and action, even after navigation.
  const patch = (values: Partial<Draft>) =>
    client.setQueryData<Draft>(key, (old) => ({ ...(old || blank()), ...values }));
  const busy = Boolean(d.busy);
  async function run(label: string, fn: () => Promise<void>) {
    if (client.getQueryData<Draft>(key)?.busy) return;
    patch({ busy: label, error: '', notice: '' });
    try {
      await fn();
    } catch (e) {
      patch({ error: nameOf(e) });
    } finally {
      patch({ busy: '' });
    }
  }
  const p = d.plan;
  const meeting = kind === 'meeting',
    filing = kind === 'file';
  const edit = (change: Partial<Plan>) => patch({ plan: { ...p, ...change }, free: null });
  const source: Source = {
    subject: email.subject || '',
    from: email.from_address || email.from_name || '',
    date: email.date || '',
    text: email.body_text || new DOMParser().parseFromString(html, 'text/html').body.textContent || '',
  };
  const sourceList = [source, ...d.related];
  const schedule = (plan: Plan) => ({
    start: Date.parse(plan.start),
    end: Date.parse(plan.end),
    minutes: plan.minutes,
  });
  async function check(plan: Plan) {
    const times = schedule(plan);
    if (!Number.isFinite(times.start) || !Number.isFinite(times.end) || times.start >= times.end)
      throw new Error('Enter the proposed start and end before checking your calendar.');
    const free = await bridge.postMessage({ op: 'availability', ...times });
    if (typeof free !== 'number') throw new Error('Calendar unavailable.');
    patch({ free });
  }
  const ask = () =>
    run('Reviewing the selected messages…', async () => {
      const prompt = promptFor(kind, sourceList, file?.filename || '', d.question);
      const raw = await bridge.postMessage({ op: 'ask', mode: d.mode, prompt });
      const plan = parsePlan(String(raw));
      patch({ asked: true, plan, free: null, notice: 'Suggestion ready. Review before saving.' });
      if (meeting && d.calendar && plan.start && plan.end) await check(plan);
    });
  const save = () =>
    run('Waiting for confirmation…', async () => {
      if (!p.title.trim()) throw new Error('Give the suggestion a title first.');
      let result: unknown;
      if (meeting) {
        if (!d.calendar || !d.free) throw new Error('Check your calendar first.');
        result = await bridge.postMessage({
          op: 'hold',
          title: p.title,
          start: d.free,
          end: d.free + p.minutes * 60000,
          minutes: p.minutes,
        });
      } else if (filing) {
        if (!file) throw new Error('Select an attachment.');
        const bytes = await readAttachment(account, messageId, file);
        result = await bridge.postMessage({
          op: 'save',
          original: file.filename,
          name: p.title,
          folder: p.folder,
          bytes,
        });
      } else {
        result = await bridge.postMessage({
          op: 'task',
          title: p.title,
          due: p.due,
          account,
          folder,
          uid: email.uid,
        });
      }
      if (typeof result !== 'string' || !result)
        throw new Error('No receipt returned. Check the destination before retrying.');
      patch({ receipt: result, notice: '' });
    });
  const undo = () =>
    run('Waiting for confirmation…', async () => {
      await bridge.postMessage({
        op: meeting ? 'undoHold' : filing ? 'undoFile' : 'undoTask',
        id: d.receipt,
      });
      patch({
        receipt: '',
        free: null,
        notice: meeting ? 'Hold removed.' : filing ? 'Copy moved to Trash.' : 'Task completed in Todoist.',
      });
    });
  const invalidate = (values: Partial<Draft>) =>
    patch({ ...values, asked: false, free: null, notice: '', error: '' });
  return (
    <div className="space-y-2">
      <fieldset disabled={busy || Boolean(d.receipt)} className="min-w-0 space-y-2">
        <select
          className={input}
          aria-label="Agent"
          value={d.mode}
          onChange={(e) => invalidate({ mode: e.target.value === 'online' ? 'online' : 'local' })}
        >
          <option value="local">Local agent · Ollama</option>
          <option value="online">Online agent · Claude API</option>
        </select>
        {d.mode === 'online' && (
          <p className="text-xs">
            Review the exact text before sending it to Anthropic. API charges may apply. Calendar events and
            attachment bytes stay out of the prompt.
          </p>
        )}
        <input
          className={input}
          aria-label="Instructions for this email"
          placeholder="Add a question or instruction (optional)"
          value={d.question}
          onChange={(e) => invalidate({ question: e.target.value })}
        />
        <details>
          <summary className="cursor-pointer font-medium">
            Include related mail from other inboxes ({d.related.length})
          </summary>
          <input
            className={input + ' my-2'}
            type="search"
            placeholder="Search all synced accounts"
            value={terms}
            onChange={(e) => setTerms(e.target.value)}
          />
          {results.isError && <p>Mail search unavailable.</p>}
          {terms.trim() &&
            !results.isFetching &&
            !results.isPlaceholderData &&
            results.data?.conversations.slice(0, 8).map(({ top: hit }) => {
              const hitKey = messageKey(hit.account_id, hit.folder, hit.uid, hit.message_id);
              if (
                (hit.account_id === account && hit.folder === folder && hit.uid === email.uid) ||
                d.related.some((s) => s.key === hitKey)
              )
                return null;
              return (
                <button
                  type="button"
                  className="block w-full border-t py-2 text-left hover:underline"
                  key={hitKey}
                  disabled={d.related.length >= 4}
                  onClick={() =>
                    run('Reading source…', async () => {
                      const mail = await fetchMailText(hit.account_id, hit.folder, hit.uid);
                      if (!mail.body_text)
                        throw new Error('This message has no readable plain text. Select another.');
                      invalidate({
                        related: [
                          ...d.related,
                          {
                            key: hitKey,
                            account: hit.account_id,
                            from: hit.from_address || hit.from_name || '',
                            date: hit.date || '',
                            subject: plainText(hit.subject),
                            text: mail.body_text,
                          },
                        ],
                      });
                    })
                  }
                >
                  + {plainText(hit.subject)} · {hit.from_address} · {hit.folder}
                </button>
              );
            })}
        </details>
        {meeting && (
          <label className="flex items-center gap-2">
            <input
              type="checkbox"
              checked={d.calendar}
              onChange={(e) => patch({ calendar: e.target.checked, free: null })}
            />
            Check my Mac calendars for conflicts
          </label>
        )}
        <div className="flex flex-wrap gap-2">
          <button type="button" className={primary} onClick={ask}>
            <Sparkles size={14} />
            {d.asked ? 'Ask again' : 'Ask AI'} · {sourceList.length}{' '}
            {sourceList.length === 1 ? 'email' : 'emails'}
          </button>
          {!d.asked && (
            <button
              type="button"
              className={btn}
              onClick={() =>
                patch({
                  asked: true,
                  plan: { ...blank().plan, title: filing ? file?.filename || '' : source.subject },
                })
              }
            >
              Enter manually
            </button>
          )}
        </div>
      </fieldset>
      <div className="space-y-1 text-xs">
        {sourceList.map((s, i) => (
          <details key={i}>
            <summary className="cursor-pointer text-primary">
              {i + 1}. {s.subject || '(No subject)'} · {s.from}
            </summary>
            <p className="whitespace-pre-wrap break-words py-2">{s.text.slice(0, 5000)}</p>
            {i > 0 && !d.receipt && (
              <button
                type="button"
                disabled={busy}
                className={btn}
                onClick={() => invalidate({ related: d.related.filter((_, j) => j !== i - 1) })}
              >
                Remove from question
              </button>
            )}
          </details>
        ))}
      </div>
      {d.asked && (
        <fieldset className="min-w-0 space-y-2 border-t pt-2" disabled={busy || Boolean(d.receipt)}>
          <p className="whitespace-pre-wrap break-words">{p.reason}</p>
          <label className="block">
            {filing ? 'File name' : 'Title'}
            <input className={input} value={p.title} onChange={(e) => edit({ title: e.target.value })} />
          </label>
          {meeting ? (
            <>
              <div className="flex flex-wrap gap-2">
                <label>
                  From
                  <input
                    className={input}
                    type="datetime-local"
                    value={p.start}
                    onChange={(e) => edit({ start: e.target.value })}
                  />
                </label>
                <label>
                  Until
                  <input
                    className={input}
                    type="datetime-local"
                    value={p.end}
                    onChange={(e) => edit({ end: e.target.value })}
                  />
                </label>
                <label>
                  Minutes
                  <input
                    className={input}
                    type="number"
                    min="5"
                    max="1440"
                    value={p.minutes}
                    onChange={(e) => edit({ minutes: +e.target.value })}
                  />
                </label>
              </div>
              {d.calendar && (
                <button
                  type="button"
                  className={btn}
                  onClick={() => run('Checking calendar…', () => check(p))}
                >
                  Check availability
                </button>
              )}
              {d.free !== null && (
                <p className="font-medium">
                  Available {localTime(new Date(d.free)).replace('T', ' ')} · {p.minutes} minutes · no
                  invitations
                </p>
              )}
            </>
          ) : filing ? (
            <>
              <label className="block">
                Suggested subfolders
                <input
                  className={input}
                  value={p.folder}
                  onChange={(e) => edit({ folder: e.target.value })}
                />
              </label>
              <p className="text-xs">
                Choose a folder on your Mac or a synced drive in the Save dialog. Review the full path before
                saving. Clear the subfolder field to save directly.
              </p>
            </>
          ) : (
            <label className="block">
              Due date (optional)
              <input
                className={input}
                type="date"
                value={p.due}
                onChange={(e) => edit({ due: e.target.value })}
              />
            </label>
          )}
          {!d.receipt && (
            <button type="button" className={primary} disabled={meeting && !d.free} onClick={save}>
              {meeting ? 'Hold on calendar' : filing ? 'Choose folder and save…' : 'Add to Todoist'}
            </button>
          )}
        </fieldset>
      )}
      {d.receipt && (
        <div className="flex flex-wrap items-center gap-2">
          <strong>{meeting ? 'Time held' : filing ? 'Copy saved' : 'Added to Todoist'}</strong>
          <button type="button" className={btn} disabled={busy} onClick={undo}>
            {meeting ? 'Remove hold' : filing ? 'Trash copy' : 'Mark done'}
          </button>
          <button
            type="button"
            className={btn}
            disabled={busy}
            onClick={() => patch({ receipt: '', asked: false, free: null, notice: 'Previous action kept.' })}
          >
            New suggestion
          </button>
        </div>
      )}
      <p role="status" className="text-xs">
        {d.busy || d.notice}
      </p>
      {d.error && (
        <p role="alert" className="break-words text-destructive">
          {d.error}
        </p>
      )}
    </div>
  );
}

function SavedFiles({ bridge }: { bridge: Bridge }) {
  const [query, setQuery] = useState('');
  const [files, setFiles] = useState<FileResult[]>([]);
  const [status, setStatus] = useState('');
  async function request(op: string, id?: string) {
    try {
      const result = await bridge.postMessage({ op, id, query });
      if (op === 'files' && Array.isArray(result)) {
        setFiles(result);
        setStatus(result.length ? '' : 'No matching copies.');
      }
      if (op === 'forgetKeys') setStatus('Session keys cleared.');
    } catch (e) {
      setStatus(nameOf(e));
    }
  }
  return (
    <>
      <details className="border-t pt-2">
        <summary className="cursor-pointer font-medium">Search filed attachments</summary>
        <div className="my-2 flex flex-wrap gap-2">
          <input
            className={input}
            type="search"
            value={query}
            placeholder="File name, folder or PDF text"
            onChange={(e) => setQuery(e.target.value)}
            onKeyDown={(e) => {
              if (e.key === 'Enter') {
                e.preventDefault();
                void request('files');
              }
            }}
          />
          <button type="button" className={btn} onClick={() => request('files')}>
            Search files
          </button>
        </div>
        {files.map((file) => (
          <button
            type="button"
            key={file.id}
            className="block text-left text-primary hover:underline"
            onClick={() => request('reveal', file.id)}
          >
            {file.folder} / {file.name} ↗
          </button>
        ))}
      </details>
      <p role="status">{status}</p>
      <button
        type="button"
        className="mt-2 text-xs text-muted-foreground underline"
        onClick={() => request('forgetKeys')}
      >
        Clear this session’s API keys
      </button>
    </>
  );
}
