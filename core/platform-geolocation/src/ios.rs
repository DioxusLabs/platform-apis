//! iOS implementation in pure Rust on top of `objc2-core-location`,
//! replacing the Swift `GeolocationPlugin` (no Swift or SwiftPM packaging
//! required).

use std::collections::HashMap;
use std::sync::{mpsc, Mutex};
use std::time::Duration;

use objc2::rc::Retained;
use objc2::runtime::ProtocolObject;
use objc2::{define_class, msg_send, AllocAnyThread};
use objc2_core_location::{
    CLAuthorizationStatus, CLLocation, CLLocationManager, CLLocationManagerDelegate,
};
use objc2_foundation::{NSArray, NSError, NSObject, NSObjectProtocol};
use platform_host::darwin::run_on_main_sync;
use platform_host::PermissionState;

use crate::models::*;
use crate::{Error, Result, WatchId};

type WatchCallback = Box<dyn Fn(WatchEvent) + Send + Sync + 'static>;
type PositionSender = mpsc::Sender<std::result::Result<Position, String>>;
type PermissionSender = mpsc::Sender<()>;

/// Cross-thread request state, mirroring the Swift plugin's
/// `positionRequests`/`permissionRequests`/`watcherChannels`.
struct State {
    position_requests: Vec<PositionSender>,
    permission_requests: Vec<PermissionSender>,
    watchers: Option<HashMap<u32, WatchCallback>>,
    is_updating: bool,
    next_watch_id: u32,
}

impl State {
    fn watchers(&self) -> impl Iterator<Item = &WatchCallback> {
        self.watchers.iter().flat_map(|watchers| watchers.values())
    }

    fn has_watchers(&self) -> bool {
        self.watchers.as_ref().is_some_and(|w| !w.is_empty())
    }
}

static STATE: Mutex<State> = Mutex::new(State {
    position_requests: Vec::new(),
    permission_requests: Vec::new(),
    watchers: None,
    is_updating: false,
    next_watch_id: 1,
});

define_class!(
    #[unsafe(super(NSObject))]
    #[name = "PlatformGeolocationDelegate"]
    struct Delegate;

    unsafe impl NSObjectProtocol for Delegate {}

    unsafe impl CLLocationManagerDelegate for Delegate {
        #[unsafe(method(locationManager:didUpdateLocations:))]
        fn location_manager_did_update_locations(
            &self,
            _manager: &CLLocationManager,
            locations: &NSArray<CLLocation>,
        ) {
            let last = locations.lastObject();
            let mut state = STATE.lock().unwrap();
            match last {
                Some(location) => {
                    let position = convert_location(&location);
                    for request in state.position_requests.drain(..) {
                        let _ = request.send(Ok(position.clone()));
                    }
                    for watcher in state.watchers() {
                        watcher(WatchEvent::Position(position.clone()));
                    }
                }
                None => {
                    let message = "Location service returned an empty Location array.";
                    for request in state.position_requests.drain(..) {
                        let _ = request.send(Err(message.to_string()));
                    }
                    for watcher in state.watchers() {
                        watcher(WatchEvent::Error(message.to_string()));
                    }
                }
            }
        }

        #[unsafe(method(locationManager:didFailWithError:))]
        fn location_manager_did_fail_with_error(
            &self,
            _manager: &CLLocationManager,
            error: &NSError,
        ) {
            let message = error.localizedDescription().to_string();
            let mut state = STATE.lock().unwrap();
            for request in state.position_requests.drain(..) {
                let _ = request.send(Err(message.clone()));
            }
            state.permission_requests.clear();
            for watcher in state.watchers() {
                watcher(WatchEvent::Error(message.clone()));
            }
        }

        #[unsafe(method(locationManagerDidChangeAuthorization:))]
        fn location_manager_did_change_authorization(&self, manager: &CLLocationManager) {
            let (has_position_requests, has_watchers, is_updating) = {
                let mut state = STATE.lock().unwrap();
                for request in state.permission_requests.drain(..) {
                    let _ = request.send(());
                }
                (
                    !state.position_requests.is_empty(),
                    state.has_watchers(),
                    state.is_updating,
                )
            };

            if has_position_requests {
                unsafe { manager.requestLocation() };
            }

            if has_watchers && !is_updating {
                unsafe { manager.startUpdatingLocation() };
                STATE.lock().unwrap().is_updating = true;
            }
        }
    }
);

impl Delegate {
    fn new() -> Retained<Self> {
        let this = Self::alloc().set_ivars(());
        unsafe { msg_send![super(this), init] }
    }
}

/// The `CLLocationManager` (and its delegate) must only be used from the
/// main thread; both live in a main-thread `thread_local`.
struct Manager {
    manager: Retained<CLLocationManager>,
    _delegate: Retained<Delegate>,
}

thread_local! {
    static MANAGER: Manager = {
        let manager = unsafe { CLLocationManager::new() };
        let delegate = Delegate::new();
        unsafe { manager.setDelegate(Some(ProtocolObject::from_ref(&*delegate))) };
        Manager {
            manager,
            _delegate: delegate,
        }
    };
}

