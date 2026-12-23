import ImageIO
import QuickLook
import UIKit
import UniformTypeIdentifiers

/// "Openen" on an attachment (src-tauri/src/iphone.rs): Apple's own viewer, full screen over the
/// message. Its share button saves the file or gives it to another app.
@_cdecl("vem_show_file")
public func showFile(_ path: UnsafePointer<CChar>) {
    let url = URL(fileURLWithPath: String(cString: path))
    DispatchQueue.main.async { FileViewer.shared.show(url) }
}

/// A photo from the iPhone's library (HEIC) as JPEG, which every mail program shows. Turned upright,
/// and without the place where it was taken.
@_cdecl("vem_photo_as_jpeg")
public func photoAsJpeg(_ from: UnsafePointer<CChar>, _ to: UnsafePointer<CChar>) -> Bool {
    let source = URL(fileURLWithPath: String(cString: from)) as CFURL
    let target = URL(fileURLWithPath: String(cString: to)) as CFURL
    guard let photo = CGImageSourceCreateWithURL(source, nil),
          let facts = CGImageSourceCopyPropertiesAtIndex(photo, 0, nil) as? [CFString: Any],
          let width = facts[kCGImagePropertyPixelWidth] as? Int,
          let height = facts[kCGImagePropertyPixelHeight] as? Int
    else { return false }
    let upright: [CFString: Any] = [
        kCGImageSourceCreateThumbnailFromImageAlways: true,
        kCGImageSourceCreateThumbnailWithTransform: true,
        kCGImageSourceThumbnailMaxPixelSize: max(width, height),
    ]
    guard let image = CGImageSourceCreateThumbnailAtIndex(photo, 0, upright as CFDictionary),
          let out = CGImageDestinationCreateWithURL(target, UTType.jpeg.identifier as CFString, 1, nil)
    else { return false }
    CGImageDestinationAddImage(out, image, [kCGImageDestinationLossyCompressionQuality: 0.9] as CFDictionary)
    return CGImageDestinationFinalize(out)
}

private final class FileViewer: NSObject, QLPreviewControllerDataSource {
    static let shared = FileViewer()

    private var file: URL?

    func show(_ url: URL) {
        guard let top = Self.topController() else { return }
        file = url
        let viewer = QLPreviewController()
        viewer.dataSource = self
        viewer.modalPresentationStyle = .fullScreen
        top.present(viewer, animated: true)
    }

    func numberOfPreviewItems(in controller: QLPreviewController) -> Int {
        file == nil ? 0 : 1
    }

    func previewController(_ controller: QLPreviewController, previewItemAt index: Int) -> QLPreviewItem {
        (file ?? URL(fileURLWithPath: "/")) as NSURL
    }

    private static func topController() -> UIViewController? {
        let windows = UIApplication.shared.connectedScenes.compactMap { $0 as? UIWindowScene }.flatMap(\.windows)
        var top = (windows.first { $0.isKeyWindow } ?? windows.first)?.rootViewController
        while let next = top?.presentedViewController { top = next }
        return top
    }
}
