// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! One answer to one prepared conversation, without tools or chat history.

use super::provider::AiChatMessage;
use super::AiService;
use crate::api::errors::ApiError;

impl AiService {
    /// The selected provider's reply to `messages`. Refused, like every call that
    /// can carry mail, unless that provider runs on this machine.
    pub async fn generate_reply(&self, messages: &[AiChatMessage]) -> Result<String, ApiError> {
        self.provider_manager.generate_response(messages).await
    }
}
