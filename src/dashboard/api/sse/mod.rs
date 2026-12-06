// Copyright (c) 2025 TexasFortress.AI
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

use crate::dashboard::services::clients::ClientManager;
use crate::dashboard::services::events::{DashboardEvent, EventBus};
use crate::dashboard::services::metrics::MetricsService;
use crate::dashboard::services::DashboardState;
use actix_web::web;
use actix_web::HttpRequest;
use actix_web_lab::sse::{self, Sse};
use chrono::Utc;
use futures_util::stream::Stream;
use futures_util::StreamExt;
use log::{debug, error, info, warn};
use serde_json::json;
use std::collections::{HashMap, HashSet, VecDeque};
use std::convert::Infallible;
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::{mpsc, RwLock};
use tokio::time::interval;
use tokio_stream::wrappers::{IntervalStream, ReceiverStream};
use uuid::Uuid;

mod broadcasts;
mod delivery;
mod handler;

pub use handler::*;

// Event type definitions for subscription filtering
#[derive(Debug, Clone, PartialEq, Eq, Hash, Default)]
pub enum EventType {
    Welcome,
    #[default]
    StatsUpdate,
    ClientConnected,
    ClientDisconnected,
    SystemAlert,
    ConfigurationUpdated,
    DashboardEvent,
}

impl EventType {
    pub fn from_string(s: &str) -> Option<Self> {
        match s {
            "welcome" => Some(EventType::Welcome),
            "stats_update" => Some(EventType::StatsUpdate),
            "client_connected" => Some(EventType::ClientConnected),
            "client_disconnected" => Some(EventType::ClientDisconnected),
            "system_alert" => Some(EventType::SystemAlert),
            "configuration_updated" => Some(EventType::ConfigurationUpdated),
            "dashboard_event" => Some(EventType::DashboardEvent),
            _ => None,
        }
    }

    pub fn to_string(&self) -> &'static str {
        match self {
            EventType::Welcome => "welcome",
            EventType::StatsUpdate => "stats_update",
            EventType::ClientConnected => "client_connected",
            EventType::ClientDisconnected => "client_disconnected",
            EventType::SystemAlert => "system_alert",
            EventType::ConfigurationUpdated => "configuration_updated",
            EventType::DashboardEvent => "dashboard_event",
        }
    }
}

// Default subscription: all events except welcome (which is sent once anyway)

// SSE Event data structure with ID for replay support
#[derive(Debug, Clone)]
pub struct SseEvent {
    pub id: String, // Event ID for reconnection support
    pub event_type: String,
    pub data: String,
    pub timestamp: chrono::DateTime<chrono::Utc>,
}

impl SseEvent {
    pub fn new(event_type: String, data: String) -> Self {
        Self {
            id: Uuid::new_v4().to_string(),
            event_type,
            data,
            timestamp: chrono::Utc::now(),
        }
    }

    pub fn new_with_id(id: String, event_type: String, data: String) -> Self {
        Self {
            id,
            event_type,
            data,
            timestamp: chrono::Utc::now(),
        }
    }
}

// SSE client information with subscription preferences
#[derive(Debug)]
struct SseClient {
    sender: mpsc::Sender<SseEvent>,
    subscriptions: HashSet<EventType>,
}

impl SseClient {
    pub fn new(sender: mpsc::Sender<SseEvent>) -> Self {
        // Default subscription: all event types except welcome (sent once on connection)
        let mut subscriptions = HashSet::new();
        subscriptions.insert(EventType::StatsUpdate);
        subscriptions.insert(EventType::ClientConnected);
        subscriptions.insert(EventType::ClientDisconnected);
        subscriptions.insert(EventType::SystemAlert);
        subscriptions.insert(EventType::ConfigurationUpdated);
        subscriptions.insert(EventType::DashboardEvent);

        Self {
            sender,
            subscriptions,
        }
    }

    #[allow(dead_code)]
    pub fn new_with_subscriptions(
        sender: mpsc::Sender<SseEvent>,
        subscriptions: HashSet<EventType>,
    ) -> Self {
        Self {
            sender,
            subscriptions,
        }
    }

    pub fn is_subscribed_to(&self, event_type: &EventType) -> bool {
        self.subscriptions.contains(event_type)
    }

    pub fn subscribe_to(&mut self, event_type: EventType) {
        self.subscriptions.insert(event_type);
    }

    pub fn unsubscribe_from(&mut self, event_type: &EventType) {
        self.subscriptions.remove(event_type);
    }

    #[allow(dead_code)]
    pub fn get_subscriptions(&self) -> &HashSet<EventType> {
        &self.subscriptions
    }
}

