import XCTest
@testable import WysEditor

#if canImport(UIKit)
import UIKit
#elseif canImport(AppKit)
import AppKit
#endif

@MainActor
final class Gate11Tests: XCTestCase {
    func testReadOnlyBlocksTypingAndCommands() throws {
        let controller = try EditorController()
        try controller.insertText("Hello")
        controller.allowsEditing = false
        try controller.insertText("!")
        try controller.toggleMark("bold")
        try controller.setBlock("heading", level: 1)
        try controller.split()
        XCTAssertEqual(controller.state.doc.content[0].plainText, "Hello")
        XCTAssertEqual(controller.state.doc.content[0].type, "paragraph")
        XCTAssertEqual(controller.state.doc.content.count, 1)
        let marks = controller.state.doc.content[0].content?.flatMap { $0.marks ?? [] } ?? []
        XCTAssertFalse(marks.contains(where: { $0.type == "bold" }))
    }

    func testReadOnlyStillSelectsText() throws {
        let controller = try EditorController()
        try controller.insertText("Hello")
        controller.allowsEditing = false
        let id = controller.state.doc.content[0].id
        try controller.setSelection(WysSelection(
            anchor: WysPoint(id: id, offset: 1),
            head: WysPoint(id: id, offset: 4)
        ))
        XCTAssertEqual(controller.state.selection.anchor.offset, 1)
        XCTAssertEqual(controller.state.selection.head.offset, 4)
        XCTAssertEqual(controller.state.doc.content[0].plainText, "Hello")
    }

    func testMarkedBlockIDsDrawMarginMarkWithoutChangingDocument() throws {
        let controller = try EditorController()
        try controller.insertText("Hello")
        let before = try controller.exportJSON()
        let id = controller.state.doc.content[0].id
        let view = EditorTextView(controller: controller)
        view.markedBlockIDs = [id]
        view.reload()
        XCTAssertEqual(try controller.exportJSON(), before)
        XCTAssertTrue(view.hasMarginMark(for: id))
    }

    func testRevealBlockIDScrollsBlockIntoView() throws {
        let controller = try EditorController()
        try controller.insertText("One")
        try controller.split()
        try controller.insertText("Two")
        try controller.split()
        try controller.insertText("Three")
        let view = EditorTextView(controller: controller)
        #if canImport(AppKit)
        view.frame = NSRect(x: 0, y: 0, width: 320, height: 40)
        #else
        view.frame = CGRect(x: 0, y: 0, width: 320, height: 40)
        #endif
        let last = controller.state.doc.content[2].id
        view.revealBlockID = last
        view.revealMarkedBlock()
        XCTAssertTrue(view.isBlockVisible(last))
    }

    func testOnBlockFramesReportsVisibleBlocks() throws {
        let controller = try EditorController()
        try controller.insertText("Hello")
        let id = controller.state.doc.content[0].id
        let view = EditorTextView(controller: controller)
        #if canImport(AppKit)
        view.frame = NSRect(x: 0, y: 0, width: 320, height: 200)
        #else
        view.frame = CGRect(x: 0, y: 0, width: 320, height: 200)
        #endif
        var frames: [String: CGRect] = [:]
        view.onBlockFrames = { frames = $0 }
        view.reportBlockFrames()
        XCTAssertNotNil(frames[id])
        XCTAssertGreaterThan(frames[id]?.width ?? 0, 0)
        XCTAssertGreaterThan(frames[id]?.height ?? 0, 0)
    }
}
