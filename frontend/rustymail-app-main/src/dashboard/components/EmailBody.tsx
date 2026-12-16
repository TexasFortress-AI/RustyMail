// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

import React, { useState, useEffect, useMemo } from 'react';
import { API_BASE_URL } from '../../config/api';
import { Card, CardHeader, CardTitle, CardContent } from '../../components/ui/card';
import { Button } from '../../components/ui/button';
import { useAccount } from '../../contexts/AccountContext';
import { RefreshCw, Mail, Paperclip, Download, Archive, ChevronDown } from 'lucide-react';
import { format } from 'date-fns';
import { useToast } from '../../hooks/use-toast';
import type { AttachmentInfo, ListAttachmentsResponse } from '../../types';
import { EmailContext } from './EmailList';
import { NOT_IN_A_LIST } from './emailList/types';
import './EmailBody.css';
import ReaderTools from './ReaderTools';
import { sanitizeEmailHtml } from '../utils/sanitizeEmailHtml';
import { authFetch, downloadWithAuth } from '../api/authFetch';
import { useAuthenticatedImages } from '../hooks/useAuthenticatedImages';
import MailActions from './mailActions/MailActions';
import { SendMailDialog } from './SendMailDialog';

interface Email {
  id: number;
  uid: number;
  message_id: string | null;
  subject: string | null;
  from_address: string | null;
  from_name: string | null;
  to_addresses: string[];
  date: string | null;
  internal_date: string | null;
  flags: string[];
  body_text: string | null;
  body_html?: string | null;
}

interface EmailBodyProps {
  currentFolder: string;
  selectedEmailContext: EmailContext | undefined;
  onAttachmentsLoaded?: () => void;
  /** The account the mail is in, when it is not the one chosen in the top bar. */
  accountId?: string;
}

// A fresh reader for each real mailbox selection keeps late fetches, attachments
// and draft state from being displayed against another message.
const EmailBody: React.FC<EmailBodyProps> = props => {
  const { currentAccount } = useAccount();
  const key = JSON.stringify([props.accountId ?? currentAccount?.id, props.currentFolder,
    props.selectedEmailContext?.uid, props.selectedEmailContext?.message_id]);
  return <MessageReader key={key} {...props} />;
};

