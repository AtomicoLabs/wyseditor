#if canImport(UIKit)
import UIKit
import XCTest
@testable import WysEditor

@MainActor
final class IOSGate16Tests: XCTestCase {
    func testIOSAddNoteAndTabIndent() throws {
        let controller = try EditorController()
        try controller.insertText("Hello world")
        let view = EditorTextView(controller: controller)
        view.frame = CGRect(x: 0, y: 0, width: 320, height: 200)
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
        XCTAssertEqual(noted?.quote, "Hello")

        try controller.loadDocument(#"{"type":"doc","id":"doc","content":[{"type":"paragraph","id":"p1","content":[]}]}"#)
        try controller.insertText("One")
        try controller.setBlock("bulletList")
        try controller.split()
        try controller.insertText("Two")
        view.reload()
        _ = view.textView(view, shouldChangeTextIn: view.selectedRange, replacementText: "\t")
        let items = controller.state.doc.content.first?.content ?? []
        XCTAssertEqual(items.count, 1)
        view.handleTab(shift: true)
        XCTAssertEqual(controller.state.doc.content.first?.content?.count, 2)
    }
}
#endif
