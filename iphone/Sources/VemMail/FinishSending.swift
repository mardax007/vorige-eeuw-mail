import UIKit

/// iOS stops an app a few seconds after it leaves the screen. A message goes out only after the
/// time to take it back, so someone who presses Verzenden and puts the phone away would find it
/// still waiting the next day. This asks iOS for a little longer (it gives about half a minute).
final class FinishSending {
    static let shared = FinishSending()

    private var task = UIBackgroundTaskIdentifier.invalid

    func watch() {
        let center = NotificationCenter.default
        center.addObserver(self, selector: #selector(left), name: UIApplication.didEnterBackgroundNotification, object: nil)
        center.addObserver(self, selector: #selector(end), name: UIApplication.willEnterForegroundNotification, object: nil)
    }

    @objc private func left() {
        end()
        task = UIApplication.shared.beginBackgroundTask(withName: "send") { [weak self] in self?.end() }
    }

    @objc private func end() {
        guard task != .invalid else { return }
        UIApplication.shared.endBackgroundTask(task)
        task = .invalid
    }
}
