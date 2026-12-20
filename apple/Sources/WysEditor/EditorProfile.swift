import Foundation

public enum EditorProfile: String, Equatable, Sendable {
    case standard
    case manuscript

    public var allowsTaskList: Bool { self == .standard }
    public var allowsUnderline: Bool { self == .standard }
    public var allowsInlineCode: Bool { self == .standard }
    public var allowsFonts: Bool { self == .standard }
    public var allowsAside: Bool { true }
    public var allowsImage: Bool { true }

    public var toolbarCommands: [String] {
        switch self {
        case .standard:
            return [
                "bold", "italic", "underline", "strike", "code", "link", "font",
                "heading", "quote", "aside", "bulletList", "orderedList", "task",
                "divider", "image",
            ]
        case .manuscript:
            return [
                "bold", "italic", "strike", "link",
                "heading", "quote", "aside", "bulletList", "orderedList",
                "divider", "image",
            ]
        }
    }
}
