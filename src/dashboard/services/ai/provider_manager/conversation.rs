// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Chat conversations kept in memory.

use super::*;

// Conversation context management
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConversationContext {
    pub id: String,
    pub messages: Vec<AiChatMessage>,
    pub metadata: serde_json::Value,
    pub created_at: chrono::DateTime<chrono::Utc>,
    pub updated_at: chrono::DateTime<chrono::Utc>,
    pub max_messages: usize,
}

impl ConversationContext {
    pub fn new(id: String) -> Self {
        let now = chrono::Utc::now();
        Self {
            id,
            messages: Vec::new(),
            metadata: serde_json::json!({}),
            created_at: now,
            updated_at: now,
            max_messages: 50, // Default max messages to keep in context
        }
    }

    pub fn add_message(&mut self, role: String, content: String) {
        self.messages.push(AiChatMessage { role, content });
        self.updated_at = chrono::Utc::now();

        // Automatically truncate if exceeding max messages
        if self.messages.len() > self.max_messages {
            let start = self.messages.len() - self.max_messages;
            self.messages = self.messages[start..].to_vec();
        }
    }

    pub fn get_messages(&self) -> &[AiChatMessage] {
        &self.messages
    }

    pub fn clear(&mut self) {
        self.messages.clear();
        self.updated_at = chrono::Utc::now();
    }

    pub fn set_max_messages(&mut self, max: usize) {
        self.max_messages = max;
        if self.messages.len() > max {
            let start = self.messages.len() - max;
            self.messages = self.messages[start..].to_vec();
        }
    }
}

// Context manager for handling multiple conversations
pub struct ConversationManager {
    contexts: Arc<RwLock<HashMap<String, ConversationContext>>>,
    max_conversations: usize,
}

impl Default for ConversationManager {
    fn default() -> Self {
        Self::new()
    }
}

impl ConversationManager {
    pub fn new() -> Self {
        Self {
            contexts: Arc::new(RwLock::new(HashMap::new())),
            max_conversations: 100, // Maximum number of conversations to keep
        }
    }

    pub async fn get_or_create(&self, id: String) -> ConversationContext {
        let mut contexts = self.contexts.write().await;

        // Clean up old conversations if at max capacity
        if contexts.len() >= self.max_conversations && !contexts.contains_key(&id) {
            self.cleanup_old_conversations(&mut contexts).await;
        }

        contexts
            .entry(id.clone())
            .or_insert_with(|| ConversationContext::new(id.clone()))
            .clone()
    }

    pub async fn update(&self, id: String, context: ConversationContext) {
        let mut contexts = self.contexts.write().await;
        contexts.insert(id, context);
    }

    pub async fn remove(&self, id: &str) -> Option<ConversationContext> {
        let mut contexts = self.contexts.write().await;
        contexts.remove(id)
    }

    pub async fn clear_all(&self) {
        let mut contexts = self.contexts.write().await;
        contexts.clear();
    }

    pub async fn list_conversations(&self) -> Vec<String> {
        let contexts = self.contexts.read().await;
        contexts.keys().cloned().collect()
    }

    // Clean up old conversations (keep most recent ones)
    async fn cleanup_old_conversations(&self, contexts: &mut HashMap<String, ConversationContext>) {
        let mut conversations: Vec<_> = contexts
            .iter()
            .map(|(id, ctx)| (id.clone(), ctx.updated_at))
            .collect();

        // Sort by updated_at (oldest first)
        conversations.sort_by_key(|(_, time)| *time);

        // Remove oldest conversations to make room
        let to_remove = conversations.len() / 4; // Remove 25% of oldest conversations
        for (id, _) in conversations.iter().take(to_remove) {
            contexts.remove(id);
            debug!("Removed old conversation: {}", id);
        }
    }
}