// Event store for replay functionality
#[derive(Debug, Clone)]
struct StoredEvent {
    event: SseEvent,
    // Store which clients have received this event (for targeted replay)
    delivered_to: HashSet<String>,
}

// Constants for event replay
const MAX_STORED_EVENTS: usize = 100; // Keep last 100 events
const EVENT_REPLAY_WINDOW: i64 = 300; // 5 minutes in seconds

// SSE Manager that keeps track of connected clients
pub struct SseManager {
    clients: Arc<RwLock<HashMap<String, SseClient>>>,
    metrics_service: Arc<MetricsService>,
    client_manager: Arc<ClientManager>,
    event_bus: Option<Arc<EventBus>>,
    // Event store for reconnection replay
    event_store: Arc<RwLock<VecDeque<StoredEvent>>>,
}

impl SseManager {
    pub fn new(metrics_service: Arc<MetricsService>, client_manager: Arc<ClientManager>) -> Self {
        Self {
            clients: Arc::new(RwLock::new(HashMap::new())),
            metrics_service,
            client_manager,
            event_bus: None,
            event_store: Arc::new(RwLock::new(VecDeque::new())),
        }
    }

    // Set the event bus for event integration
    pub fn set_event_bus(&mut self, event_bus: Arc<EventBus>) {
        self.event_bus = Some(event_bus);
    }

    // Get the current count of active SSE clients
    pub async fn get_active_client_count(&self) -> usize {
        self.clients.read().await.len()
    }

    // Register a new SSE client
    pub async fn register_client(&self, client_id: String, sender: mpsc::Sender<SseEvent>) {
        let count = {
            let mut clients = self.clients.write().await;
            clients.insert(client_id.clone(), SseClient::new(sender));
            clients.len()
        };
        self.metrics_service
            .set_active_dashboard_clients(count)
            .await;

        info!("New SSE client registered: {}", client_id);

        // Don't send welcome message from here anymore
        // // Send welcome message immediately
        // self.send_welcome_message(client_id, sender).await;
    }

    // Remove a client when they disconnect
    pub async fn remove_client(&self, client_id: &str) {
        let count = {
            let mut clients = self.clients.write().await;
            clients.remove(client_id);
            clients.len()
        };
        self.metrics_service
            .set_active_dashboard_clients(count)
            .await;
        info!("SSE client disconnected: {}", client_id);

        // Broadcast client disconnected event after dropping the clients write lock
        self.broadcast_client_disconnected(client_id).await;
    }

    // Update client subscription preferences
    pub async fn update_client_subscriptions(
        &self,
        client_id: &str,
        subscriptions: HashSet<EventType>,
    ) -> bool {
        let mut clients = self.clients.write().await;
        if let Some(client) = clients.get_mut(client_id) {
            client.subscriptions = subscriptions;
            info!(
                "Updated subscriptions for client {}: {:?}",
                client_id, client.subscriptions
            );
            true
        } else {
            warn!(
                "Tried to update subscriptions for non-existent client: {}",
                client_id
            );
            false
        }
    }

    // Add subscription for a client
    pub async fn subscribe_client_to_event(&self, client_id: &str, event_type: EventType) -> bool {
        let mut clients = self.clients.write().await;
        if let Some(client) = clients.get_mut(client_id) {
            client.subscribe_to(event_type.clone());
            info!("Client {} subscribed to {:?}", client_id, event_type);
            true
        } else {
            warn!("Tried to subscribe non-existent client: {}", client_id);
            false
        }
    }

    // Remove subscription for a client
    pub async fn unsubscribe_client_from_event(
        &self,
        client_id: &str,
        event_type: &EventType,
    ) -> bool {
        let mut clients = self.clients.write().await;
        if let Some(client) = clients.get_mut(client_id) {
            client.unsubscribe_from(event_type);
            info!("Client {} unsubscribed from {:?}", client_id, event_type);
            true
        } else {
            warn!("Tried to unsubscribe non-existent client: {}", client_id);
            false
        }
    }

    // Get client's current subscriptions
    pub async fn get_client_subscriptions(&self, client_id: &str) -> Option<HashSet<EventType>> {
        let clients = self.clients.read().await;
        clients
            .get(client_id)
            .map(|client| client.subscriptions.clone())
    }
}

// Make SseManager cloneable
impl Clone for SseManager {
    fn clone(&self) -> Self {
        Self {
            clients: Arc::clone(&self.clients),
            metrics_service: Arc::clone(&self.metrics_service),
            client_manager: Arc::clone(&self.client_manager),
            event_bus: self.event_bus.as_ref().map(Arc::clone),
            event_store: Arc::clone(&self.event_store),
        }
    }
}
