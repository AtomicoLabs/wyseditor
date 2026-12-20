import Foundation
#if canImport(UIKit)
import UIKit
#elseif canImport(AppKit)
import AppKit
#endif

enum EditorReview {
    static func reviewIDs(in doc: WysDocument) -> [String] {
        var ids: [String] = []
        for node in doc.content {
            if ["bulletList", "orderedList", "taskList"].contains(node.type) {
                ids.append(contentsOf: (node.content ?? []).map(\.id))
            } else {
                ids.append(node.id)
            }
        }
        return ids
    }

    static func textIDs(for atom: String, in doc: WysDocument) -> Set<String> {
        if let node = find(atom, in: doc.content) {
            return collectIDs(node)
        }
        return [atom]
    }

    static func range(for atom: String, in text: NSAttributedString, doc: WysDocument) -> NSRange? {
        let ids = textIDs(for: atom, in: doc)
        var found: NSRange?
        text.enumerateAttribute(NSAttributedString.Key("wys.id"), in: NSRange(location: 0, length: text.length)) { value, range, _ in
            guard let id = value as? String, ids.contains(id) else { return }
            if let current = found {
                let start = min(current.location, range.location)
                let end = max(current.location + current.length, range.location + range.length)
                found = NSRange(location: start, length: end - start)
            } else {
                found = range
            }
        }
        if found == nil, text.length == 0, reviewIDs(in: doc).contains(atom) {
            return NSRange(location: 0, length: 0)
        }
        return found
    }

    private static func find(_ id: String, in nodes: [WysNode]) -> WysNode? {
        for node in nodes {
            if node.id == id { return node }
            if let nested = find(id, in: node.content ?? []) { return nested }
        }
        return nil
    }

    private static func collectIDs(_ node: WysNode) -> Set<String> {
        var ids: Set<String> = [node.id]
        for child in node.content ?? [] {
            ids.formUnion(collectIDs(child))
        }
        return ids
    }
}
