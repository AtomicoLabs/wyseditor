#if canImport(UIKit)
import UIKit
import XCTest
@testable import WysEditor

@MainActor
final class IOSGate17Tests: XCTestCase {
    func testIOSInsetsAndReviewReloadSkip() throws {
        var theme = EditorTheme.standard
        theme.quoteInset = 32
        theme.listInset = 24
        let quote = try EditorController(
            documentJSON: #"{"type":"doc","id":"doc","content":[{"type":"quote","id":"q1","content":[{"type":"paragraph","id":"p1","content":[{"type":"text","id":"t1","text":"Quoted"}]}]}]}"#,
            theme: theme
        )
        let style = quote.attributedString().attribute(.paragraphStyle, at: 0, effectiveRange: nil) as? NSParagraphStyle
        XCTAssertEqual(style?.headIndent, 32)

        let controller = try EditorController()
        try controller.insertText("Hello")
        let id = controller.state.doc.content[0].id
        let view = EditorTextView(controller: controller)
        view.frame = CGRect(x: 0, y: 0, width: 320, height: 200)
        view.reload()
        let before = view.reloadCount
        view.applyReview(markedBlockIDs: [id], noteSpans: [], revealBlockID: nil)
        XCTAssertEqual(view.reloadCount, before)
        XCTAssertTrue(view.hasMarginMark(for: id))
    }
}
#endif
