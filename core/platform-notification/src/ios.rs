//! iOS implementation in pure Rust on top of `objc2-user-notifications`,
//! replacing the Swift `NotificationPlugin` (no Swift or SwiftPM packaging
//! required).
//!
//! Covers immediate notification delivery, permissions, and
//! pending/delivered notification management. Scheduling and action types
//! are not implemented yet.

use std::sync::mpsc;

use block2::RcBlock;
use objc2::rc::Retained;
use objc2::runtime::Bool;
use objc2_foundation::{NSArray, NSError, NSString};
use objc2_user_notifications::{
    UNAuthorizationOptions, UNAuthorizationStatus, UNMutableNotificationContent, UNNotification,
    UNNotificationRequest, UNNotificationSettings, UNUserNotificationCenter,
};

use crate::models::*;
use crate::{AppIdentity, Error, PermissionState, Result};

fn center() -> Retained<UNUserNotificationCenter> {
    unsafe { UNUserNotificationCenter::currentNotificationCenter() }
}

fn authorization_status() -> UNAuthorizationStatus {
    let (sender, receiver) = mpsc::channel();
    let block = RcBlock::new(
        move |settings: core::ptr::NonNull<UNNotificationSettings>| {
            let status = unsafe { settings.as_ref().authorizationStatus() };
            let _ = sender.send(status);
        },
    );
    unsafe { center().getNotificationSettingsWithCompletionHandler(&block) };
    receiver
        .recv()
        .unwrap_or(UNAuthorizationStatus::NotDetermined)
}

pub fn permission_state() -> Result<PermissionState> {
    Ok(match authorization_status() {
        UNAuthorizationStatus::NotDetermined => PermissionState::Prompt,
        UNAuthorizationStatus::Denied => PermissionState::Denied,
        _ => PermissionState::Granted,
    })
}

pub async fn request_permission() -> Result<PermissionState> {
    let (sender, receiver) = mpsc::channel();
    let block = RcBlock::new(move |granted: Bool, _error: *mut NSError| {
        let _ = sender.send(granted.as_bool());
    });
    let options = UNAuthorizationOptions::Alert
        | UNAuthorizationOptions::Sound
        | UNAuthorizationOptions::Badge;
    unsafe {
        center().requestAuthorizationWithOptions_completionHandler(options, &block);
    }
    let granted = receiver.recv().unwrap_or(false);
    Ok(if granted {
        PermissionState::Granted
    } else {
        PermissionState::Denied
    })
}

pub fn show(_identity: AppIdentity, data: NotificationData) -> Result<()> {
    if data.schedule.is_some() {
        return Err(Error::Platform(
            "Scheduled notifications are not supported by platform-notification on iOS yet.".into(),
        ));
    }

    let content = unsafe { UNMutableNotificationContent::new() };
    if let Some(title) = &data.title {
        unsafe { content.setTitle(&NSString::from_str(title)) };
    }
    if let Some(body) = &data.body {
        unsafe { content.setBody(&NSString::from_str(body)) };
    }
    if let Some(group) = &data.group {
        unsafe { content.setThreadIdentifier(&NSString::from_str(group)) };
    }

    let identifier = NSString::from_str(&data.id.to_string());
    let request = unsafe {
        UNNotificationRequest::requestWithIdentifier_content_trigger(&identifier, &content, None)
    };

    let (sender, receiver) = mpsc::channel();
    let block = RcBlock::new(move |error: *mut NSError| {
        let message = if error.is_null() {
            None
        } else {
            Some(unsafe { (*error).localizedDescription().to_string() })
        };
        let _ = sender.send(message);
    });
    unsafe {
        center().addNotificationRequest_withCompletionHandler(&request, Some(&block));
    }

    match receiver.recv() {
        Ok(Some(message)) => Err(Error::Platform(message)),
        _ => Ok(()),
    }
}

