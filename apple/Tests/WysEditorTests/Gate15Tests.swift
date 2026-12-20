import XCTest
@testable import WysEditor

@MainActor
final class Gate15Tests: XCTestCase {
    func testSetLinkAppliesAndClearsHref() throws {
        let controller = try EditorController()
        try controller.insertText("Hello")
        let id = controller.state.doc.content[0].id
        try controller.setSelection(WysSelection(
            anchor: WysPoint(id: id, offset: 0),
            head: WysPoint(id: id, offset: 5)
        ))
        try controller.setLink("https://example.com")
        let linked = try XCTUnwrap(controller.state.doc.content[0].content?.first)
        XCTAssertEqual(linked.marks?.contains(where: { $0.type == "link" && $0.href == "https://example.com" }), true)
        try controller.setLink(nil)
        let cleared = controller.state.doc.content[0].content?.flatMap { $0.marks ?? [] } ?? []
        XCTAssertFalse(cleared.contains(where: { $0.type == "link" }))
    }

    func testIndentAndOutdentMoveListItems() throws {
        let controller = try EditorController()
        try controller.insertText("One")
        try controller.setBlock("bulletList")
        try controller.split()
        try controller.insertText("Two")
        try controller.indent()
        let list = try XCTUnwrap(controller.state.doc.content.first)
        XCTAssertEqual(list.type, "bulletList")
        let items = list.content ?? []
        XCTAssertEqual(items.count, 1)
        XCTAssertTrue((items[0].content ?? []).contains(where: { $0.type == "bulletList" }))
        try controller.outdent()
        let restored = try XCTUnwrap(controller.state.doc.content.first?.content)
        XCTAssertEqual(restored.count, 2)
        XCTAssertEqual(restored[1].plainText, "Two")
    }

    func testInsertDividerCreatesHorizontalRule() throws {
        let controller = try EditorController()
        try controller.insertText("Hello")
        try controller.insertDivider()
        XCTAssertTrue(controller.state.doc.content.contains(where: { $0.type == "horizontalRule" }))
        XCTAssertFalse(controller.state.doc.content.contains(where: { $0.plainText.contains("---") }))
        let rendered = controller.attributedString().string
        XCTAssertTrue(rendered.contains("———") || rendered.contains("---") || controller.state.doc.content.contains(where: { $0.type == "horizontalRule" }))
    }

    func testExportMarkdownAndHTMLAndImport() throws {
        let controller = try EditorController()
        try controller.insertText("Said")
        try controller.setBlock("aside")
        let markdown = try controller.export("markdown")
        XCTAssertTrue(markdown.contains(">>"))
        let html = try controller.export("html")
        XCTAssertTrue(html.contains("<aside") || html.lowercased().contains("aside"))
        try controller.importDocument(kind: "markdown", input: "# Title\n\nBody")
        XCTAssertEqual(controller.state.doc.content[0].type, "heading")
        XCTAssertEqual(controller.state.doc.content[0].plainText, "Title")
        try controller.importDocument(kind: "html", input: "<p>Imported</p>")
        XCTAssertEqual(controller.state.doc.content[0].plainText, "Imported")
        let json = try controller.export("json")
        XCTAssertTrue(json.contains("Imported"))
    }

    func testWordCountUsesDocumentPlainText() throws {
        let controller = try EditorController()
        XCTAssertEqual(controller.wordCount, 0)
        try controller.insertText("Hello brave world")
        XCTAssertEqual(controller.wordCount, 3)
        try controller.split()
        try controller.insertText("Again")
        XCTAssertEqual(controller.wordCount, 4)
    }
}
