// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Real integration tests for `src/dashboard/api/handlers/jobs.rs` and
//! `src/dashboard/services/event_integration.rs`.

use super::mcp_http::{cleanup_test_db, create_test_dashboard_state, setup_test_env};
use actix_web::{test, web, App};
use rustymail::dashboard::api::models::{ClientStatus, ClientType};
use rustymail::dashboard::api::routes;
use rustymail::dashboard::services::event_integration::{
    EventedClientManager, EventedConfigService,
};
use rustymail::dashboard::services::events::{ConfigSection, DashboardEvent};
use rustymail::dashboard::services::jobs::{
    JobPersistenceService, JobRecord, JobStatus, PersistedJob,
};
use rustymail::dashboard::services::DashboardState;
use serde_json::{json, Value};
use serial_test::serial;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tempfile::TempDir;

async fn next_event(
    sub: &mut rustymail::dashboard::services::events::Subscription,
) -> DashboardEvent {
    tokio::time::timeout(Duration::from_secs(1), sub.recv())
        .await
        .expect("expected event on bus within 1s")
        .expect("event bus channel closed")
}

const API_KEY: &str = "test-rustymail-key-2024";

fn state_with_persistence(base: &DashboardState) -> web::Data<DashboardState> {
    let pool = base.cache_service.db_pool.as_ref().unwrap().clone();
    let persistence = Arc::new(JobPersistenceService::new(pool));
    web::Data::new(DashboardState {
        client_manager: base.client_manager.clone(),
        metrics_service: base.metrics_service.clone(),
        cache_service: base.cache_service.clone(),
        config_service: base.config_service.clone(),
        ai_service: base.ai_service.clone(),
        email_service: base.email_service.clone(),
        sync_service: base.sync_service.clone(),
        account_service: base.account_service.clone(),
        smtp_service: base.smtp_service.clone(),
        outbox_queue_service: base.outbox_queue_service.clone(),
        sse_manager: base.sse_manager.clone(),
        event_bus: base.event_bus.clone(),
        health_service: base.health_service.clone(),
        config: base.config.clone(),
        imap_session_factory: base.imap_session_factory.clone(),
        jobs: base.jobs.clone(),
        job_persistence: Some(persistence),
        oauth_service: base.oauth_service.clone(),
    })
}

