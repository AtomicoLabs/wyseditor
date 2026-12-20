#if canImport(UIKit)
import UIKit
import XCTest
@testable import WysEditor

@MainActor
final class IOSGate9Tests: XCTestCase {
    func testTypingReturnBackspaceKeepsCaretAligned() throws {
        let controller = try EditorController()
        let view = EditorTextView(controller: controller)
        type(view, "Hello")
        XCTAssertEqual(controller.state.doc.content[0].plainText, "Hello")
        XCTAssertEqual(view.selectedRange.location, 5)
        _ = view.textView(view, shouldChangeTextIn: NSRange(location: 5, length: 0), replacementText: "\n")
        XCTAssertEqual(controller.state.doc.content.count, 2)
        XCTAssertEqual(view.selectedRange.location, 6)
        type(view, "World")
        XCTAssertEqual(controller.state.doc.content[1].plainText, "World")
        _ = view.textView(view, shouldChangeTextIn: NSRange(location: 11, length: 0), replacementText: "")
        XCTAssertEqual(controller.state.doc.content[1].plainText, "Worl")
        XCTAssertEqual(view.selectedRange.location, 10)
    }

    func testTapWritesSelectionIntoCore() throws {
        let controller = try EditorController()
        let view = EditorTextView(controller: controller)
        type(view, "Hello")
        view.selectedRange = NSRange(location: 2, length: 0)
        view.syncSelectionFromView()
        XCTAssertEqual(controller.state.selection.head.offset, 2)
    }

    func testCutPasteUndoRedo() throws {
        let controller = try EditorController()
        let view = EditorTextView(controller: controller)
        type(view, "Hello")
        view.selectedRange = NSRange(location: 0, length: 5)
        view.syncSelectionFromView()
        view.cut(nil)
        XCTAssertEqual(controller.state.doc.content[0].plainText, "")
        view.paste(nil)
        XCTAssertEqual(controller.state.doc.content[0].plainText, "Hello")
        view.undo(nil)
        XCTAssertNotEqual(controller.state.doc.content[0].plainText, "Hello")
        view.redo(nil)
        XCTAssertEqual(controller.state.doc.content[0].plainText, "Hello")
    }

    func testEssaySessionFixture() throws {
        let url = URL(fileURLWithPath: #filePath)
            .deletingLastPathComponent()
            .deletingLastPathComponent()
            .deletingLastPathComponent()
            .deletingLastPathComponent()
            .appendingPathComponent("fixtures/sessions/essay.json")
        let data = try Data(contentsOf: url)
        let essay = try JSONSerialization.jsonObject(with: data) as! [String: Any]
        let steps = essay["steps"] as! [[String: Any]]
        let controller = try EditorController()
        let view = EditorTextView(controller: controller)
        for (index, step) in steps.enumerated() {
            try apply(step, view: view, controller: controller)
            let expected = EditorSelectionRange.range(for: controller.state.selection, in: view.attributedText ?? NSAttributedString(), doc: controller.state.doc)
            XCTAssertEqual(view.selectedRange.location, expected.location, "step \(index) caret")
            XCTAssertEqual(view.selectedRange.length, expected.length, "step \(index) selection")
        }
        XCTAssertFalse(controller.state.doc.content.isEmpty)
    }

    private func type(_ view: EditorTextView, _ text: String) {
        for ch in text {
            let loc = view.selectedRange.location
            _ = view.textView(view, shouldChangeTextIn: NSRange(location: loc, length: 0), replacementText: String(ch))
        }
    }

    private func apply(_ step: [String: Any], view: EditorTextView, controller: EditorController) throws {
        switch step["do"] as? String {
        case "type":
            type(view, step["text"] as? String ?? "")
        case "enter":
            let loc = view.selectedRange.location
            _ = view.textView(view, shouldChangeTextIn: NSRange(location: loc, length: 0), replacementText: "\n")
        case "backspace":
            let range = view.selectedRange
            if range.length > 0 {
                _ = view.textView(view, shouldChangeTextIn: range, replacementText: "")
            } else {
                _ = view.textView(view, shouldChangeTextIn: NSRange(location: range.location, length: 0), replacementText: "")
            }
        case "click":
            let block = step["block"] as? Int ?? 0
            let offset = step["offset"] as? Int ?? 0
            view.selectedRange = NSRange(location: location(block: block, offset: offset, controller: controller, view: view), length: 0)
            view.syncSelectionFromView()
        case "select":
            let block = step["block"] as? Int ?? 0
            let from = step["from"] as? Int ?? 0
            let to = step["to"] as? Int ?? 0
            let start = location(block: block, offset: from, controller: controller, view: view)
            let end = location(block: block, offset: to, controller: controller, view: view)
            view.selectedRange = NSRange(location: start, length: end - start)
            view.syncSelectionFromView()
        case "selectBlock":
            let block = step["block"] as? Int ?? 0
            let start = location(block: block, offset: 0, controller: controller, view: view)
            let end = location(block: block, offset: blockLength(block, controller: controller), controller: controller, view: view)
            view.selectedRange = NSRange(location: start, length: max(0, end - start))
            view.syncSelectionFromView()
        case "mark":
            try controller.toggleMark(step["mark"] as? String ?? "bold")
            view.reload()
        case "heading":
            try controller.setBlock("heading", level: step["level"] as? Int ?? 1)
            view.reload()
        case "list":
            try controller.setBlock("bulletList")
            view.reload()
        case "cut":
            view.cut(nil)
        case "paste":
            view.paste(nil)
        case "undo":
            view.undo(nil)
        case "redo":
            view.redo(nil)
        default:
            break
        }
    }

    private func caretLocation(_ controller: EditorController, in view: EditorTextView) -> Int {
        view.coreCaretLocation()
    }

    private func location(block: Int, offset: Int, controller: EditorController, view: EditorTextView) -> Int {
        view.location(block: block, offset: offset)
    }

    private func blockLength(_ block: Int, controller: EditorController) -> Int {
        let blocks = textBlocks(controller.state.doc.content)
        guard blocks.indices.contains(block) else { return 0 }
        return blocks[block].plainText.count
    }

    private func textBlocks(_ nodes: [WysNode]) -> [WysNode] {
        var out: [WysNode] = []
        for node in nodes {
            if node.type == "paragraph" || node.type == "heading" {
                out.append(node)
            } else if let content = node.content {
                out.append(contentsOf: textBlocks(content))
            }
        }
        return out
    }
}
#endif
