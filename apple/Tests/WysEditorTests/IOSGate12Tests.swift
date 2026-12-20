#if canImport(UIKit)
import UIKit
import XCTest
@testable import WysEditor

@MainActor
final class IOSGate12Tests: XCTestCase {
    func testSelectionPayloadAndNotePaintOnIOS() throws {
        let controller = try EditorController()
        try controller.insertText("Hello world from notes")
        let id = controller.state.doc.content[0].id
        try controller.setSelection(WysSelection(
            anchor: WysPoint(id: id, offset: 0),
            head: WysPoint(id: id, offset: 5)
        ))
        let payload = try XCTUnwrap(controller.noteSelection())
        XCTAssertEqual(payload.blockID, id)
        XCTAssertEqual(payload.quote, "Hello")
        let view = EditorTextView(controller: controller)
        view.frame = CGRect(x: 0, y: 0, width: 320, height: 200)
        view.noteSpans = [NoteSpan(id: "n1", blockID: id, range: 0..<5)]
        view.reload()
        XCTAssertTrue(view.hasNotePaint("n1"))
        var selected: String?
        view.onSelectNote = { selected = $0 }
        view.selectNote(at: 2)
        XCTAssertEqual(selected, "n1")
        view.revealNote = NoteReveal(id: "n1", token: 1)
        view.revealNotedSpan()
        XCTAssertTrue(view.isNoteVisible("n1"))
    }
}
#endif
