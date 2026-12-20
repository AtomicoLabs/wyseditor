import XCTest
@testable import WysEditor
import SwiftUI

@MainActor
final class Gate10Tests: XCTestCase {
    func testManuscriptProfileHidesTaskUnderlineCodeAndFonts() {
        let profile = EditorProfile.manuscript
        XCTAssertFalse(profile.allowsTaskList)
        XCTAssertFalse(profile.allowsUnderline)
        XCTAssertFalse(profile.allowsInlineCode)
        XCTAssertFalse(profile.allowsFonts)
        XCTAssertTrue(profile.allowsAside)
        XCTAssertTrue(profile.allowsImage)
        XCTAssertEqual(profile.toolbarCommands.contains("task"), false)
        XCTAssertEqual(profile.toolbarCommands.contains("underline"), false)
        XCTAssertEqual(profile.toolbarCommands.contains("code"), false)
    }

    func testStandardProfileKeepsFullEditor() {
        let profile = EditorProfile.standard
        XCTAssertTrue(profile.allowsTaskList)
        XCTAssertTrue(profile.allowsUnderline)
        XCTAssertTrue(profile.allowsInlineCode)
        XCTAssertTrue(profile.allowsFonts)
        XCTAssertTrue(profile.toolbarCommands.contains("task"))
    }

    func testManuscriptControllerBlocksDisabledCommands() throws {
        let controller = try EditorController(profile: .manuscript)
        try controller.insertText("Hello")
        try controller.setBlock("taskList")
        XCTAssertEqual(controller.state.doc.content[0].type, "paragraph")
        try controller.toggleMark("underline")
        XCTAssertFalse((controller.state.doc.content[0].content ?? []).contains(where: { ($0.marks ?? []).contains(where: { $0.type == "underline" }) }))
        try controller.toggleMark("code")
        XCTAssertFalse((controller.state.doc.content[0].content ?? []).contains(where: { ($0.marks ?? []).contains(where: { $0.type == "code" }) }))
    }

    func testSwiftUIHostSmoke() throws {
        var document = #"{"type":"doc","id":"doc","content":[{"type":"paragraph","id":"p1","content":[]}]}"#
        var changed = 0
        let host = WysEditorHost(
            document: Binding(get: { document }, set: { document = $0 }),
            profile: .manuscript,
            onChange: { _ in changed += 1 }
        )
        XCTAssertEqual(host.profile, .manuscript)
        let controller = try host.makeController()
        try controller.insertText("Hi")
        host.publishChange(from: controller)
        XCTAssertTrue(document.contains("Hi"))
        XCTAssertEqual(changed, 1)
    }

    func testImageUploaderStoresReturnedSrc() async throws {
        let controller = try EditorController(profile: .manuscript)
        let uploader = FakeUploader()
        let src = try await controller.insertImage(bytes: Data([0xFF, 0xD8]), filename: "pier.jpg", uploader: uploader)
        XCTAssertEqual(src, "assets/pier.jpg")
        XCTAssertEqual(controller.state.doc.content.contains(where: {
            $0.type == "image" && $0.src == "assets/pier.jpg"
        }), true)
    }

    func testManuscriptShortcutsSkipTaskAndCode() throws {
        let controller = try EditorController(profile: .manuscript)
        try controller.insertText("[ ] ")
        XCTAssertEqual(controller.state.doc.content[0].type, "paragraph")
        try controller.loadDocument(#"{"type":"doc","id":"doc","content":[{"type":"paragraph","id":"p1","content":[]}]}"#)
        try controller.insertText("`code`")
        let marks = controller.state.doc.content[0].content?.flatMap { $0.marks ?? [] } ?? []
        XCTAssertFalse(marks.contains(where: { $0.type == "code" }))
    }
}

private struct FakeUploader: ImageUploading {
    func upload(bytes: Data, filename: String) async throws -> String {
        "assets/\(filename)"
    }
}
