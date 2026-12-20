import XCTest
@testable import WysEditor

@MainActor
final class Gate3Tests: XCTestCase {
    func testRoundtripFFI() throws {
        let json = #"{"type":"doc","id":"doc","content":[{"type":"paragraph","id":"p1","content":[]}]}"#
        let out = try WysSessionHandle.roundtrip(json)
        XCTAssertTrue(out.contains("paragraph"))
    }

    func testReplayTypingOnMacTextView() throws {
        let controller = try EditorController()
        #if canImport(AppKit)
        let view = EditorTextView(controller: controller)
        view.insertText("H", replacementRange: view.selectedRange())
        view.insertText("i", replacementRange: view.selectedRange())
        XCTAssertEqual(controller.state.doc.content[0].plainText, "Hi")
        view.insertNewline(nil)
        XCTAssertEqual(controller.state.doc.content.count, 2)
        view.deleteBackward(nil)
        view.deleteBackward(nil)
        XCTAssertEqual(controller.state.doc.content.count, 1)
        #endif
    }

    func testThemeSwapDoesNotChangeDocument() throws {
        let controller = try EditorController()
        try controller.insertText("Hello")
        let before = controller.state.doc
        var theme = EditorTheme.standard
        theme.quoteInset = 40
        controller.theme = theme
        XCTAssertEqual(controller.state.doc, before)
        XCTAssertFalse(controller.attributedString().string.isEmpty)
    }

    func testAccessibilityLabels() throws {
        let controller = try EditorController()
        try controller.insertText("Title")
        try controller.setBlock("heading", level: 1)
        XCTAssertTrue(controller.accessibilityLabel().contains("Heading 1"))
    }

    func testIMEMarkedTextCommit() throws {
        let controller = try EditorController()
        #if canImport(AppKit)
        let view = EditorTextView(controller: controller)
        view.setMarkedText("n", selectedRange: NSRange(location: 1, length: 0), replacementRange: NSRange(location: NSNotFound, length: 0))
        view.commitMarked("ñ")
        XCTAssertEqual(controller.state.doc.content[0].plainText, "ñ")
        #endif
    }

    func testPasteMultiline() throws {
        let controller = try EditorController()
        try controller.paste("One\nTwo")
        XCTAssertEqual(controller.state.doc.content.count, 2)
        XCTAssertEqual(controller.state.doc.plain, "OneTwo")
    }

    func testPerformanceTwoThousandParagraphs() throws {
        let controller = try EditorController()
        let body = (0..<2000).map { "Paragraph \($0)" }.joined(separator: "\n")
        try controller.paste(body)
        XCTAssertEqual(controller.state.doc.content.count, 2000)
        let renderStart = Date()
        let rendered = controller.attributedString()
        XCTAssertFalse(rendered.string.isEmpty)
        XCTAssertLessThan(Date().timeIntervalSince(renderStart), 1.5)
        let typeStart = Date()
        for _ in 0..<40 {
            try controller.insertText("x")
        }
        XCTAssertLessThan(Date().timeIntervalSince(typeStart), 2.0)
    }

    func testReplayGate1Fixture() throws {
        let url = URL(fileURLWithPath: #filePath)
            .deletingLastPathComponent()
            .deletingLastPathComponent()
            .deletingLastPathComponent()
            .deletingLastPathComponent()
            .appendingPathComponent("fixtures/gate1/type-hello.json")
        let data = try Data(contentsOf: url)
        let fixture = try JSONSerialization.jsonObject(with: data) as! [String: Any]
        let script = fixture["script"] as! [[String: Any]]
        let controller = try EditorController()
        #if canImport(AppKit)
        let view = EditorTextView(controller: controller)
        for command in script {
            if command["op"] as? String == "insertText", let text = command["text"] as? String {
                for ch in text {
                    view.insertText(String(ch), replacementRange: view.selectedRange())
                }
            }
        }
        #else
        try controller.replay(script)
        #endif
        XCTAssertEqual(controller.state.doc.content[0].plainText, "Hello")
    }
}

private extension WysDocument {
    var plain: String { content.map(\.plainText).joined() }
}