const MessageReader: React.FC<EmailBodyProps> = ({ currentFolder, selectedEmailContext, onAttachmentsLoaded, accountId }) => {
  const { currentAccount: chosenAccount, accounts } = useAccount();
  const currentAccount = accountId ? accounts.find((account) => account.id === accountId) : chosenAccount;
  const { toast } = useToast();
  const [email, setEmail] = useState<Email | null>(null);
  const [loading, setLoading] = useState(false);
  const [attachments, setAttachments] = useState<AttachmentInfo[]>([]);
  const [currentMessageId, setCurrentMessageId] = useState<string>('');
  const [loadingAttachments, setLoadingAttachments] = useState(true);
  const [viewMode, setViewMode] = useState<'html' | 'text'>('html');
  // Remote images stay off until shown, per email: the key names the email
  // they were shown for, so selecting another email hides them again.
  const imagesKey = `${currentAccount?.id}|${currentFolder}|${selectedEmailContext?.uid}`;
  const [imagesShownFor, setImagesShownFor] = useState<string | null>(null);
  const showImages = imagesShownFor === imagesKey;

  // Compose dialog state
  const [composeOpen, setComposeOpen] = useState(false);
  const [composeMode, setComposeMode] = useState<'compose' | 'reply' | 'forward'>('compose');

  const handleReply = () => {
    if (!email) return;
    setComposeMode('reply');
    setComposeOpen(true);
  };

  const handleForward = () => {
    if (!email) return;
    setComposeMode('forward');
    setComposeOpen(true);
  };

  useEffect(() => {
    const fetchEmail = async () => {
      if (!currentAccount || !selectedEmailContext) {
        setEmail(null);
        setAttachments([]);
        return;
      }

      setLoading(true);
      try {
        // Prefer UID lookup so deep links and list pagination stay correct
        const response = await authFetch(`${API_BASE_URL}/dashboard/mcp/execute`, {
          method: 'POST',
          headers: {
            'Content-Type': 'application/json',
          },
          body: JSON.stringify({
            tool: 'get_email_by_uid',
            parameters: {
              uid: selectedEmailContext.uid,
              folder: currentFolder,
              account_id: currentAccount.id,
            },
          }),
        });

        if (response.ok) {
          const result = await response.json();
          const fetched = result?.data ?? result;
          if (fetched && fetched.uid === selectedEmailContext.uid) {
            setEmail(fetched as Email);
          } else if (selectedEmailContext.index === NOT_IN_A_LIST) {
            setEmail(null);
          } else {
            // Fallback: legacy index-based list fetch
            const listResp = await authFetch(
              `${API_BASE_URL}/dashboard/emails?account_id=${encodeURIComponent(currentAccount.id)}&folder=${encodeURIComponent(currentFolder)}&limit=1&offset=${selectedEmailContext.index}`
            );
            if (listResp.ok) {
              const data = await listResp.json();
              setEmail(data.emails?.[0]?.uid === selectedEmailContext.uid ? data.emails[0] : null);
            } else {
              setEmail(null);
            }
          }
        } else {
          console.error('Failed to fetch email by uid');
          setEmail(null);
        }
      } catch (error) {
        console.error('Error fetching email:', error);
        setEmail(null);
      } finally {
        setLoading(false);
      }
    };

    fetchEmail();
  }, [currentAccount, selectedEmailContext, currentFolder]);

  // Fetch attachments when email is loaded
  useEffect(() => {
    const fetchAttachments = async () => {
      if (!currentAccount || !email) {
        setAttachments([]);
        setCurrentMessageId('');
        return;
      }

      setLoadingAttachments(true);
      try {
        const response = await authFetch(
          `${API_BASE_URL}/dashboard/attachments/list?account_id=${encodeURIComponent(currentAccount.id)}&folder=${encodeURIComponent(currentFolder)}&uid=${email.uid}`
        );

        if (response.ok) {
          const data: ListAttachmentsResponse = await response.json();
          setAttachments(data.attachments);
          setCurrentMessageId(data.message_id);

          // Notify parent that attachments were loaded so email list can update
          if (data.attachments.length > 0 && onAttachmentsLoaded) {
            onAttachmentsLoaded();
          }
        } else {
          console.error('Failed to fetch attachments');
          setAttachments([]);
          setCurrentMessageId('');
        }
      } catch (error) {
        console.error('Error fetching attachments:', error);
        setAttachments([]);
      } finally {
        setLoadingAttachments(false);
      }
    };

    fetchAttachments();
  }, [email, currentAccount, currentFolder]);

  const downloadAttachment = async (messageId: string, filename: string) => {
    if (!currentAccount) return;

    try {
      const url = `${API_BASE_URL}/dashboard/attachments/${encodeURIComponent(messageId)}/${encodeURIComponent(filename)}?account_id=${encodeURIComponent(currentAccount.id)}`;
      await downloadWithAuth(url, filename);
    } catch (error) {
      console.error('Error downloading attachment:', error);
      toast({
        title: "Download Failed",
        description: "Failed to download attachment",
        variant: "destructive",
      });
    }
  };

  const downloadAllAttachments = async () => {
    if (!currentAccount || !currentMessageId || attachments.length === 0) return;

    try {
      const url = `${API_BASE_URL}/dashboard/attachments/${encodeURIComponent(currentMessageId)}/zip?account_id=${encodeURIComponent(currentAccount.id)}`;
      await downloadWithAuth(url, 'attachments.zip');

      toast({
        title: "Download Started",
        description: `Downloading ${attachments.length} attachment(s) as ZIP`,
      });
    } catch (error) {
      console.error('Error downloading all attachments:', error);
      toast({
        title: "Download Failed",
        description: "Failed to download attachments",
        variant: "destructive",
      });
    }
  };

  const formatFileSize = (bytes: number): string => {
    if (bytes === 0) return '0 B';
    const k = 1024;
    const sizes = ['B', 'KB', 'MB', 'GB'];
    const i = Math.floor(Math.log(bytes) / Math.log(k));
    return `${Math.round((bytes / Math.pow(k, i)) * 100) / 100} ${sizes[i]}`;
  };

  const formatDate = (dateStr: string | null, internalDateStr: string | null) => {
    const dateToUse = dateStr || internalDateStr;
    if (!dateToUse) return 'No date';
    try {
      return format(new Date(dateToUse), 'MMM d, yyyy HH:mm');
    } catch {
      return dateToUse;
    }
  };

  const [htmlBodyElement, setHtmlBodyElement] = useState<HTMLDivElement | null>(null);
  const sanitizedHtml = useMemo(
    () =>
      email?.body_html
        ? sanitizeEmailHtml(email.body_html, {
            showImages,
            messageId: email.message_id || undefined,
            accountId: currentAccount?.id,
          })
        : '',
    [email, showImages, currentAccount?.id]
  );
  useAuthenticatedImages(htmlBodyElement, viewMode === 'html' ? sanitizedHtml : '');

  if (!currentAccount) {
    return (
      <Card className="h-full flex flex-col min-h-0 rounded-none border-0 shadow-none">
        <CardHeader>
          <CardTitle className="flex items-center gap-3">
            <Mail className="h-5 w-5" />
            Message
          </CardTitle>
        </CardHeader>
        <CardContent className="flex-1 flex items-center justify-center">
          <p className="text-muted-foreground">No account selected</p>
        </CardContent>
      </Card>
    );
  }

  if (!selectedEmailContext) {
    return (
      <Card className="h-full flex flex-col min-h-0 rounded-none border-0 shadow-none">
        <CardContent className="flex flex-1 flex-col items-center justify-center gap-3 p-6 text-center">
          <Mail aria-hidden className="h-9 w-9 text-muted-foreground" strokeWidth={1.4} />
          <p className="text-base font-medium">Select a message to read</p>
          {currentFolder.toUpperCase() === 'INBOX' && (
            <p className="max-w-xs text-sm leading-relaxed text-muted-foreground">
              Classic shows the newest mail first. Focus groups mail by type.
              Use the <strong>…</strong> menu in Focus to change a sender’s group.
            </p>
          )}
        </CardContent>
      </Card>
    );
  }

  if (loading) {
    return (
      <Card className="h-full flex flex-col min-h-0 rounded-none border-0 shadow-none">
        <CardHeader>
          <CardTitle className="flex items-center gap-3">
            <Mail className="h-5 w-5" />
            Message
          </CardTitle>
        </CardHeader>
        <CardContent className="flex-1 flex items-center justify-center">
          <RefreshCw className="h-8 w-8 animate-spin text-gray-400" />
        </CardContent>
      </Card>
    );
  }

  if (!email) {
    return (
      <Card className="h-full flex flex-col min-h-0 rounded-none border-0 shadow-none">
        <CardHeader>
          <CardTitle className="flex items-center gap-3">
            <Mail className="h-5 w-5" />
            Message
          </CardTitle>
        </CardHeader>
        <CardContent className="flex-1 flex items-center justify-center">
          <p className="text-muted-foreground">Email not found</p>
        </CardContent>
      </Card>
    );
  }

  const formatted = viewMode === 'html' && !!email.body_html;
  const subject = email.subject || '(No subject)';
  const from = email.from_name && email.from_address ? email.from_name + ' <' + email.from_address + '>'
    : email.from_name || email.from_address || 'Unknown sender';
  const to = email.to_addresses?.join(', ') || '';
  const date = formatDate(email.date, email.internal_date);
  return (
    <article className="message-reader h-full min-h-0 flex flex-col bg-background">
      <ReaderTools subject={subject} from={from} to={to} date={date} html={htmlBodyElement}
        text={email.body_text || ''} formatted={formatted}
        toggleFormat={email.body_html && email.body_text ? () => setViewMode(formatted ? 'text' : 'html') : undefined}
        showImages={formatted && !showImages && /<img\b/i.test(email.body_html || '') ? () => setImagesShownFor(imagesKey) : undefined}
        reply={handleReply} forward={handleForward} />
      <div className="flex-1 overflow-y-auto min-h-0">
        <header className="px-4 py-3">
          <h2 className="text-lg font-semibold leading-snug [overflow-wrap:anywhere]">{subject}</h2>
          <details className="group mt-1 text-sm">
            <summary className="flex cursor-pointer items-center gap-1 text-muted-foreground" title="Message details">
              <span className="min-w-0 truncate">{email.from_name || email.from_address || 'Unknown sender'}</span>
              <ChevronDown className="h-3.5 w-3.5 shrink-0 group-open:rotate-180" aria-hidden />
              <span className="ml-auto shrink-0 text-xs">{date}</span>
            </summary>
            <div className="mt-1 text-muted-foreground [overflow-wrap:anywhere]">
              <p>From: {from}</p>
              {to && <p>To: {to}</p>}
            </div>
          </details>
        </header>
        {formatted ? (
          <div ref={setHtmlBodyElement} className="email-html-content"
            dangerouslySetInnerHTML={{ __html: sanitizedHtml }} />
        ) : (
          <div className="reader-plain whitespace-pre-wrap border-t px-4 py-3 leading-relaxed [overflow-wrap:anywhere]">
            {email.body_text || 'No content'}
          </div>
        )}
        <div className="p-4">
        {/* Attachments Section */}
        {loadingAttachments ? (
          <div className="mb-4 flex items-center gap-2 text-sm text-muted-foreground">
            <RefreshCw className="h-4 w-4 animate-spin" />
            Loading attachments...
          </div>
        ) : attachments.length > 0 ? (
          <div className="mb-4 border-t pt-4">
            <div className="flex items-center justify-between mb-2">
              <h4 className="text-sm font-semibold flex items-center gap-2">
                <Paperclip className="h-4 w-4" />
                Attachments ({attachments.length})
              </h4>
              <Button
                size="sm"
                variant="outline"
                onClick={downloadAllAttachments}
              >
                <Archive className="h-4 w-4 mr-2" />
                Download All as ZIP
              </Button>
            </div>
            <div className="space-y-2">
              {attachments.map((attachment, index) => (
                <div
                  key={index}
                  className="flex items-center justify-between p-2 bg-muted/50 rounded border"
                >
                  <div className="flex items-center gap-2 flex-1 min-w-0">
                    <Paperclip className="h-4 w-4 text-muted-foreground flex-shrink-0" />
                    <div className="flex-1 min-w-0">
                      <div className="text-sm font-medium truncate">
                        {attachment.filename}
                      </div>
                      <div className="text-xs text-muted-foreground">
                        {formatFileSize(attachment.size_bytes)}
                        {attachment.content_type && ` • ${attachment.content_type}`}
                      </div>
                    </div>
                  </div>
                  <Button
                    size="sm"
                    variant="outline"
                    onClick={() => downloadAttachment(currentMessageId, attachment.filename)}
                  >
                    <Download className="h-4 w-4" />
                  </Button>
                </div>
              ))}
            </div>
          </div>
        ) : null}
        {!loadingAttachments && <MailActions email={email} account={currentAccount.id} folder={currentFolder}
          messageId={currentMessageId} attachments={attachments} html={sanitizedHtml} />}
        </div>
      </div>

      {/* Compose Email Dialog */}
      <SendMailDialog
        open={composeOpen}
        onOpenChange={setComposeOpen}
        accountEmail={currentAccount?.email_address}
        mode={composeMode}
        originalEmail={email ? {
          subject: email.subject,
          from_address: email.from_address,
          from_name: email.from_name,
          to_addresses: email.to_addresses,
          body_text: email.body_text,
        } : undefined}
        emailContext={email && selectedEmailContext ? {
          uid: email.uid,
          folder: currentFolder,
        } : undefined}
      />
    </article>
  );
};

export default EmailBody;
