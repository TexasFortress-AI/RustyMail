// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Unit tests of the REST API errors.

use super::*;

#[test]
fn test_error_codes() {
    assert_eq!(ApiError::Unauthorized.code(), "AUTH_REQUIRED");
    assert_eq!(
        ApiError::ValidationFailed {
            message: "test".to_string(),
            errors: vec![]
        }
        .code(),
        "VALIDATION_FAILED"
    );
    assert_eq!(
        ApiError::FolderNotFound {
            folder: "test".to_string()
        }
        .code(),
        "FOLDER_NOT_FOUND"
    );
}

#[test]
fn test_status_codes() {
    assert_eq!(
        ApiError::Unauthorized.status_code(),
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(
        ApiError::BadRequest {
            message: "test".to_string()
        }
        .status_code(),
        StatusCode::BAD_REQUEST
    );
    assert_eq!(
        ApiError::NotFound {
            resource: "test".to_string()
        }
        .status_code(),
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        ApiError::InternalError {
            message: "test".to_string()
        }
        .status_code(),
        StatusCode::INTERNAL_SERVER_ERROR
    );
    assert_eq!(
        ApiError::RateLimitExceeded {
            message: "test".to_string()
        }
        .status_code(),
        StatusCode::TOO_MANY_REQUESTS
    );
}

#[test]
fn test_suggestions() {
    let auth_error = ApiError::Unauthorized;
    assert!(auth_error.suggestions().is_some());
    assert!(!auth_error.suggestions().unwrap().is_empty());

    let rate_error = ApiError::RateLimitExceeded {
        message: "test".to_string(),
    };
    assert!(rate_error.suggestions().is_some());

    let internal_error = ApiError::InternalError {
        message: "test".to_string(),
    };
    assert!(internal_error.suggestions().is_none());
}
