import Foundation

public struct NoteSelection: Equatable, Sendable {
    public var blockID: String
    public var quote: String
    public var prefix: String
    public var suffix: String

    public init(blockID: String, quote: String, prefix: String, suffix: String) {
        self.blockID = blockID
        self.quote = quote
        self.prefix = prefix
        self.suffix = suffix
    }
}

public struct NoteSpan: Equatable, Hashable, Sendable {
    public var id: String
    public var blockID: String
    public var range: Range<Int>

    public init(id: String, blockID: String, range: Range<Int>) {
        self.id = id
        self.blockID = blockID
        self.range = range
    }
}

public struct NoteReveal: Equatable, Sendable {
    public var id: String
    public var token: Int

    public init(id: String, token: Int) {
        self.id = id
        self.token = token
    }
}

enum EditorNotes {
    static let context = 24

    static func selection(in doc: WysDocument, selection: WysSelection) -> NoteSelection? {
        guard let startAtom = atom(for: selection.anchor.id, in: doc),
              let endAtom = atom(for: selection.head.id, in: doc),
              startAtom.id == endAtom.id else { return nil }
        let start = localOffset(selection.anchor, atom: startAtom)
        let end = localOffset(selection.head, atom: startAtom)
        let lower = min(start, end)
        let upper = max(start, end)
        guard lower < upper else { return nil }
        let text = startAtom.text
        let quote = slice(text, lower..<upper)
        guard !quote.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty else { return nil }
        let prefix = slice(text, max(0, lower - context)..<lower)
        let suffix = slice(text, upper..<min(text.count, upper + context))
        return NoteSelection(blockID: startAtom.id, quote: quote, prefix: prefix, suffix: suffix)
    }

    static func atom(for id: String, in doc: WysDocument) -> (id: String, text: String, node: WysNode)? {
        for node in doc.content {
            if ["bulletList", "orderedList", "taskList"].contains(node.type) {
                for item in node.content ?? [] {
                    if item.id == id || contains(id, in: item) {
                        return (item.id, item.plainText, item)
                    }
                }
            } else if node.id == id || contains(id, in: node) {
                return (node.id, node.plainText, node)
            }
        }
        return nil
    }

    static func textID(for atomID: String, in doc: WysDocument) -> String {
        guard let atom = atom(for: atomID, in: doc) else { return atomID }
        if atom.node.type == "paragraph" || atom.node.type == "heading" {
            return atom.node.id
        }
        return firstTextID(atom.node) ?? atomID
    }

    static func nsRange(for span: NoteSpan, in text: NSAttributedString, doc: WysDocument) -> NSRange? {
        let textID = textID(for: span.blockID, in: doc)
        let start = EditorSelection.location(for: WysPoint(id: textID, offset: span.range.lowerBound), in: text, doc: doc)
        let end = EditorSelection.location(for: WysPoint(id: textID, offset: span.range.upperBound), in: text, doc: doc)
        guard end >= start else { return nil }
        return NSRange(location: start, length: end - start)
    }

    private static func localOffset(_ point: WysPoint, atom: (id: String, text: String, node: WysNode)) -> Int {
        if point.id == atom.id { return point.offset }
        var cursor = 0
        for block in EditorSelection.textBlocks([atom.node]) {
            if block.id == point.id {
                return cursor + point.offset
            }
            cursor += block.plainText.count
        }
        return point.offset
    }

    private static func contains(_ id: String, in node: WysNode) -> Bool {
        if node.id == id { return true }
        return (node.content ?? []).contains { contains(id, in: $0) }
    }

    private static func firstTextID(_ node: WysNode) -> String? {
        if node.type == "paragraph" || node.type == "heading" { return node.id }
        for child in node.content ?? [] {
            if let id = firstTextID(child) { return id }
        }
        return nil
    }

    private static func slice(_ text: String, _ range: Range<Int>) -> String {
        let lower = text.index(text.startIndex, offsetBy: min(max(range.lowerBound, 0), text.count))
        let upper = text.index(text.startIndex, offsetBy: min(max(range.upperBound, 0), text.count))
        return String(text[lower..<upper])
    }
}
