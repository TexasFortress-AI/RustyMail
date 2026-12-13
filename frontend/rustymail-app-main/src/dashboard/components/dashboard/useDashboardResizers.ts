// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

// The dashboard's four draggable splitters: their sizes, drag state and mouse handling.

import React, { useState, useEffect, useRef } from 'react';

// initialEmailListWidth: the mail list's share of the width, in percent, before any drag.
export function useDashboardResizers(initialEmailListWidth: number) {
  // Splitter state for Email tab (vertical - top/bottom)
  const [emailTopHeight, setEmailTopHeight] = useState(60); // percentage for top section
  const [isResizingEmail, setIsResizingEmail] = useState(false);
  const emailResizeStartRef = useRef({ clientY: 0, startTopHeight: 0, containerHeight: 0 });

  // Splitter state for Email top section (horizontal - EmailList/McpTools)
  const [emailListWidth, setEmailListWidth] = useState(initialEmailListWidth); // percentage for EmailList
  const [isResizingEmailTop, setIsResizingEmailTop] = useState(false);
  const emailTopResizeStartRef = useRef({ clientX: 0, startLeftWidth: 0, containerWidth: 0 });

  // Splitter state for System tab
  const [systemLeftWidth, setSystemLeftWidth] = useState(50); // percentage for left panel
  const [isResizingSystem, setIsResizingSystem] = useState(false);
  const systemResizeStartRef = useRef({ clientX: 0, startLeftWidth: 0, containerWidth: 0 });

  // Splitter state for Email bottom section (horizontal - Chatbot/McpTools)
  const [emailBottomChatbotWidth, setEmailBottomChatbotWidth] = useState(50); // percentage for Chatbot
  const [isResizingEmailBottom, setIsResizingEmailBottom] = useState(false);
  const emailBottomResizeStartRef = useRef({ clientX: 0, startLeftWidth: 0, containerWidth: 0 });

  // Handle Email tab vertical splitter resize
  const handleEmailResizeStart = (e: React.MouseEvent) => {
    e.preventDefault();
    const container = document.querySelector('[data-testid="email-tab-container"]') as HTMLElement;
    if (!container) return;

    const containerRect = container.getBoundingClientRect();
    setIsResizingEmail(true);
    emailResizeStartRef.current = {
      clientY: e.clientY,
      startTopHeight: emailTopHeight,
      containerHeight: containerRect.height
    };
  };

  useEffect(() => {
    const handleEmailMouseMove = (e: MouseEvent) => {
      if (!isResizingEmail) return;

      const container = document.querySelector('[data-testid="email-tab-container"]') as HTMLElement;
      if (!container) return;

      const containerRect = container.getBoundingClientRect();
      const deltaY = e.clientY - emailResizeStartRef.current.clientY;
      const deltaPercentage = (deltaY / containerRect.height) * 100;
      const newTopHeight = Math.max(20, Math.min(80, emailResizeStartRef.current.startTopHeight + deltaPercentage));
      setEmailTopHeight(newTopHeight);
    };

    const handleEmailMouseUp = () => {
      setIsResizingEmail(false);
    };

    if (isResizingEmail) {
      document.addEventListener('mousemove', handleEmailMouseMove);
      document.addEventListener('mouseup', handleEmailMouseUp);
      document.body.style.cursor = 'ns-resize';
      document.body.style.userSelect = 'none';
    } else {
      document.body.style.cursor = '';
      document.body.style.userSelect = '';
    }

    return () => {
      document.removeEventListener('mousemove', handleEmailMouseMove);
      document.removeEventListener('mouseup', handleEmailMouseUp);
      document.body.style.cursor = '';
      document.body.style.userSelect = '';
    };
  }, [isResizingEmail, emailTopHeight]);

  // Handle Email top section horizontal splitter resize
  const handleEmailTopResizeStart = (e: React.MouseEvent) => {
    e.preventDefault();
    const container = e.currentTarget.parentElement as HTMLElement;
    if (!container) return;

    const containerRect = container.getBoundingClientRect();
    setIsResizingEmailTop(true);
    emailTopResizeStartRef.current = {
      clientX: e.clientX,
      startLeftWidth: emailListWidth,
      containerWidth: containerRect.width
    };
  };

  useEffect(() => {
    const handleEmailTopMouseMove = (e: MouseEvent) => {
      if (!isResizingEmailTop) return;

      const deltaX = e.clientX - emailTopResizeStartRef.current.clientX;
      const deltaPercentage = (deltaX / emailTopResizeStartRef.current.containerWidth) * 100;
      const newLeftWidth = Math.max(30, Math.min(70, emailTopResizeStartRef.current.startLeftWidth + deltaPercentage));
      setEmailListWidth(newLeftWidth);
    };

    const handleEmailTopMouseUp = () => {
      setIsResizingEmailTop(false);
    };

    if (isResizingEmailTop) {
      document.addEventListener('mousemove', handleEmailTopMouseMove);
      document.addEventListener('mouseup', handleEmailTopMouseUp);
      document.body.style.cursor = 'ew-resize';
      document.body.style.userSelect = 'none';
    } else {
      document.body.style.cursor = '';
      document.body.style.userSelect = '';
    }

    return () => {
      document.removeEventListener('mousemove', handleEmailTopMouseMove);
      document.removeEventListener('mouseup', handleEmailTopMouseUp);
      document.body.style.cursor = '';
      document.body.style.userSelect = '';
    };
  }, [isResizingEmailTop]);

  // Handle System tab horizontal splitter resize
  const handleSystemResizeStart = (e: React.MouseEvent) => {
    e.preventDefault();
    const container = document.querySelector('[data-testid="system-tab-container"]') as HTMLElement;
    if (!container) return;

    const containerRect = container.getBoundingClientRect();
    setIsResizingSystem(true);
    systemResizeStartRef.current = {
      clientX: e.clientX,
      startLeftWidth: systemLeftWidth,
      containerWidth: containerRect.width
    };
  };

  useEffect(() => {
    const handleSystemMouseMove = (e: MouseEvent) => {
      if (!isResizingSystem) return;

      const container = document.querySelector('[data-testid="system-tab-container"]') as HTMLElement;
      if (!container) return;

      const containerRect = container.getBoundingClientRect();
      const deltaX = e.clientX - systemResizeStartRef.current.clientX;
      const deltaPercentage = (deltaX / containerRect.width) * 100;
      const newLeftWidth = Math.max(30, Math.min(70, systemResizeStartRef.current.startLeftWidth + deltaPercentage));
      setSystemLeftWidth(newLeftWidth);
    };

    const handleSystemMouseUp = () => {
      setIsResizingSystem(false);
    };

    if (isResizingSystem) {
      document.addEventListener('mousemove', handleSystemMouseMove);
      document.addEventListener('mouseup', handleSystemMouseUp);
      document.body.style.cursor = 'ew-resize';
      document.body.style.userSelect = 'none';
    } else {
      document.body.style.cursor = '';
      document.body.style.userSelect = '';
    }

    return () => {
      document.removeEventListener('mousemove', handleSystemMouseMove);
      document.removeEventListener('mouseup', handleSystemMouseUp);
      document.body.style.cursor = '';
      document.body.style.userSelect = '';
    };
  }, [isResizingSystem, systemLeftWidth]);

  // Handle Email bottom section horizontal splitter resize
  const handleEmailBottomResizeStart = (e: React.MouseEvent) => {
    e.preventDefault();
    const container = e.currentTarget.parentElement as HTMLElement;
    if (!container) return;

    const containerRect = container.getBoundingClientRect();
    setIsResizingEmailBottom(true);
    emailBottomResizeStartRef.current = {
      clientX: e.clientX,
      startLeftWidth: emailBottomChatbotWidth,
      containerWidth: containerRect.width
    };
  };

  useEffect(() => {
    const handleEmailBottomMouseMove = (e: MouseEvent) => {
      if (!isResizingEmailBottom) return;

      const deltaX = e.clientX - emailBottomResizeStartRef.current.clientX;
      const deltaPercentage = (deltaX / emailBottomResizeStartRef.current.containerWidth) * 100;
      const newLeftWidth = Math.max(30, Math.min(70, emailBottomResizeStartRef.current.startLeftWidth + deltaPercentage));
      setEmailBottomChatbotWidth(newLeftWidth);
    };

    const handleEmailBottomMouseUp = () => {
      setIsResizingEmailBottom(false);
    };

    if (isResizingEmailBottom) {
      document.addEventListener('mousemove', handleEmailBottomMouseMove);
      document.addEventListener('mouseup', handleEmailBottomMouseUp);
      document.body.style.cursor = 'ew-resize';
      document.body.style.userSelect = 'none';
    } else {
      document.body.style.cursor = '';
      document.body.style.userSelect = '';
    }

    return () => {
      document.removeEventListener('mousemove', handleEmailBottomMouseMove);
      document.removeEventListener('mouseup', handleEmailBottomMouseUp);
      document.body.style.cursor = '';
      document.body.style.userSelect = '';
    };
  }, [isResizingEmailBottom]);

  return {
    emailTopHeight,
    isResizingEmail,
    emailListWidth,
    isResizingEmailTop,
    isResizingSystem,
    emailBottomChatbotWidth,
    isResizingEmailBottom,
    handleEmailResizeStart,
    handleEmailTopResizeStart,
    handleSystemResizeStart,
    handleEmailBottomResizeStart,
  };
}
