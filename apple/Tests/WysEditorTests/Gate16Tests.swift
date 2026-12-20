import XCTest
@testable import WysEditor

#if canImport(UIKit)
import UIKit
#elseif canImport(AppKit)
import AppKit
#endif

@MainActor
final class Gate16Tests: XCTestCase {
    func testAddNoteMenuAppearsForNonEmptySelection() throws {
        let controller = try EditorController()
        try controller.insertText("Hello world")
        let view = EditorTextView(controller: controller)
        let id = controller.state.doc.content[0].id
        try controller.setSelection(WysSelection(
            anchor: WysPoint(id: id, offset: 0),
            head: WysPoint(id: id, offset: 5)
        ))
        view.reload()
        XCTAssertTrue(view.offersAddNote())
        var noted: NoteSelection?
        view.onAddNote = { noted = $0 }
        view.addNoteFromMenu()
        XCTAssertEqual(noted?.blockID, id)
        XCTAssertEqual(noted?.quote, "Hello")
        XCTAssertEqual(noted, controller.noteSelection())
    }

    func testEmptySelectionDoesNotOfferAddNote() throws {
        let controller = try EditorController()
        try controller.insertText("Hello")
        let view = EditorTextView(controller: controller)
        view.reload()
        XCTAssertFalse(view.offersAddNote())
        var called = false
        view.onAddNote = { _ in called = true }
        view.addNoteFromMenu()
        XCTAssertFalse(called)
    }

    func testTabIndentsAndShiftTabOutdentsListItem() throws {
        let controller = try EditorController()
        try controller.insertText("One")
        try controller.setBlock("bulletList")
        try controller.split()
        try controller.insertText("Two")
        let view = EditorTextView(controller: controller)
        view.reload()
        view.handleTab(shift: false)
        let items = controller.state.doc.content.first?.content ?? []
        XCTAssertEqual(items.count, 1)
        XCTAssertTrue((items[0].content ?? []).contains(where: { $0.type == "bulletList" }))
        view.handleTab(shift: true)
        let restored = controller.state.doc.content.first?.content ?? []
        XCTAssertEqual(restored.count, 2)
        XCTAssertEqual(restored[1].plainText, "Two")
    }

    func testManuscriptStillRefusesTaskListCreation() throws {
        let controller = try EditorController(profile: .manuscript)
        try controller.insertText("[ ] ")
        XCTAssertEqual(controller.state.doc.content[0].type, "paragraph")
        try controller.setBlock("taskList")
        XCTAssertEqual(controller.state.doc.content[0].type, "paragraph")
        let view = EditorTextView(controller: controller)
        view.reload()
        #if canImport(UIKit)
        _ = view.textView(view, shouldChangeTextIn: view.selectedRange, replacementText: "\t")
        #else
        view.insertTab(nil)
        #endif
        XCTAssertNotEqual(controller.state.doc.content[0].type, "taskList")
    }

    func testHostAcceptsOnAddNote() throws {
        var document = #"{"type":"doc","id":"doc","content":[{"type":"paragraph","id":"p1","content":[]}]}"#
        var noted: NoteSelection?
        let host = WysEditorHost(
            document: Binding(get: { document }, set: { document = $0 }),
            onAddNote: { noted = $0 }
        )
        XCTAssertNil(noted)
        _ = host
    }
}

import SwiftUI
