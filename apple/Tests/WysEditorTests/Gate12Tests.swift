import XCTest
@testable import WysEditor

#if canImport(UIKit)
import UIKit
#elseif canImport(AppKit)
import AppKit
#endif

@MainActor
final class Gate12Tests: XCTestCase {
    func testSelectionPayloadIncludesQuoteAndContext() throws {
        let controller = try EditorController()
        try controller.insertText("abcdefghijklmnopqrstuvwxyz0123456789")
        let id = controller.state.doc.content[0].id
        try controller.setSelection(WysSelection(
            anchor: WysPoint(id: id, offset: 10),
            head: WysPoint(id: id, offset: 16)
        ))
        let payload = try XCTUnwrap(controller.noteSelection())
        XCTAssertEqual(payload.blockID, id)
        XCTAssertEqual(payload.quote, "klmnop")
        XCTAssertEqual(payload.prefix, "abcdefghij")
        XCTAssertEqual(payload.suffix, "qrstuvwxyz0123456789")
        XCTAssertLessThanOrEqual(payload.prefix.count, 24)
        XCTAssertLessThanOrEqual(payload.suffix.count, 24)
    }

    func testSelectionPayloadCapsContextAt24Characters() throws {
        let controller = try EditorController()
        try controller.insertText("abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ")
        let id = controller.state.doc.content[0].id
        try controller.setSelection(WysSelection(
            anchor: WysPoint(id: id, offset: 26),
            head: WysPoint(id: id, offset: 30)
        ))
        let payload = try XCTUnwrap(controller.noteSelection())
        XCTAssertEqual(payload.quote, "ABCD")
        XCTAssertEqual(payload.prefix.count, 24)
        XCTAssertEqual(payload.suffix.count, 22)
        XCTAssertEqual(payload.prefix, "cdefghijklmnopqrstuvwxyz")
    }

    func testCrossBlockSelectionYieldsNoNoteSelection() throws {
        let controller = try EditorController()
        try controller.insertText("Hello")
        try controller.split()
        try controller.insertText("World")
        let first = controller.state.doc.content[0].id
        let second = controller.state.doc.content[1].id
        try controller.setSelection(WysSelection(
            anchor: WysPoint(id: first, offset: 1),
            head: WysPoint(id: second, offset: 2)
        ))
        XCTAssertNil(controller.noteSelection())
    }

    func testNoteSpansPaintWithoutChangingDocument() throws {
        let controller = try EditorController()
        try controller.insertText("Hello world")
        let before = try controller.exportJSON()
        let id = controller.state.doc.content[0].id
        let view = EditorTextView(controller: controller)
        view.noteSpans = [NoteSpan(id: "n1", blockID: id, range: 0..<5)]
        view.reload()
        XCTAssertEqual(try controller.exportJSON(), before)
        XCTAssertTrue(view.hasNotePaint("n1"))
    }

    func testTapOnNoteSpanCallsOnSelectNote() throws {
        let controller = try EditorController()
        try controller.insertText("Hello world")
        let id = controller.state.doc.content[0].id
        let view = EditorTextView(controller: controller)
        view.noteSpans = [NoteSpan(id: "n1", blockID: id, range: 0..<5)]
        view.reload()
        var selected: String?
        view.onSelectNote = { selected = $0 }
        view.selectNote(at: 1)
        XCTAssertEqual(selected, "n1")
    }

    func testRevealNoteScrollsSpanIntoView() throws {
        let controller = try EditorController()
        try controller.insertText("One")
        try controller.split()
        try controller.insertText("Two")
        try controller.split()
        try controller.insertText("Three notes live here")
        let last = controller.state.doc.content[2].id
        let view = EditorTextView(controller: controller)
        #if canImport(AppKit)
        view.frame = NSRect(x: 0, y: 0, width: 320, height: 40)
        #else
        view.frame = CGRect(x: 0, y: 0, width: 320, height: 40)
        #endif
        view.noteSpans = [NoteSpan(id: "n1", blockID: last, range: 0..<5)]
        view.reload()
        view.revealNote = NoteReveal(id: "n1", token: 1)
        view.revealNotedSpan()
        XCTAssertTrue(view.isNoteVisible("n1"))
    }
}
