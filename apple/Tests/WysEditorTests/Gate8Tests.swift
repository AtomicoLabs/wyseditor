import XCTest
@testable import WysEditor

#if canImport(UIKit)
import UIKit
#elseif canImport(AppKit)
import AppKit
#endif

@MainActor
final class Gate8Tests: XCTestCase {
    func testImageRendersPictureAndCaption() throws {
        let controller = try EditorController()
        try controller.apply([
            "op": "insertImage",
            "src": "assets/pier.jpg",
            "alt": "Pier",
            "caption": "At dusk",
        ])
        let rendered = controller.attributedString()
        XCTAssertFalse(rendered.string.contains("[At dusk]"))
        XCTAssertTrue(rendered.string.contains("At dusk"))
        var hasAttachment = false
        rendered.enumerateAttribute(.attachment, in: NSRange(location: 0, length: rendered.length)) { value, _, _ in
            if value != nil { hasAttachment = true }
        }
        XCTAssertTrue(hasAttachment)
    }
}
