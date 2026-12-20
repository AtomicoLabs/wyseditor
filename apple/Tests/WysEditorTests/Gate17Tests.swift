import SwiftUI
import XCTest
@testable import WysEditor

#if canImport(UIKit)
import UIKit
#elseif canImport(AppKit)
import AppKit
#endif

@MainActor
final class Gate17Tests: XCTestCase {
    func testQuoteAndAsideUseQuoteInset() throws {
        var theme = EditorTheme.standard
        theme.quoteInset = 40
        let quote = try EditorController(
            documentJSON: #"{"type":"doc","id":"doc","content":[{"type":"quote","id":"q1","content":[{"type":"paragraph","id":"p1","content":[{"type":"text","id":"t1","text":"Quoted"}]}]}]}"#,
            theme: theme
        )
        XCTAssertEqual(headIndent(of: quote.attributedString()), 40)

        let aside = try EditorController(
            documentJSON: #"{"type":"doc","id":"doc","content":[{"type":"aside","id":"a1","content":[{"type":"paragraph","id":"p1","content":[{"type":"text","id":"t1","text":"Aside"}]}]}]}"#,
            theme: theme
        )
        XCTAssertEqual(headIndent(of: aside.attributedString()), 40)
    }

    func testListsUseListInset() throws {
        var theme = EditorTheme.standard
        theme.listInset = 28
        let controller = try EditorController(
            documentJSON: #"{"type":"doc","id":"doc","content":[{"type":"bulletList","id":"l1","content":[{"type":"listItem","id":"i1","content":[{"type":"paragraph","id":"p1","content":[{"type":"text","id":"t1","text":"Item"}]}]}]}]}"#,
            theme: theme
        )
        XCTAssertEqual(headIndent(of: controller.attributedString()), 28)
    }

    func testCustomToolbarContextUsesHorizontalInset() throws {
        var document = #"{"type":"doc","id":"doc","content":[{"type":"paragraph","id":"p1","content":[]}]}"#
        let host = WysEditorHost(
            document: Binding(get: { document }, set: { document = $0 }),
            horizontalInset: 72,
            toolbar: .custom { context in
                Text("bar").padding(.horizontal, context.horizontalInset)
            }
        )
        let controller = try host.makeController()
        let context = host.makeToolbarContext(for: controller)
        XCTAssertEqual(context.horizontalInset, 72)
    }

    func testReviewPropChangesDoNotReloadDocument() throws {
        let controller = try EditorController()
        try controller.insertText("Hello")
        let id = controller.state.doc.content[0].id
        let view = EditorTextView(controller: controller)
        view.reload()
        let beforeJSON = try controller.exportJSON()
        let beforeReloads = view.reloadCount
        view.applyReview(
            markedBlockIDs: [id],
            noteSpans: [NoteSpan(id: "n1", blockID: id, range: 0..<5)],
            revealBlockID: id
        )
        XCTAssertEqual(try controller.exportJSON(), beforeJSON)
        XCTAssertEqual(view.reloadCount, beforeReloads)
        XCTAssertTrue(view.hasMarginMark(for: id))
        XCTAssertTrue(view.hasNotePaint("n1"))
    }

    func testThemeAndInsetChangesRefreshPaint() throws {
        let controller = try EditorController()
        try controller.insertText("Hello")
        let view = EditorTextView(controller: controller)
        view.reload()
        let before = view.reloadCount
        var theme = controller.theme
        theme.quoteInset = 36
        theme.canvasColor = theme.accentColor
        controller.theme = theme
        view.refreshPaint(theme: theme, horizontalInset: 72)
        XCTAssertGreaterThan(view.reloadCount, before)
        #if canImport(UIKit)
        XCTAssertEqual(view.textContainerInset.left, 72)
        #else
        XCTAssertEqual(view.textContainerInset.width, 72)
        #endif
    }

    func testTypingStillReloadsAndRestoresCaret() throws {
        let controller = try EditorController()
        let view = EditorTextView(controller: controller)
        #if canImport(UIKit)
        _ = view.textView(view, shouldChangeTextIn: NSRange(location: 0, length: 0), replacementText: "H")
        _ = view.textView(view, shouldChangeTextIn: NSRange(location: 1, length: 0), replacementText: "i")
        XCTAssertEqual(view.selectedRange.location, 2)
        #else
        view.insertText("H", replacementRange: NSRange(location: 0, length: 0))
        view.insertText("i", replacementRange: NSRange(location: 1, length: 0))
        XCTAssertEqual(view.selectedRange().location, 2)
        #endif
        XCTAssertEqual(controller.state.doc.content[0].plainText, "Hi")
        XCTAssertGreaterThan(view.reloadCount, 0)
    }

    private func headIndent(of text: NSAttributedString) -> CGFloat {
        guard text.length > 0 else { return 0 }
        let style = text.attribute(.paragraphStyle, at: 0, effectiveRange: nil) as? NSParagraphStyle
        return style?.headIndent ?? 0
    }
}
