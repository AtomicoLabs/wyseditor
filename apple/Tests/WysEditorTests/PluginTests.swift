import XCTest
@testable import WysEditor

@MainActor
final class PluginTests: XCTestCase {
    func testPlugin() throws {
        let controller = try EditorController()
        try controller.insertText("Todo")
        try controller.setBlock("taskList")
        try controller.apply(["op": "toggleTask"])
        XCTAssertEqual(controller.state.doc.content[0].type, "taskList")
        XCTAssertEqual(controller.state.doc.content[0].content?.first?.checked, true)
        try controller.apply([
            "op": "insertImage",
            "src": "https://cdn.example/a.jpg",
            "alt": "Pier",
            "caption": "North pier",
        ])
        XCTAssertTrue(containsImage(controller.state.doc.content))
        XCTAssertTrue(controller.attributedString().string.contains("North pier") || controller.attributedString().string.contains("Pier"))
        let md = try controller.session.export("markdown")
        XCTAssertTrue(md.contains("cdn.example"))
    }
}

private func containsImage(_ nodes: [WysNode]) -> Bool {
    nodes.contains { $0.type == "image" || containsImage($0.content ?? []) }
}