#[tokio::test]
#[serial]
async fn jobs_http_routes_persisted_lifecycle_pause_resume_cancel_delete_and_clear() {
    setup_test_env();
    let name = "jobs_http_persisted";
    let base = create_test_dashboard_state(name).await;
    let state = state_with_persistence(base.as_ref());
    let persistence = state.job_persistence.as_ref().unwrap();

    persistence
        .create_job(&PersistedJob::new(
            "job-run".into(),
            Some("Archive newsletters".into()),
            Some("a@example.test".into()),
        ))
        .await
        .unwrap();
    persistence
        .create_job(&PersistedJob::new(
            "job-done".into(),
            Some("Summarize inbox".into()),
            Some("a@example.test".into()),
        ))
        .await
        .unwrap();
    persistence
        .complete_job("job-done", &json!({"ok": true}))
        .await
        .unwrap();
    state.jobs.insert(
        "job-run".into(),
        JobRecord {
            job_id: "job-run".into(),
            status: JobStatus::Running,
            started_at: Instant::now(),
            instruction: Some("Archive newsletters".into()),
        },
    );

    let app = test::init_service(
        App::new()
            .app_data(state.clone())
            .configure(routes::configure),
    )
    .await;

    // GET /api/dashboard/jobs (persisted database source + status filter)
    let resp = test::call_service(
        &app,
        test::TestRequest::get()
            .uri("/api/dashboard/jobs?status=running&account_id=a@example.test")
            .insert_header(("X-API-Key", API_KEY))
            .to_request(),
    )
    .await;
    assert_eq!(resp.status(), 200);
    let body: Value = test::read_body_json(resp).await;
    assert_eq!(body["source"], "database");
    assert_eq!(body["jobs"].as_array().unwrap().len(), 1);
    assert_eq!(body["jobs"][0]["job_id"], "job-run");

    // GET /api/dashboard/jobs/{id} (200 for existing, 404 for unknown)
    let get_ok = test::call_service(
        &app,
        test::TestRequest::get()
            .uri("/api/dashboard/jobs/job-run")
            .insert_header(("X-API-Key", API_KEY))
            .to_request(),
    )
    .await;
    assert_eq!(get_ok.status(), 200);
    let get_404 = test::call_service(
        &app,
        test::TestRequest::get()
            .uri("/api/dashboard/jobs/does-not-exist")
            .insert_header(("X-API-Key", API_KEY))
            .to_request(),
    )
    .await;
    assert_eq!(get_404.status(), 404);

    // POST /jobs/pause -> 200; pausing again -> 400
    let pause1 = test::call_service(
        &app,
        test::TestRequest::post()
            .uri("/api/dashboard/jobs/pause")
            .insert_header(("X-API-Key", API_KEY))
            .set_json(json!({"job_id": "job-run"}))
            .to_request(),
    )
    .await;
    assert_eq!(pause1.status(), 200);
    let pause2 = test::call_service(
        &app,
        test::TestRequest::post()
            .uri("/api/dashboard/jobs/pause")
            .insert_header(("X-API-Key", API_KEY))
            .set_json(json!({"job_id": "job-run"}))
            .to_request(),
    )
    .await;
    assert_eq!(pause2.status(), 400);

    // POST /jobs/resume -> 200; resuming non-paused -> 400
    let resume1 = test::call_service(
        &app,
        test::TestRequest::post()
            .uri("/api/dashboard/jobs/resume")
            .insert_header(("X-API-Key", API_KEY))
            .set_json(json!({"job_id": "job-run"}))
            .to_request(),
    )
    .await;
    assert_eq!(resume1.status(), 200);
    let resume2 = test::call_service(
        &app,
        test::TestRequest::post()
            .uri("/api/dashboard/jobs/resume")
            .insert_header(("X-API-Key", API_KEY))
            .set_json(json!({"job_id": "job-run"}))
            .to_request(),
    )
    .await;
    assert_eq!(resume2.status(), 400);

    // POST /jobs/cancel -> 200 and updates in-memory DashMap to Failed
    let cancel = test::call_service(
        &app,
        test::TestRequest::post()
            .uri("/api/dashboard/jobs/cancel")
            .insert_header(("X-API-Key", API_KEY))
            .set_json(json!({"job_id": "job-run"}))
            .to_request(),
    )
    .await;
    assert_eq!(cancel.status(), 200);
    assert!(matches!(
        state.jobs.get("job-run").unwrap().status,
        JobStatus::Failed(_)
    ));

    // DELETE /jobs/finished clears both completed and cancelled jobs
    let clear = test::call_service(
        &app,
        test::TestRequest::delete()
            .uri("/api/dashboard/jobs/finished")
            .insert_header(("X-API-Key", API_KEY))
            .to_request(),
    )
    .await;
    assert_eq!(clear.status(), 200);
    let clear_body: Value = test::read_body_json(clear).await;
    assert_eq!(clear_body["deleted_count"], 2);
    assert!(state.jobs.is_empty());

    // DELETE /jobs/{id} removes single job
    persistence
        .create_job(&PersistedJob::new(
            "job-del".into(),
            Some("Temp".into()),
            None,
        ))
        .await
        .unwrap();
    let del = test::call_service(
        &app,
        test::TestRequest::delete()
            .uri("/api/dashboard/jobs/job-del")
            .insert_header(("X-API-Key", API_KEY))
            .to_request(),
    )
    .await;
    assert_eq!(del.status(), 200);
    assert!(persistence.get_job("job-del").await.unwrap().is_none());

    cleanup_test_db(name);
}