fn with_manager<R: Send>(f: impl FnOnce(&CLLocationManager) -> R + Send) -> R {
    run_on_main_sync(move |_mtm| MANAGER.with(|m| f(&m.manager)))
}

fn convert_location(location: &CLLocation) -> Position {
    let coordinate = unsafe { location.coordinate() };
    let timestamp = unsafe { location.timestamp().timeIntervalSince1970() };
    Position {
        timestamp: (timestamp * 1000.0) as u64,
        coords: Coordinates {
            latitude: coordinate.latitude,
            longitude: coordinate.longitude,
            accuracy: unsafe { location.horizontalAccuracy() },
            altitude_accuracy: Some(unsafe { location.verticalAccuracy() }),
            altitude: Some(unsafe { location.altitude() }),
            speed: Some(unsafe { location.speed() }),
            heading: Some(unsafe { location.course() }),
        },
    }
}

fn set_accuracy(manager: &CLLocationManager, enable_high_accuracy: bool) {
    let accuracy = if enable_high_accuracy {
        unsafe { objc2_core_location::kCLLocationAccuracyBest }
    } else {
        unsafe { objc2_core_location::kCLLocationAccuracyKilometer }
    };
    unsafe { manager.setDesiredAccuracy(accuracy) };
}

fn authorization_status(manager: &CLLocationManager) -> CLAuthorizationStatus {
    unsafe { manager.authorizationStatus() }
}

fn status_to_permission_state(status: CLAuthorizationStatus) -> PermissionState {
    match status {
        CLAuthorizationStatus::NotDetermined => PermissionState::Prompt,
        CLAuthorizationStatus::Restricted | CLAuthorizationStatus::Denied => {
            PermissionState::Denied
        }
        CLAuthorizationStatus::AuthorizedAlways | CLAuthorizationStatus::AuthorizedWhenInUse => {
            PermissionState::Granted
        }
        _ => PermissionState::Prompt,
    }
}

pub fn get_current_position(options: PositionOptions) -> Result<Position> {
    let (sender, receiver) = mpsc::channel();
    STATE.lock().unwrap().position_requests.push(sender);

    with_manager(|manager| {
        set_accuracy(manager, options.enable_high_accuracy);
        if authorization_status(manager) == CLAuthorizationStatus::NotDetermined {
            unsafe { manager.requestWhenInUseAuthorization() };
        } else {
            unsafe { manager.requestLocation() };
        }
    });

    let timeout = if options.timeout > 0 {
        options.timeout as u64
    } else {
        10_000
    };
    let result = receiver
        .recv_timeout(Duration::from_millis(timeout + 1_000))
        .map_err(|_| Error::Timeout)?;
    result.map_err(Error::Platform)
}

pub fn watch_position(options: PositionOptions, callback: WatchCallback) -> Result<WatchId> {
    let id = {
        let mut state = STATE.lock().unwrap();
        let id = state.next_watch_id;
        state.next_watch_id += 1;
        state
            .watchers
            .get_or_insert_with(HashMap::new)
            .insert(id, callback);
        id
    };

    with_manager(|manager| {
        set_accuracy(manager, options.enable_high_accuracy);
        if authorization_status(manager) == CLAuthorizationStatus::NotDetermined {
            unsafe { manager.requestWhenInUseAuthorization() };
        } else {
            unsafe { manager.startUpdatingLocation() };
            STATE.lock().unwrap().is_updating = true;
        }
    });

    Ok(id)
}

pub fn clear_watch(id: WatchId) -> Result<()> {
    let stop = {
        let mut state = STATE.lock().unwrap();
        if let Some(watchers) = state.watchers.as_mut() {
            watchers.remove(&id);
        }
        !state.has_watchers()
    };

    if stop {
        with_manager(|manager| {
            unsafe { manager.stopUpdatingLocation() };
            STATE.lock().unwrap().is_updating = false;
        });
    }

    Ok(())
}

pub fn check_permissions() -> Result<PermissionStatus> {
    let enabled = with_manager(|manager| {
        #[allow(deprecated)]
        unsafe {
            manager.locationServicesEnabled()
        }
    });
    if !enabled {
        return Err(Error::Platform("Location services are not enabled.".into()));
    }

    let status = with_manager(authorization_status);
    let state = status_to_permission_state(status);

    Ok(PermissionStatus {
        location: state,
        coarse_location: state,
    })
}

pub async fn request_permissions(
    _permissions: Option<Vec<PermissionType>>,
) -> Result<PermissionStatus> {
    let (enabled, status) = with_manager(|manager| {
        #[allow(deprecated)]
        let enabled = unsafe { manager.locationServicesEnabled() };
        (enabled, authorization_status(manager))
    });
    if !enabled {
        return Err(Error::Platform("Location services are not enabled.".into()));
    }

    if status != CLAuthorizationStatus::NotDetermined {
        return check_permissions();
    }

    let (sender, receiver) = mpsc::channel();
    STATE.lock().unwrap().permission_requests.push(sender);

    with_manager(|manager| {
        unsafe { manager.requestWhenInUseAuthorization() };
    });

    // Wait (off the main thread) for the authorization change callback.
    let _ = receiver.recv();

    check_permissions()
}
