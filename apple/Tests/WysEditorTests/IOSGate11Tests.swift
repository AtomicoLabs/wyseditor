#if canImport(UIKit)
import UIKit
import XCTest
@testable import WysEditor

@MainActor
final class IOSGate11Tests: XCTestCase {
    func testReadOnlyBlocksTypingOnTextView() throws {
        let controller = try EditorController()
        let view = EditorTextView(controller: controller)
        view.allowsEditing = false
        _ = view.textView(view, shouldChangeTextIn: NSRange(location: 0, length: 0), replacementText: "A")
        XCTAssertEqual(controller.state.doc.content[0].plainText, "")
        view.selectedRange = NSRange(location: 0, length: 0)
        view.syncSelectionFromView()
        XCTAssertEqual(controller.state.selection.head.offset, 0)
    }

    func testMarkedRevealAndFramesOnIOS() throws {
        let controller = try EditorController()
        try controller.insertText("Hello")
        let id = controller.state.doc.content[0].id
        let view = EditorTextView(controller: controller)
        view.frame = CGRect(x: 0, y: 0, width: 320, height: 200)
        view.markedBlockIDs = [id]
        view.reload()
        XCTAssertTrue(view.hasMarginMark(for: id))
        view.revealBlockID = id
        view.revealMarkedBlock()
        XCTAssertTrue(view.isBlockVisible(id))
        var frames: [String: CGRect] = [:]
        view.onBlockFrames = { frames = $0 }
        view.reportBlockFrames()
        XCTAssertNotNil(frames[id])
    }
}
#endif
