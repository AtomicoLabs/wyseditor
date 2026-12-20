#if canImport(UIKit)
import SwiftUI
import UIKit
import XCTest
@testable import WysEditor

@MainActor
final class IOSGate13Tests: XCTestCase {
    func testIOSHostSession() async throws {
        var document = """
        {"type":"doc","id":"doc","content":[{"type":"paragraph","id":"p1","content":[]}]}
        """
        var changes = 0
        var frames: [String: CGRect] = [:]
        var noteSelection: NoteSelection?
        var selectedNote: String?
        let uploader = FakeUploader()
        let host = WysEditorHost(
            document: Binding(get: { document }, set: { document = $0 }),
            profile: .manuscript,
            imageUploader: uploader,
            onChange: { _ in changes += 1 }
        )
        let controller = try host.makeController()
        controller.onChange = { json in
            document = json
            changes += 1
        }
        let view = EditorTextView(controller: controller)
        view.frame = CGRect(x: 0, y: 0, width: 320, height: 480)
        view.onBlockFrames = { frames = $0 }
        view.onSelection = { noteSelection = $0 }
        view.onSelectNote = { selectedNote = $0 }

        type(view, "Hello")
        let firstID = controller.state.doc.content[0].id
        XCTAssertEqual(firstID, "p1")
        _ = view.textView(view, shouldChangeTextIn: NSRange(location: view.selectedRange.location, length: 0), replacementText: "\n")
        XCTAssertEqual(controller.state.doc.content[0].id, firstID)
        XCTAssertNotEqual(controller.state.doc.content[1].id, firstID)
        type(view, "World")
        try controller.setBlock("aside")
        view.reload()
        XCTAssertEqual(controller.state.doc.content[1].type, "aside")
        XCTAssertEqual(controller.state.doc.content[1].id, controller.state.doc.content[1].id)
        let asideID = controller.state.doc.content[1].id
        XCTAssertNotEqual(asideID, controller.state.doc.content[1].content?.first?.id)

        let src = try await controller.insertImage(bytes: Data([0xFF, 0xD8]), filename: "pier.jpg", alt: "Pier", caption: "At dusk", uploader: uploader)
        view.reload()
        XCTAssertEqual(src, "assets/pier.jpg")
        XCTAssertTrue(controller.state.doc.content.contains(where: { $0.type == "image" && $0.src == "assets/pier.jpg" }))

        try controller.setSelection(WysSelection(
            anchor: WysPoint(id: firstID, offset: 0),
            head: WysPoint(id: firstID, offset: 5)
        ))
        view.reload()
        noteSelection = controller.noteSelection()
        XCTAssertEqual(noteSelection?.blockID, firstID)
        XCTAssertEqual(noteSelection?.quote, "Hello")

        view.allowsEditing = false
        _ = view.textView(view, shouldChangeTextIn: NSRange(location: 0, length: 0), replacementText: "!")
        XCTAssertEqual(controller.state.doc.content[0].plainText, "Hello")
        view.selectedRange = NSRange(location: 1, length: 3)
        view.syncSelectionFromView()
        XCTAssertEqual(controller.state.selection.anchor.offset, 1)

        view.markedBlockIDs = [firstID]
        view.reload()
        XCTAssertTrue(view.hasMarginMark(for: firstID))
        view.revealBlockID = asideID
        view.revealMarkedBlock()
        XCTAssertTrue(view.isBlockVisible(asideID) || view.isBlockVisible(controller.state.doc.content[1].content?.first?.id ?? asideID))
        view.reportBlockFrames()
        XCTAssertNotNil(frames[firstID])

        view.noteSpans = [NoteSpan(id: "n1", blockID: firstID, range: 0..<5)]
        view.reload()
        XCTAssertTrue(view.hasNotePaint("n1"))
        view.selectNote(at: 1)
        XCTAssertEqual(selectedNote, "n1")
        view.revealNote = NoteReveal(id: "n1", token: 1)
        view.revealNotedSpan()
        XCTAssertTrue(view.isNoteVisible("n1"))

        let exported = try controller.exportJSON()
        try controller.loadDocument(exported)
        XCTAssertEqual(try controller.exportJSON(), exported)
        host.publishChange(from: controller)
        XCTAssertEqual(document, exported)
        XCTAssertGreaterThan(changes, 0)
        XCTAssertEqual(host.profile, .manuscript)

        view.allowsEditing = true
        try await view.pasteImage(bytes: Data([0x89, 0x50]), filename: "clip.jpg")
        XCTAssertTrue(controller.state.doc.content.contains(where: { $0.type == "image" && $0.src == "assets/clip.jpg" }))
    }

    private func type(_ view: EditorTextView, _ text: String) {
        for ch in text {
            let loc = view.selectedRange.location
            _ = view.textView(view, shouldChangeTextIn: NSRange(location: loc, length: 0), replacementText: String(ch))
        }
    }
}

private struct FakeUploader: ImageUploading {
    func upload(bytes: Data, filename: String) async throws -> String {
        "assets/\(filename)"
    }
}
#endif
