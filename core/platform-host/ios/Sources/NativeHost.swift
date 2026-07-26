import Foundation
#if os(iOS)
import UIKit
#endif

/// Minimal app-delegate forwarding host for the `platform-*` core crates.
///
/// iOS has no Activity equivalent: permission prompts are handled by the
/// system frameworks themselves (e.g. `CLLocationManager`), so this type only
/// provides forwarding entry points for app-delegate events that plugins may
/// care about (openURL, foreground/background transitions).
public final class NativeHost {
    public static let shared = NativeHost()

    public protocol Listener: AnyObject {
        func onOpenUrl(_ url: URL)
        func onEnterForeground()
        func onEnterBackground()
    }

    private var listeners: [Listener] = []
    private let lock = NSLock()

    private init() {}

    public func addListener(_ listener: Listener) {
        lock.lock()
        defer { lock.unlock() }
        listeners.append(listener)
    }

    public func removeListener(_ listener: Listener) {
        lock.lock()
        defer { lock.unlock() }
        listeners.removeAll { $0 === listener }
    }

    private func snapshot() -> [Listener] {
        lock.lock()
        defer { lock.unlock() }
        return listeners
    }

    // Forwarding entry points; call these from the app delegate.

    public func onOpenUrl(_ url: URL) {
        for listener in snapshot() { listener.onOpenUrl(url) }
    }

    public func onEnterForeground() {
        for listener in snapshot() { listener.onEnterForeground() }
    }

    public func onEnterBackground() {
        for listener in snapshot() { listener.onEnterBackground() }
    }
}
