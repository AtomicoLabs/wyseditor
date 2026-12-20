import Foundation
#if canImport(UIKit)
import UIKit
#elseif canImport(AppKit)
import AppKit
#endif

public final class EditorController: @unchecked Sendable {
    public let session: WysSessionHandle
    public var theme: EditorTheme
    public let profile: EditorProfile
    public var imageUploader: (any ImageUploading)?
    public var onChange: ((String) -> Void)?
    public var allowsEditing = true
    public private(set) var state: WysState

    public init(
        documentJSON: String? = nil,
        theme: EditorTheme = .standard,
        profile: EditorProfile = .standard,
        imageUploader: (any ImageUploading)? = nil
    ) throws {
        self.session = WysSessionHandle(documentJSON: documentJSON)
        self.theme = theme
        self.profile = profile
        self.imageUploader = imageUploader
        self.state = try session.state()
        if profile == .manuscript {
            try apply(["op": "setProfile", "profile": "manuscript"])
        }
    }

    @discardableResult
    public func apply(_ command: [String: Any]) throws -> WysState {
        if !allowsEditing, blocksEditing(command) {
            return state
        }
        if profile == .manuscript, blocked(command) {
            return state
        }
        let before = try? exportJSON()
        state = try session.apply(command)
        if let json = try? exportJSON(), json != before {
            onChange?(json)
        }
        return state
    }

    public func insertText(_ text: String) throws {
        try apply(["op": "insertText", "text": text])
    }

    public func split() throws {
        try apply(["op": "split"])
    }

    public func deleteBackward() throws {
        try apply(["op": "deleteBackward"])
    }

    public func toggleMark(_ mark: String) throws {
        try apply(["op": "toggleMark", "mark": mark])
    }

    public func setBlock(_ block: String, level: Int? = nil) throws {
        var command: [String: Any] = ["op": "setBlock", "block": block]
        if let level { command["level"] = level }
        try apply(command)
    }

    public func setFont(family: String? = nil, size: Double? = nil) throws {
        var command: [String: Any] = ["op": "setFont"]
        if let family { command["family"] = family }
        if let size { command["size"] = size }
        try apply(command)
    }

    public func undo() throws { try apply(["op": "undo"]) }
    public func redo() throws { try apply(["op": "redo"]) }

    public func paste(_ text: String) throws {
        try apply(["op": "paste", "text": text])
    }

    public func setSelection(_ selection: WysSelection) throws {
        try apply([
            "op": "setSelection",
            "selection": [
                "anchor": ["id": selection.anchor.id, "offset": selection.anchor.offset],
                "head": ["id": selection.head.id, "offset": selection.head.offset],
            ],
        ])
    }

    public func deleteSelection() throws {
        try apply(["op": "deleteSelection"])
    }

    public func loadDocument(_ json: String) throws {
        session.replace(documentJSON: json)
        state = try session.state()
        if profile == .manuscript {
            try apply(["op": "setProfile", "profile": "manuscript"])
        }
        if let exported = try? exportJSON() {
            onChange?(exported)
        }
    }

    public func exportJSON() throws -> String {
        try session.export("json")
    }

    public func noteSelection() -> NoteSelection? {
        EditorNotes.selection(in: state.doc, selection: state.selection)
    }

    public func insertImage(
        bytes: Data,
        filename: String,
        alt: String = "",
        caption: String = "",
        uploader: (any ImageUploading)? = nil
    ) async throws -> String {
        let uploader = uploader ?? imageUploader
        guard let uploader else { throw WysError.message("image uploader missing") }
        let src = try await uploader.upload(bytes: bytes, filename: filename)
        try apply([
            "op": "insertImage",
            "src": src,
            "alt": alt,
            "caption": caption,
        ])
        return src
    }

    public func attributedString() -> NSAttributedString {
        EditorRenderer.attributed(state.doc, theme: theme)
    }

    public func accessibilityLabel() -> String {
        state.doc.content.map { node in
            switch node.type {
            case "heading": return "Heading \(node.level ?? 1), \(node.plainText)"
            case "quote": return "Quote, \(node.plainText)"
            case "aside": return "Aside, \(node.plainText)"
            case "bulletList", "orderedList", "taskList": return "List, \(node.plainText)"
            default: return node.plainText
            }
        }.joined(separator: ". ")
    }

    public func replay(_ script: [[String: Any]]) throws {
        for command in script {
            try apply(command)
        }
    }

    private func blocksEditing(_ command: [String: Any]) -> Bool {
        let op = command["op"] as? String
        return op != "setSelection" && op != "moveCaret" && op != "setProfile"
    }

    private func blocked(_ command: [String: Any]) -> Bool {
        let op = command["op"] as? String
        if op == "setBlock", command["block"] as? String == "taskList" { return true }
        if op == "toggleMark", let mark = command["mark"] as? String, mark == "underline" || mark == "code" {
            return true
        }
        if op == "setFont" { return true }
        if op == "toggleTask" { return true }
        return false
    }
}
