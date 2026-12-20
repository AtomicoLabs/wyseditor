#if canImport(UIKit)
import SwiftUI
import XCTest
@testable import WysEditor

@MainActor
final class IOSGate14Tests: XCTestCase {
    func testIOSCustomToolbarContextAndBold() throws {
        var document = #"{"type":"doc","id":"doc","content":[{"type":"paragraph","id":"p1","content":[]}]}"#
        let host = WysEditorHost(
            document: Binding(get: { document }, set: { document = $0 }),
            profile: .manuscript,
            horizontalInset: 16,
            toolbar: .custom { context in
                Text(context.formatting.block)
            }
        )
        XCTAssertEqual(host.toolbarKind, .custom)
        XCTAssertFalse(host.showsBuiltInToolbar)
        let controller = try host.makeController()
        try controller.insertText("Hello")
        let id = controller.state.doc.content[0].id
        try controller.setSelection(WysSelection(
            anchor: WysPoint(id: id, offset: 0),
            head: WysPoint(id: id, offset: 5)
        ))
        var context = host.makeToolbarContext(for: controller)
        XCTAssertEqual(context.profile, .manuscript)
        XCTAssertEqual(context.horizontalInset, 16)
        XCTAssertFalse(context.commands.contains("task"))
        context.toggleMark("bold")
        context = host.makeToolbarContext(for: controller)
        XCTAssertTrue(context.formatting.marks.contains("bold"))
        XCTAssertTrue(try controller.exportJSON().contains("\"bold\""))
    }

    func testIOSHiddenAndReadOnlyToolbar() throws {
        var document = #"{"type":"doc","id":"doc","content":[{"type":"paragraph","id":"p1","content":[]}]}"#
        let hidden = WysEditorHost(
            document: Binding(get: { document }, set: { document = $0 }),
            toolbar: .hidden
        )
        XCTAssertFalse(hidden.showsBuiltInToolbar)
        let readOnly = WysEditorHost(
            document: Binding(get: { document }, set: { document = $0 }),
            allowsEditing: false,
            toolbar: .custom { _ in EmptyView() }
        )
        let controller = try readOnly.makeController()
        controller.allowsEditing = false
        let context = readOnly.makeToolbarContext(for: controller)
        XCTAssertFalse(context.allowsEditing)
    }
}
#endif
