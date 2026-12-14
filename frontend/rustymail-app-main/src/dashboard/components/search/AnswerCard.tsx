// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

// Above the results of a question: a local model's answer from the best matching
// mails, each fact followed by the number of the mail it comes from.

import React, { useState } from 'react';
import { Loader2, Sparkles } from 'lucide-react';
import { useQuery } from '@tanstack/react-query';
import { API_BASE_URL } from '../../../config/api';
import { authFetch } from '../../api/authFetch';
import { answerParts } from './answerText';
import { plainText, senderLabel } from './searchQuery';
import type { MailAnswer, MailHit } from './searchTypes';

export const MAIL_ANSWER_QUERY_KEY = 'mail-answer';

interface AnswerCardProps {
  // The query string of the search the question was asked in.
  searchParams: string;
  onSourceChosen: (source: MailHit) => void;
}

async function fetchAnswer(searchParams: string): Promise<MailAnswer> {
  const response = await authFetch(`${API_BASE_URL}/dashboard/search/answer?${searchParams}`);
  if (!response.ok) {
    const problem = await response.json().catch(() => null);
    throw new Error(problem?.error ?? 'The question could not be answered');
  }
  return response.json();
}

// A shown mail the answer did not cite steps back, unless the model cited none at all.
const isDimmed = (answer: MailAnswer, number: number) =>
  answer.cited.length > 0 && !answer.cited.includes(number);

const AnswerCard: React.FC<AnswerCardProps> = ({ searchParams, onSourceChosen }) => {
  // The model only runs when asked to, and only for the search it was asked in.
  const [askedFor, setAskedFor] = useState<string | null>(null);
  const isAsked = askedFor === searchParams;
  const { data, error, isFetching } = useQuery<MailAnswer, Error>({
    queryKey: [MAIL_ANSWER_QUERY_KEY, searchParams],
    queryFn: () => fetchAnswer(searchParams),
    enabled: isAsked,
    staleTime: Infinity,
    retry: false,
  });

  return (
    <div className="border-b border-border bg-primary/5 px-3 py-2.5 text-sm" data-testid="answer-card">
      {!isAsked && (
        <button
          type="button"
          className="flex items-center gap-1.5 font-medium text-primary hover:underline"
          onClick={() => setAskedFor(searchParams)}
        >
          <Sparkles className="h-4 w-4" />
          Answer this from the mail found
        </button>
      )}
      {isAsked && isFetching && (
        <div className="flex items-center gap-2 text-muted-foreground">
          <Loader2 className="h-4 w-4 animate-spin" />
          Reading the best matches on this computer…
        </div>
      )}
      {isAsked && error && !isFetching && (
        <p className="text-destructive">
          No answer: {error.message}. The model that answers runs on this computer; choose one under
          Developer, Models.
        </p>
      )}
      {isAsked && data && !isFetching && (
        <>
          <p className="whitespace-pre-wrap">
            {answerParts(data.answer, data.sources.length).map((part, index) => {
              const cited = part.source === null ? undefined : data.sources[part.source - 1];
              return cited ? (
                <button
                  key={index}
                  type="button"
                  className="mx-0.5 rounded bg-primary/15 px-1 text-xs font-medium text-primary hover:bg-primary/25"
                  title={plainText(cited.subject)}
                  onClick={() => onSourceChosen(cited)}
                >
                  {part.text}
                </button>
              ) : (
                <React.Fragment key={index}>{part.text}</React.Fragment>
              );
            })}
          </p>
          <ol className="mt-2 space-y-0.5 text-xs text-muted-foreground">
            {data.sources.map((hit, index) => (
              <li key={hit.id} className={isDimmed(data, index + 1) ? 'opacity-60' : ''}>
                <button type="button" className="text-left hover:text-foreground" onClick={() => onSourceChosen(hit)}>
                  {index + 1}. {senderLabel(hit.from_name, hit.from_address)}: {plainText(hit.subject)}
                </button>
              </li>
            ))}
          </ol>
        </>
      )}
    </div>
  );
};

export default AnswerCard;
