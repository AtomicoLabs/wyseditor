#if canImport(UIKit)
import SwiftUI
import UIKit
import XCTest
@testable import WysEditor

@MainActor
final class IOSGate10Tests: XCTestCase {
    func testManuscriptProfileHidesDisabledCommands() throws {
        let profile = EditorProfile.manuscript
        XCTAssertFalse(profile.toolbarCommands.contains("task"))
        XCTAssertFalse(profile.toolbarCommands.contains("underline"))
        XCTAssertFalse(profile.toolbarCommands.contains("code"))
        let controller = try EditorController(profile: .manuscript)
        try controller.insertText("Hello")
        try controller.setBlock("taskList")
        XCTAssertEqual(controller.state.doc.content[0].type, "paragraph")
        try controller.toggleMark("underline")
        try controller.toggleMark("code")
        let marks = controller.state.doc.content[0].content?.flatMap { $0.marks ?? [] } ?? []
        XCTAssertFalse(marks.contains(where: { $0.type == "underline" || $0.type == "code" }))
    }

    func testSwiftUIHostSmoke() throws {
        var document = #"{"type":"doc","id":"doc","content":[{"type":"paragraph","id":"p1","content":[]}]}"#
        var changed = 0
        let host = WysEditorHost(
            document: Binding(get: { document }, set: { document = $0 }),
            profile: .manuscript,
            onChange: { _ in changed += 1 }
        )
        let controller = try host.makeController()
        try controller.insertText("Hi")
        host.publishChange(from: controller)
        XCTAssertTrue(document.contains("Hi"))
        XCTAssertEqual(changed, 1)
    }

    func testImageUploaderStoresReturnedSrc() async throws {
        let controller = try EditorController(profile: .manuscript)
        let src = try await controller.insertImage(bytes: Data([0xFF, 0xD8]), filename: "pier.jpg", uploader: FakeUploader())
        XCTAssertEqual(src, "assets/pier.jpg")
        XCTAssertTrue(controller.state.doc.content.contains(where: { $0.type == "image" && $0.src == "assets/pier.jpg" }))
    }
}

private struct FakeUploader: ImageUploading {
    func upload(bytes: Data, filename: String) async throws -> String {
        "assets/\(filename)"
    }
}
#endif
