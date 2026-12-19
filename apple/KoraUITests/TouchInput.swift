import XCTest

/// Makes the session's first synthesized touch a harmless one, outside kora.
///
/// Evidence (PR #100, CI run 50119132378, iOS 26.5 simulator on macos-26):
/// testmanagerd attaches its virtual touchscreen on the first synthesized
/// touch of a session. On that freshly booted runner, backboardd rejected it
/// ("*** unknown digitizer"), delivered the touch-down, then dropped the
/// touch-up ("didn't see a previous touch down … skipping event"). The button
/// that received it never acted, while the same tap in the next test worked.
/// Tapping the Home Screen's status bar first attaches the digitizer; the app
/// is then launched with clean touch state. Not reproducible locally.
func prepareTouchInput() {
    guard !touchInputPrepared else { return }
    touchInputPrepared = true
    XCUIDevice.shared.press(.home)
    let springboard = XCUIApplication(bundleIdentifier: "com.apple.springboard")
    // The status bar clock: no action on the Home Screen.
    springboard.coordinate(withNormalizedOffset: CGVector(dx: 0.15, dy: 0.02)).tap()
}

/// Test methods in a class run serially, so a plain flag is enough.
nonisolated(unsafe) private var touchInputPrepared = false
