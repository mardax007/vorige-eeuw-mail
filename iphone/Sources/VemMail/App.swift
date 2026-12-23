import UIKit

/// The Rust side: Tauri's own start, made by `tauri::mobile_entry_point` (src-tauri/src/lib.rs).
/// It runs the app and never returns.
@_silgen_name("start_app")
private func startApp()

@main
struct Main {
    static func main() {
        keepMailOutOfBackups()
        FinishSending.shared.watch()
        startApp()
    }

    /// Like on Android (`allowBackup="false"`): the mail stays at the provider and on this phone,
    /// not in iCloud or in a backup on a computer.
    private static func keepMailOutOfBackups() {
        let files = FileManager.default
        for place in [FileManager.SearchPathDirectory.applicationSupportDirectory, .documentDirectory] {
            guard var folder = files.urls(for: place, in: .userDomainMask).first else { continue }
            try? files.createDirectory(at: folder, withIntermediateDirectories: true)
            var values = URLResourceValues()
            values.isExcludedFromBackup = true
            try? folder.setResourceValues(values)
        }
    }
}
