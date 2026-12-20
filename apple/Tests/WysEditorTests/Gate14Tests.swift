import SwiftUI
import XCTest
@testable import WysEditor

@MainActor
final class Gate14Tests: XCTestCase {
    func testHostWithoutToolbarStillBuilds() throws {
        var document = emptyDoc
        let host = WysEditorHost(
            document: Binding(get: { document }, set: { document = $0 }),
            profile: .manuscript
        )
        XCTAssertEqual(host.toolbarKind, .builtIn)
        XCTAssertTrue(host.showsBuiltInToolbar)
        let controller = try host.makeController()
        try controller.insertText("Hi")
        host.publishChange(from: controller)
        XCTAssertTrue(document.contains("Hi"))
    }

    func testHiddenToolbarDoesNotRequireBuiltInBar() {
        var document = emptyDoc
        let host = WysEditorHost(
            document: Binding(get: { document }, set: { document = $0 }),
            toolbar: .hidden
        )
        XCTAssertEqual(host.toolbarKind, .hidden)
        XCTAssertFalse(host.showsBuiltInToolbar)
    }

    func testCustomToolbarReceivesThemeInsetProfileAndFormatting() throws {
        var document = emptyDoc
        let theme = EditorTheme.standard
        let host = WysEditorHost(
            document: Binding(get: { document }, set: { document = $0 }),
            profile: .manuscript,
            theme: theme,
            horizontalInset: 72,
            toolbar: .custom { context in
                Text("\(context.formatting.block)")
            }
        )
        XCTAssertEqual(host.toolbarKind, .custom)
        XCTAssertFalse(host.showsBuiltInToolbar)
        let controller = try host.makeController()
        try controller.insertText("Hello")
        let context = host.makeToolbarContext(for: controller)
        XCTAssertEqual(context.horizontalInset, 72)
        XCTAssertEqual(context.profile, .manuscript)
        XCTAssertTrue(context.allowsEditing)
        XCTAssertEqual(context.formatting.block, "paragraph")
        XCTAssertEqual(context.theme.quoteInset, theme.quoteInset)
        XCTAssertEqual(context.theme.listInset, theme.listInset)
    }

    func testToggleMarkThroughContextUpdatesFormattingAndJSON() throws {
        var document = emptyDoc
        let host = WysEditorHost(
            document: Binding(get: { document }, set: { document = $0 }),
            toolbar: .custom { _ in EmptyView() }
        )
        let controller = try host.makeController()
        try controller.insertText("Hello")
        let id = controller.state.doc.content[0].id
        try controller.setSelection(WysSelection(
            anchor: WysPoint(id: id, offset: 0),
            head: WysPoint(id: id, offset: 5)
        ))
        var context = host.makeToolbarContext(for: controller)
        context.toggleMark("bold")
        context = host.makeToolbarContext(for: controller)
        XCTAssertTrue(context.formatting.marks.contains("bold"))
        XCTAssertTrue(try controller.exportJSON().contains("\"bold\""))
    }

    func testManuscriptContextDoesNotOfferTaskUnderlineOrCode() throws {
        var document = emptyDoc
        let host = WysEditorHost(
            document: Binding(get: { document }, set: { document = $0 }),
            profile: .manuscript,
            toolbar: .custom { _ in EmptyView() }
        )
        let controller = try host.makeController()
        let context = host.makeToolbarContext(for: controller)
        XCTAssertFalse(context.commands.contains("task"))
        XCTAssertFalse(context.commands.contains("underline"))
        XCTAssertFalse(context.commands.contains("code"))
        context.toggleMark("underline")
        context.setBlock("taskList")
        XCTAssertEqual(controller.state.doc.content[0].type, "paragraph")
        let marks = controller.state.doc.content[0].content?.flatMap { $0.marks ?? [] } ?? []
        XCTAssertFalse(marks.contains(where: { $0.type == "underline" }))
    }

    func testReadOnlyContextReportsAllowsEditingFalse() throws {
        var document = emptyDoc
        let host = WysEditorHost(
            document: Binding(get: { document }, set: { document = $0 }),
            allowsEditing: false,
            toolbar: .custom { _ in EmptyView() }
        )
        let controller = try host.makeController()
        controller.allowsEditing = false
        try controller.insertText("Hello")
        let context = host.makeToolbarContext(for: controller)
        XCTAssertFalse(context.allowsEditing)
        context.toggleMark("bold")
        XCTAssertEqual(controller.state.doc.content[0].plainText, "")
    }

    func testBuiltInBarUsesContextActionsIncludingLink() throws {
        var document = emptyDoc
        let host = WysEditorHost(
            document: Binding(get: { document }, set: { document = $0 })
        )
        let controller = try host.makeController()
        try controller.insertText("Hello")
        let id = controller.state.doc.content[0].id
        try controller.setSelection(WysSelection(
            anchor: WysPoint(id: id, offset: 0),
            head: WysPoint(id: id, offset: 5)
        ))
        let context = host.makeToolbarContext(for: controller)
        context.setLink("https://example.com")
        XCTAssertTrue(try controller.exportJSON().contains("https://example.com"))
        context.setBlock("heading", 1)
        XCTAssertEqual(controller.state.doc.content[0].type, "heading")
        context.insertImage(src: "assets/placeholder.jpg")
        XCTAssertTrue(controller.state.doc.content.contains(where: { $0.type == "image" && $0.src == "assets/placeholder.jpg" }))
    }
}

private let emptyDoc = #"{"type":"doc","id":"doc","content":[{"type":"paragraph","id":"p1","content":[]}]}"#