#[tokio::test]
#[serial]
async fn jobs_http_routes_in_memory_fallback_filters_by_status() {
    setup_test_env();
    let name = "jobs_http_memory";
    let state = create_test_dashboard_state(name).await;
    state.jobs.insert(
        "mem-1".into(),
        JobRecord {
            job_id: "mem-1".into(),
            status: JobStatus::Running,
            started_at: Instant::now(),
            instruction: Some("Running task".into()),
        },
    );
    state.jobs.insert(
        "mem-2".into(),
        JobRecord {
            job_id: "mem-2".into(),
            status: JobStatus::Completed(json!({"count": 3})),
            started_at: Instant::now(),
            instruction: Some("Done task".into()),
        },
    );

    let app = test::init_service(
        App::new()
            .app_data(state.clone())
            .configure(routes::configure),
    )
    .await;

    let resp = test::call_service(
        &app,
        test::TestRequest::get()
            .uri("/api/dashboard/jobs?status=completed")
            .insert_header(("X-API-Key", API_KEY))
            .to_request(),
    )
    .await;
    assert_eq!(resp.status(), 200);
    let body: Value = test::read_body_json(resp).await;
    assert_eq!(body["source"], "memory");
    assert_eq!(body["jobs"].as_array().unwrap().len(), 1);
    assert_eq!(body["jobs"][0]["instruction"], "Done task");

    let by_id = test::call_service(
        &app,
        test::TestRequest::get()
            .uri("/api/dashboard/jobs/mem-1")
            .insert_header(("X-API-Key", API_KEY))
            .to_request(),
    )
    .await;
    assert_eq!(by_id.status(), 200);

    cleanup_test_db(name);
}

#[tokio::test]
#[serial]
async fn evented_client_manager_and_config_service_publish_bus_events() {
    setup_test_env();
    let name = "event_integration_bus";
    let state = create_test_dashboard_state(name).await;
    let mut sub = state.event_bus.subscribe().await;

    // EventedClientManager: register -> status change -> remove
    let clients = EventedClientManager::new(state.client_manager.clone(), state.event_bus.clone());
    let cid = clients
        .register_client(
            ClientType::Sse,
            Some("127.0.0.1".into()),
            Some("test-agent".into()),
        )
        .await;
    assert!(matches!(
        next_event(&mut sub).await,
        DashboardEvent::ClientConnected { ref client_id, .. } if client_id == &cid
    ));

    clients.update_client_status(&cid, ClientStatus::Idle).await;
    assert!(matches!(
        next_event(&mut sub).await,
        DashboardEvent::ClientStatusChanged {
            ref client_id,
            old_status: ClientStatus::Active,
            new_status: ClientStatus::Idle,
            ..
        } if client_id == &cid
    ));

    clients.remove_client(&cid).await;
    assert!(matches!(
        next_event(&mut sub).await,
        DashboardEvent::ClientDisconnected { ref client_id, .. } if client_id == &cid
    ));

    // EventedConfigService: success emits ConfigurationUpdated, invalid emits ConfigurationError
    let cfg = EventedConfigService::new(state.config_service.clone(), state.event_bus.clone());
    cfg.update_imap_config("imap.example.test".into(), 993, "u".into(), "p".into())
        .await
        .expect("valid imap config");
    assert!(matches!(
        next_event(&mut sub).await,
        DashboardEvent::ConfigurationUpdated {
            section: ConfigSection::Imap,
            ..
        }
    ));

    assert!(cfg
        .update_imap_config("".into(), 0, "".into(), "".into())
        .await
        .is_err());
    assert!(matches!(
        next_event(&mut sub).await,
        DashboardEvent::ConfigurationError {
            section: ConfigSection::Imap,
            ..
        }
    ));

    cfg.update_rest_config(true, "127.0.0.1".into(), 9437)
        .await
        .expect("valid rest config");
    assert!(matches!(
        next_event(&mut sub).await,
        DashboardEvent::ConfigurationUpdated {
            section: ConfigSection::Rest,
            ..
        }
    ));
    assert!(cfg
        .update_rest_config(true, "127.0.0.1".into(), 0)
        .await
        .is_err());
    assert!(matches!(
        next_event(&mut sub).await,
        DashboardEvent::ConfigurationError {
            section: ConfigSection::Rest,
            ..
        }
    ));

    let valid_dir = TempDir::new().unwrap();
    cfg.update_dashboard_config(
        true,
        9439,
        Some(valid_dir.path().to_string_lossy().into_owned()),
    )
    .await
    .expect("valid dashboard config");
    assert!(matches!(
        next_event(&mut sub).await,
        DashboardEvent::ConfigurationUpdated {
            section: ConfigSection::Dashboard,
            ..
        }
    ));
    assert!(cfg.update_dashboard_config(true, 0, None).await.is_err());
    assert!(matches!(
        next_event(&mut sub).await,
        DashboardEvent::ConfigurationError {
            section: ConfigSection::Dashboard,
            ..
        }
    ));

    cleanup_test_db(name);
}
