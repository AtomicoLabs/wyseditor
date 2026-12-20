#if canImport(UIKit)
import SwiftUI
import UIKit
import XCTest
@testable import WysEditor

@MainActor
final class IOSGate18Tests: XCTestCase {
    func testIOSHostFixture() async throws {
        var document = """
        {"type":"doc","id":"doc","content":[{"type":"paragraph","id":"p1","content":[]}]}
        """
        var noted: NoteSelection?
        let uploader = FakeUploader()
        let host = WysEditorHost(
            document: Binding(get: { document }, set: { document = $0 }),
            profile: .manuscript,
            horizontalInset: 16,
            imageUploader: uploader,
            onAddNote: { noted = $0 },
            toolbar: .custom { context in
                Text(context.formatting.block)
            }
        )
        XCTAssertEqual(host.toolbarKind, .custom)
        let controller = try host.makeController()
        controller.imageUploader = uploader
        let view = EditorTextView(controller: controller)
        view.frame = CGRect(x: 0, y: 0, width: 320, height: 480)
        view.onAddNote = { noted = $0 }

        type(view, "Hello")
        let firstID = controller.state.doc.content[0].id
        XCTAssertEqual(firstID, "p1")
        try controller.setSelection(WysSelection(
            anchor: WysPoint(id: firstID, offset: 0),
            head: WysPoint(id: firstID, offset: 5)
        ))
        view.reload()

        var context = host.makeToolbarContext(for: controller)
        XCTAssertEqual(context.profile, .manuscript)
        XCTAssertEqual(context.horizontalInset, 16)
        context.toggleMark("bold")
        context = host.makeToolbarContext(for: controller)
        XCTAssertTrue(context.formatting.marks.contains("bold"))
        XCTAssertTrue(try controller.exportJSON().contains("\"bold\""))

        context.setBlock("aside")
        view.reload()
        XCTAssertEqual(controller.state.doc.content[0].type, "aside")
        let asideID = controller.state.doc.content[0].id
        XCTAssertEqual(asideID, firstID)
        XCTAssertNotEqual(asideID, controller.state.doc.content[0].content?.first?.id)

        let src = try await uploader.upload(bytes: Data([0xFF, 0xD8]), filename: "pier.jpg")
        context.insertImage(src: src, alt: "Pier", caption: "At dusk")
        view.reload()
        XCTAssertEqual(src, "assets/pier.jpg")
        XCTAssertTrue(controller.state.doc.content.contains(where: { $0.type == "image" && $0.src == "assets/pier.jpg" }))

        try controller.setSelection(WysSelection(
            anchor: WysPoint(id: controller.state.doc.content[0].content?.first?.id ?? firstID, offset: 0),
            head: WysPoint(id: controller.state.doc.content[0].content?.first?.id ?? firstID, offset: 5)
        ))
        view.reload()
        XCTAssertTrue(view.offersAddNote())
        view.addNoteFromMenu()
        XCTAssertEqual(noted?.quote, "Hello")
        XCTAssertEqual(noted?.blockID, asideID)

        try controller.loadDocument(#"{"type":"doc","id":"doc","content":[{"type":"paragraph","id":"p1","content":[]}]}"#)
        try controller.insertText("One")
        try controller.setBlock("bulletList")
        let listID = controller.state.doc.content[0].id
        try controller.split()
        try controller.insertText("Two")
        view.reload()
        view.handleTab(shift: false)
        let items = controller.state.doc.content.first?.content ?? []
        XCTAssertEqual(items.count, 1)
        XCTAssertEqual(controller.state.doc.content[0].id, listID)

        try controller.loadDocument(#"{"type":"doc","id":"doc","content":[{"type":"aside","id":"a1","content":[{"type":"paragraph","id":"p2","content":[{"type":"text","id":"t2","text":"Said"}]}]}]}"#)
        let markdown = try controller.export("markdown")
        XCTAssertTrue(markdown.contains(">>"))
        XCTAssertEqual(controller.state.doc.content[0].id, "a1")
        XCTAssertEqual(controller.state.doc.content[0].content?.first?.id, "p2")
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
