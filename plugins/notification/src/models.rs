// Copyright 2019-2023 Tauri Programme within The Commons Conservancy
// SPDX-License-Identifier: Apache-2.0
// SPDX-License-Identifier: MIT

//! The model types (and their JSON representations) are defined by the
//! `platform-notification` core crate and re-exported here unchanged.

pub use platform_notification::{
    Action, ActionType, ActiveNotification, Attachment, Channel, ChannelBuilder, Importance,
    NotificationData, PendingNotification, Schedule, ScheduleEvery, ScheduleInterval, Visibility,
};
