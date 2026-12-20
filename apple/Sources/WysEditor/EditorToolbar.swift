import Foundation
import SwiftUI

public enum EditorToolbarKind: String, Equatable, Sendable {
    case builtIn
    case hidden
    case custom
}

public enum EditorToolbar<Content: View> {
    case builtIn
    case hidden
    case custom((EditorToolbarContext) -> Content)

    public var kind: EditorToolbarKind {
        switch self {
        case .builtIn: return .builtIn
        case .hidden: return .hidden
        case .custom: return .custom
        }
    }
}

public struct EditorFormatting: Equatable, Sendable {
    public var block: String
    public var headingLevel: Int?
    public var marks: Set<String>
    public var canIndent: Bool
    public var canOutdent: Bool
    public var canUndo: Bool
    public var canRedo: Bool

    public init(
        block: String,
        headingLevel: Int? = nil,
        marks: Set<String> = [],
        canIndent: Bool = false,
        canOutdent: Bool = false,
        canUndo: Bool = false,
        canRedo: Bool = false
    ) {
        self.block = block
        self.headingLevel = headingLevel
        self.marks = marks
        self.canIndent = canIndent
        self.canOutdent = canOutdent
        self.canUndo = canUndo
        self.canRedo = canRedo
    }

    public static func from(controller: EditorController) -> EditorFormatting {
        let doc = controller.state.doc
        let caret = controller.state.selection.head.id
        let path = path(to: caret, in: doc.content) ?? []
        var block = "paragraph"
        var headingLevel: Int?
        if let heading = path.last(where: { $0.type == "heading" }) {
            block = "heading"
            headingLevel = heading.level ?? 1
        } else if path.contains(where: { $0.type == "quote" }) {
            block = "quote"
        } else if path.contains(where: { $0.type == "aside" }) {
            block = "aside"
        } else if path.contains(where: { $0.type == "bulletList" }) {
            block = "bulletList"
        } else if path.contains(where: { $0.type == "orderedList" }) {
            block = "orderedList"
        } else if path.contains(where: { $0.type == "taskList" }) {
            block = "taskList"
        } else if let leaf = path.last, leaf.type == "heading" {
            block = "heading"
            headingLevel = leaf.level ?? 1
        }
        return EditorFormatting(
            block: block,
            headingLevel: headingLevel,
            marks: marks(in: doc, selection: controller.state.selection),
            canIndent: canIndent(path: path),
            canOutdent: canOutdent(path: path),
            canUndo: controller.canUndo,
            canRedo: controller.canRedo
        )
    }

    private static func marks(in doc: WysDocument, selection: WysSelection) -> Set<String> {
        var found: Set<String> = []
        let ids = selectedIDs(in: doc, selection: selection)
        walk(doc.content) { node in
            let selected = ids.contains(node.id) || (node.content ?? []).contains(where: { ids.contains($0.id) })
            guard selected else { return }
            for mark in node.marks ?? [] {
                found.insert(mark.type)
            }
            for child in node.content ?? [] {
                for mark in child.marks ?? [] {
                    found.insert(mark.type)
                }
            }
        }
        return found
    }

    private static func selectedIDs(in doc: WysDocument, selection: WysSelection) -> Set<String> {
        var ids: Set<String> = [selection.anchor.id, selection.head.id]
        if selection.anchor.id == selection.head.id { return ids }
        var collecting = false
        walk(doc.content) { node in
            if node.id == selection.anchor.id || node.id == selection.head.id {
                collecting.toggle()
                ids.insert(node.id)
            } else if collecting {
                ids.insert(node.id)
            }
        }
        return ids
    }

    private static func canIndent(path: [WysNode]) -> Bool {
        guard let itemIndex = path.lastIndex(where: { ["listItem", "taskItem"].contains($0.type) }) else {
            return false
        }
        let item = path[itemIndex]
        guard itemIndex > 0 else { return false }
        let list = path[itemIndex - 1]
        let items = list.content ?? []
        guard let index = items.firstIndex(where: { $0.id == item.id }) else { return false }
        return index > 0
    }

    private static func canOutdent(path: [WysNode]) -> Bool {
        path.contains(where: { ["listItem", "taskItem"].contains($0.type) })
    }

    private static func path(to id: String, in nodes: [WysNode]) -> [WysNode]? {
        for node in nodes {
            if node.id == id { return [node] }
            if let child = path(to: id, in: node.content ?? []) {
                return [node] + child
            }
        }
        return nil
    }

    private static func walk(_ nodes: [WysNode], visit: (WysNode) -> Void) {
        for node in nodes {
            visit(node)
            walk(node.content ?? [], visit: visit)
        }
    }
}

public struct EditorToolbarContext {
    public var theme: EditorTheme
    public var horizontalInset: CGFloat
    public var profile: EditorProfile
    public var allowsEditing: Bool
    public var formatting: EditorFormatting
    public var commands: [String]
    public let controller: EditorController
    public var onChange: () -> Void

    public init(
        theme: EditorTheme,
        horizontalInset: CGFloat,
        profile: EditorProfile,
        allowsEditing: Bool,
        formatting: EditorFormatting,
        commands: [String],
        controller: EditorController,
        onChange: @escaping () -> Void = {}
    ) {
        self.theme = theme
        self.horizontalInset = horizontalInset
        self.profile = profile
        self.allowsEditing = allowsEditing
        self.formatting = formatting
        self.commands = commands
        self.controller = controller
        self.onChange = onChange
    }

    public func toggleMark(_ mark: String) {
        guard allowsEditing else { return }
        try? controller.toggleMark(mark)
        onChange()
    }

    public func setBlock(_ block: String, _ level: Int? = nil) {
        guard allowsEditing else { return }
        try? controller.setBlock(block, level: level)
        onChange()
    }

    public func setLink(_ href: String?) {
        guard allowsEditing else { return }
        try? controller.setLink(href)
        onChange()
    }

    public func insertDivider() {
        guard allowsEditing else { return }
        try? controller.insertDivider()
        onChange()
    }

    public func insertImage(src: String, alt: String = "", caption: String = "") {
        guard allowsEditing else { return }
        _ = try? controller.apply([
            "op": "insertImage",
            "src": src,
            "alt": alt,
            "caption": caption,
        ])
        onChange()
    }

    public func indent() {
        guard allowsEditing else { return }
        try? controller.indent()
        onChange()
    }

    public func outdent() {
        guard allowsEditing else { return }
        try? controller.outdent()
        onChange()
    }

    public func undo() {
        guard allowsEditing else { return }
        try? controller.undo()
        onChange()
    }

    public func redo() {
        guard allowsEditing else { return }
        try? controller.redo()
        onChange()
    }
}