pub fn register_action_types(_types: Vec<ActionType>) -> Result<()> {
    // TODO: requires UNNotificationCategory registration and a delegate for
    // action events.
    Err(Error::UnsupportedOperation)
}

fn identifiers_array(ids: impl IntoIterator<Item = String>) -> Retained<NSArray<NSString>> {
    let identifiers: Vec<Retained<NSString>> =
        ids.into_iter().map(|id| NSString::from_str(&id)).collect();
    NSArray::from_retained_slice(&identifiers)
}

pub fn cancel(notifications: Vec<i32>) -> Result<()> {
    let identifiers = identifiers_array(notifications.into_iter().map(|id| id.to_string()));
    unsafe {
        center().removePendingNotificationRequestsWithIdentifiers(&identifiers);
    }
    Ok(())
}

pub fn cancel_all() -> Result<()> {
    unsafe { center().removeAllPendingNotificationRequests() };
    Ok(())
}

pub fn pending() -> Result<Vec<PendingNotification>> {
    let (sender, receiver) = mpsc::channel();
    let block = RcBlock::new(
        move |requests: core::ptr::NonNull<NSArray<UNNotificationRequest>>| {
            let mut pending = Vec::new();
            let requests = unsafe { requests.as_ref() };
            for i in 0..requests.count() {
                let request = requests.objectAtIndex(i);
                let content = unsafe { request.content() };
                let id = unsafe { request.identifier().to_string() }
                    .parse()
                    .unwrap_or(0);
                pending.push(serde_json::json!({
                    "id": id,
                    "title": unsafe { content.title().to_string() },
                    "body": unsafe { content.body().to_string() },
                    // No schedule support yet; report an immediate schedule.
                    "schedule": { "at": { "date": "1970-01-01T00:00:00Z" } },
                }));
            }
            let _ = sender.send(pending);
        },
    );
    unsafe { center().getPendingNotificationRequestsWithCompletionHandler(&block) };

    let pending = receiver.recv().unwrap_or_default();
    Ok(pending
        .into_iter()
        .filter_map(|value| serde_json::from_value(value).ok())
        .collect())
}

pub fn active() -> Result<Vec<ActiveNotification>> {
    let (sender, receiver) = mpsc::channel();
    let block = RcBlock::new(
        move |notifications: core::ptr::NonNull<NSArray<UNNotification>>| {
            let mut active = Vec::new();
            let notifications = unsafe { notifications.as_ref() };
            for i in 0..notifications.count() {
                let notification = notifications.objectAtIndex(i);
                let request = unsafe { notification.request() };
                let content = unsafe { request.content() };
                let id = unsafe { request.identifier().to_string() }
                    .parse()
                    .unwrap_or(0);
                active.push(serde_json::json!({
                    "id": id,
                    "title": unsafe { content.title().to_string() },
                    "body": unsafe { content.body().to_string() },
                }));
            }
            let _ = sender.send(active);
        },
    );
    unsafe { center().getDeliveredNotificationsWithCompletionHandler(&block) };

    let active = receiver.recv().unwrap_or_default();
    Ok(active
        .into_iter()
        .filter_map(|value| serde_json::from_value(value).ok())
        .collect())
}

pub fn remove_active(notifications: Vec<(i32, String)>) -> Result<()> {
    let identifiers = identifiers_array(notifications.into_iter().map(|(id, _tag)| id.to_string()));
    unsafe {
        center().removeDeliveredNotificationsWithIdentifiers(&identifiers);
    }
    Ok(())
}

pub fn remove_all_active() -> Result<()> {
    unsafe { center().removeAllDeliveredNotifications() };
    Ok(())
}

pub fn create_channel(_channel: Channel) -> Result<()> {
    Err(Error::UnsupportedOperation)
}

pub fn delete_channel(_id: &str) -> Result<()> {
    Err(Error::UnsupportedOperation)
}

pub fn list_channels() -> Result<Vec<Channel>> {
    Err(Error::UnsupportedOperation)
}
