#if canImport(UIKit)
import UIKit
import XCTest
@testable import WysEditor

@MainActor
final class IOSGate3Tests: XCTestCase {
    func testTypingOnIOSTextView() throws {
        let controller = try EditorController()
        let view = EditorTextView(controller: controller)
        _ = view.textView(view, shouldChangeTextIn: view.selectedRange, replacementText: "H")
        _ = view.textView(view, shouldChangeTextIn: view.selectedRange, replacementText: "i")
        XCTAssertEqual(controller.state.doc.content[0].plainText, "Hi")
        _ = view.textView(view, shouldChangeTextIn: view.selectedRange, replacementText: "\n")
        XCTAssertEqual(controller.state.doc.content.count, 2)
    }

    func testIMEDoesNotDoubleInsertWhileMarked() throws {
        let controller = try EditorController()
        let view = EditorTextView(controller: controller)
        view.setMarkedText("n", selectedRange: NSRange(location: 1, length: 0))
        XCTAssertEqual(controller.state.doc.content[0].plainText, "")
        view.unmarkText()
        try controller.insertText("ñ")
        XCTAssertEqual(controller.state.doc.content[0].plainText, "ñ")
    }
}
#endif
