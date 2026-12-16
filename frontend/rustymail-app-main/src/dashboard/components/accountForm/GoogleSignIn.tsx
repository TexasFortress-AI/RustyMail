import { useState, type ReactNode } from 'react';
import { useQuery } from '@tanstack/react-query';
import { Loader2 } from 'lucide-react';
import { Button } from '../../../components/ui/button';
import { accountsApi } from '../../api/accounts';
import { googleSetup, type GoogleDraft } from './googleSetup';

interface Props {
  draft: GoogleDraft;
  busy: boolean;
  signIn: () => Promise<void>;
  notice: ReactNode;
}

export function GoogleSignIn({draft, busy, signIn, notice}: Props) {
  const status = useQuery({
    queryKey: ['oauth-status'],
    queryFn: () => accountsApi.getOAuthStatus(),
    retry: false,
    enabled: !busy,
  });
  const [choosing, setChoosing] = useState(false);
  const [error, setError] = useState(false);
  const setup = googleSetup();

  async function chooseFile() {
    if (!setup || choosing) return;
    setError(false);
    setChoosing(true);
    try {
      // On success the Mac app restarts its local service and restores this form.
      if (await setup.postMessage({action: 'choose', ...draft})) return;
    } catch {
      setError(true);
    }
    setChoosing(false);
  }

  if (status.isLoading) return <p role="status" className="text-sm">Checking Google sign-in…</p>;
  if (status.isError) return (
    <div className="text-sm text-center" role="alert">
      Couldn’t check Google sign-in.{' '}
      <button className="underline" type="button" onClick={() => status.refetch()}>Try again</button>
    </div>
  );

  if (!status.data?.google) return (
    <div className="space-y-2 rounded-lg border bg-muted/40 p-4 text-sm">
      <p className="font-medium">Google sign-in needs a one-time setup</p>
      <p className="text-muted-foreground">
        {setup ? 'Choose the Google setup file for Local Mail. We’ll keep your place while the app reconnects.'
          : 'Ask the person who installed Local Mail to enable Google sign-in. Then try again.'}
      </p>
      {setup ? (
        <>
          <Button type="button" disabled={choosing} onClick={chooseFile}>
            {choosing ? 'Setting up Google…' : 'Choose setup file…'}
          </Button>
          <details>
            <summary className="cursor-pointer">Where do I get the file?</summary>
            <p className="mt-2 text-muted-foreground">
              The person who set up Local Mail can provide it. If you manage the app, select its project in{' '}
              <a className="underline" href="https://console.cloud.google.com/auth/clients">Google Cloud</a>{' '}
              and download the Desktop app client as a JSON file.
            </p>
          </details>
          {error && <p role="alert">Couldn’t import that file. Check that it’s the Google setup file for Local Mail and try again.</p>}
        </>
      ) : <Button type="button" onClick={() => status.refetch()}>Try again</Button>}
    </div>
  );

  return (
    <div className="space-y-3 text-center">
      {busy ? (
        <div className="flex h-11 items-center justify-center gap-2 text-sm" role="status">
          <Loader2 aria-hidden className="h-4 w-4 animate-spin" /> Waiting for Google…
        </div>
      ) : (
        <button type="button" onClick={signIn}
          className="mx-auto flex rounded-full shadow-sm transition-shadow hover:shadow-md focus-visible:outline focus-visible:outline-2 focus-visible:outline-offset-4 focus-visible:outline-ring">
          {/* Official Google Identity artwork, bundled to avoid a request before sign-in. */}
          <img src="/sign-in-with-google.png" alt="" width="198" height="44" />
          <span className="sr-only">{draft.editing ? 'Reconnect with Google' : 'Sign in with Google'}</span>
        </button>
      )}
      {notice || (
        <p className="text-xs text-muted-foreground">
          Choose your primary account in the browser. Google will ask for full access to your mail.
        </p>
      )}
    </div>
  );
}
