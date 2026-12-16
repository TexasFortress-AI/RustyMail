// Only non-secret form fields cross the native bridge. The setup file stays on the Mac.
export interface GoogleDraft {
  email: string;
  name: string;
  isDefault: boolean;
  editing: boolean;
}

interface GoogleSetup {
  postMessage(message: {action: 'resume'}): Promise<Partial<GoogleDraft>>;
  postMessage(message: {action: 'choose'} & GoogleDraft): Promise<boolean>;
}

export function googleSetup() {
  const host = window as Window & {webkit?: {messageHandlers?: {googleSetup?: GoogleSetup}}};
  return host.webkit?.messageHandlers?.googleSetup;
}
