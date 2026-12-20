import XCTest
@testable import WysEditor

#if canImport(AppKit)
import AppKit
#endif

@MainActor
final class Gate9Tests: XCTestCase {
    func testWysNodeKeepsAttrs() throws {
        let json = #"{"type":"doc","id":"doc","content":[{"type":"paragraph","id":"p1","attrs":{"note":"keep"},"content":[{"type":"text","id":"t1","text":"Hello"}]}]}"#
        let controller = try EditorController(documentJSON: json)
        XCTAssertEqual(controller.state.doc.content[0].attrs?["note"], "keep")
        let exported = try controller.exportJSON()
        XCTAssertTrue(exported.contains("\"note\""))
        XCTAssertTrue(exported.contains("keep"))
    }

    func testLoadReplaceAndExportJSON() throws {
        let controller = try EditorController()
        try controller.insertText("First")
        let replacement = #"{"type":"doc","id":"doc","content":[{"type":"paragraph","id":"p9","content":[{"type":"text","id":"t9","text":"Second"}]}]}"#
        try controller.loadDocument(replacement)
        XCTAssertEqual(controller.state.doc.content[0].plainText, "Second")
        XCTAssertEqual(controller.state.doc.content[0].id, "p9")
        let exported = try controller.exportJSON()
        XCTAssertTrue(exported.contains("Second"))
        XCTAssertFalse(exported.contains("First"))
    }

    #if canImport(AppKit)
    func testReloadRestoresCaretFromCoreSelection() throws {
        let controller = try EditorController()
        let view = EditorTextView(controller: controller)
        view.insertText("Hi", replacementRange: NSRange(location: 0, length: 0))
        XCTAssertEqual(controller.state.doc.content[0].plainText, "Hi")
        XCTAssertEqual(view.selectedRange().location, 2)
        XCTAssertEqual(view.selectedRange().length, 0)
    }

    func testClickWritesSelectionIntoCore() throws {
        let controller = try EditorController()
        try controller.insertText("Hello")
        let view = EditorTextView(controller: controller)
        view.setSelectedRange(NSRange(location: 2, length: 0))
        view.syncSelectionFromView()
        XCTAssertEqual(controller.state.selection.head.offset, 2)
    }

    func testUndoRedoCutPasteOnMacTextView() throws {
        let controller = try EditorController()
        let view = EditorTextView(controller: controller)
        view.insertText("Hello", replacementRange: NSRange(location: 0, length: 0))
        view.setSelectedRange(NSRange(location: 0, length: 5))
        view.syncSelectionFromView()
        view.cut(nil)
        XCTAssertEqual(controller.state.doc.content[0].plainText, "")
        view.paste(nil)
        XCTAssertEqual(controller.state.doc.content[0].plainText, "Hello")
        view.undo(nil)
        XCTAssertEqual(controller.state.doc.content[0].plainText, "")
        view.redo(nil)
        XCTAssertEqual(controller.state.doc.content[0].plainText, "Hello")
    }
    #endif
}
