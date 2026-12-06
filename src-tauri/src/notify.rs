//! Desktop notifications for server activity.
//!
//! The protocol servers only write to the activity log, so the monitor loop
//! watches that log and turns new events into notifications. Every category
//! is opt-in from Settings.

use fransfer_core::{ActivityEvent, AppSettings};
use tauri::{AppHandle, Manager};
use tauri_plugin_notification::NotificationExt;

use crate::state::AppState;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EventKind {
    Server,
    SignIn,
    Failure,
    Transfer,
}

impl EventKind {
    fn enabled(self, settings: &AppSettings) -> bool {
        match self {
            EventKind::Server => settings.notify_server_events,
            EventKind::SignIn => settings.notify_signins,
            EventKind::Failure => settings.notify_failures,
            EventKind::Transfer => settings.notify_transfers,
        }
    }

    fn title(self, server: Option<&str>) -> String {
        let server = server.unwrap_or("Fransfer");
        match self {
            EventKind::Server => format!("Fransfer · {server}"),
            EventKind::SignIn => format!("Sign in · {server}"),
            EventKind::Failure => format!("Connection failed · {server}"),
            EventKind::Transfer => format!("Transfer failed · {server}"),
        }
    }
}

/// Maps an activity message to a notification category. The wording is the
/// same one the protocol implementations use, so keep them in sync.
pub fn classify(event: &ActivityEvent) -> Option<EventKind> {
    let message = event.message.to_lowercase();

    if message.contains("server started")
        || message.contains("server stopped")
        || message.contains("sftp server stopped")
    {
        return Some(EventKind::Server);
    }

    if message.contains("logged in")
        || message.contains("authenticated over ssh")
        || message.contains("sftp session opened")
    {
        return Some(EventKind::SignIn);
    }

    if message.contains("failed login")
        || message.contains("login failed")
        || message.contains("authentication failed")
        || (message.contains("tls handshake") && message.contains("failed"))
        || message.contains("rejected by ip policy")
        || message.contains("connection limit reached")
        || message.contains("connection limit")
    {
        return Some(EventKind::Failure);
    }

    if (message.contains("download of") || message.contains("upload to"))
        && message.contains("failed")
    {
        return Some(EventKind::Transfer);
    }

    None
}

pub fn send(
    app: &AppHandle,
    title: &str,
    body: &str,
) -> Result<(), tauri_plugin_notification::Error> {
    app.notification()
        .builder()
        .title(title)
        .body(body)
        .show()
}

pub fn send_test(app: &AppHandle) -> Result<(), tauri_plugin_notification::Error> {
    send(
        app,
        "Fransfer",
        "Desktop notifications are working. Server events will appear here.",
    )
}

/// Sends a notification for `event` when its category is enabled. Reading the
/// settings per event is cheap (a single SQLite row) and keeps the monitor
/// loop simple.
pub fn maybe_notify(app: &AppHandle, event: &ActivityEvent) {
    let Some(state) = app.try_state::<AppState>() else {
        return;
    };
    let Some(kind) = classify(event) else {
        return;
    };
    let settings = state.store.get_settings().unwrap_or_default();
    if !kind.enabled(&settings) {
        return;
    }
    let title = kind.title(event.server_name.as_deref());
    if let Err(error) = send(app, &title, &event.message) {
        tracing::debug!("cannot show notification: {error}");
    }
}
