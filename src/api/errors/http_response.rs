// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! How an `ApiError` becomes an HTTP response.

use super::{ApiError, ErrorDetails, ErrorResponse};
use actix_web::{error::ResponseError, http::StatusCode, HttpResponse};

impl ResponseError for ApiError {
    fn status_code(&self) -> StatusCode {
        match self {
            // 400 Bad Request
            ApiError::BadRequest { .. }
            | ApiError::ValidationFailed { .. }
            | ApiError::InvalidQueryParam { .. }
            | ApiError::InvalidPathParam { .. }
            | ApiError::MissingField { .. }
            | ApiError::InvalidFieldValue { .. } => StatusCode::BAD_REQUEST,

            // 401 Unauthorized
            ApiError::Unauthorized | ApiError::InvalidApiKey { .. } | ApiError::ApiKeyExpired => {
                StatusCode::UNAUTHORIZED
            }

            // 403 Forbidden
            ApiError::Forbidden { .. } => StatusCode::FORBIDDEN,

            // 404 Not Found
            ApiError::NotFound { .. }
            | ApiError::FolderNotFound { .. }
            | ApiError::EmailNotFound { .. } => StatusCode::NOT_FOUND,

            // 405 Method Not Allowed
            ApiError::MethodNotAllowed { .. } => StatusCode::METHOD_NOT_ALLOWED,

            // 409 Conflict
            ApiError::Conflict { .. } => StatusCode::CONFLICT,

            // 410 Gone
            ApiError::Gone { .. } => StatusCode::GONE,

            // 413 Payload Too Large
            ApiError::PayloadTooLarge { .. } => StatusCode::PAYLOAD_TOO_LARGE,

            // 415 Unsupported Media Type
            ApiError::UnsupportedMediaType { .. } => StatusCode::UNSUPPORTED_MEDIA_TYPE,

            // 422 Unprocessable Entity
            ApiError::UnprocessableEntity { .. } => StatusCode::UNPROCESSABLE_ENTITY,

            // 429 Too Many Requests
            ApiError::RateLimitExceeded { .. } => StatusCode::TOO_MANY_REQUESTS,

            // 500 Internal Server Error
            ApiError::InternalError { .. }
            | ApiError::ImapConnection { .. }
            | ApiError::ImapOperation { .. }
            | ApiError::DatabaseError { .. } => StatusCode::INTERNAL_SERVER_ERROR,

            // 501 Not Implemented
            ApiError::NotImplemented { .. } => StatusCode::NOT_IMPLEMENTED,

            // 502 Bad Gateway
            ApiError::GatewayTimeout { .. } => StatusCode::BAD_GATEWAY,

            // 503 Service Unavailable
            ApiError::ServiceUnavailable { .. } => StatusCode::SERVICE_UNAVAILABLE,
        }
    }

    fn error_response(&self) -> HttpResponse {
        let status = self.status_code();

        // Log errors appropriately
        match status.as_u16() {
            400..=499 => log::warn!("Client error: {} ({})", self, status),
            500..=599 => log::error!("Server error: {} ({})", self, status),
            _ => log::info!("API response: {} ({})", self, status),
        }

        // Build error details
        let mut details = ErrorDetails {
            validation_errors: None,
            suggestions: self.suggestions(),
            help_links: self.help_links(),
        };

        // Add validation errors if present
        if let ApiError::ValidationFailed { errors, .. } = self {
            details.validation_errors = Some(errors.to_vec());
        }

        let error_response = ErrorResponse {
            code: self.code(),
            message: self.to_string(),
            details: if details.validation_errors.is_some()
                || details.suggestions.is_some()
                || details.help_links.is_some()
            {
                Some(details)
            } else {
                None
            },
            request_id: None, // TODO: Add request ID from middleware
            timestamp: chrono::Utc::now(),
        };

        HttpResponse::build(status).json(error_response)
    }
}
