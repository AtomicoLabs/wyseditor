import Foundation

enum EditorSelectionRange {
    static func range(for selection: WysSelection, in text: NSAttributedString, doc: WysDocument) -> NSRange {
        EditorSelection.range(for: selection, in: text, doc: doc)
    }
}

enum EditorSelection {
    static func textBlocks(_ nodes: [WysNode]) -> [WysNode] {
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

    static func range(for selection: WysSelection, in text: NSAttributedString, doc: WysDocument) -> NSRange {
        let start = location(for: selection.anchor, in: text, doc: doc)
        let end = location(for: selection.head, in: text, doc: doc)
        return NSRange(location: min(start, end), length: abs(end - start))
    }

    static func selection(from range: NSRange, in text: NSAttributedString, doc: WysDocument) -> WysSelection {
        let points = caretPoints(in: text, doc: doc)
        let anchor = points[safe: range.location] ?? points.last ?? WysPoint(id: doc.id, offset: 0)
        let headIndex = range.location + range.length
        let head = points[safe: headIndex] ?? points.last ?? anchor
        return WysSelection(anchor: anchor, head: head)
    }

    static func location(block: Int, offset: Int, in text: NSAttributedString, doc: WysDocument) -> Int {
        let blocks = textBlocks(doc.content)
        guard blocks.indices.contains(block) else { return 0 }
        return location(for: WysPoint(id: blocks[block].id, offset: offset), in: text, doc: doc)
    }

    static func location(for point: WysPoint, in text: NSAttributedString, doc: WysDocument) -> Int {
        let points = caretPoints(in: text, doc: doc)
        if let index = points.firstIndex(where: { $0.id == point.id && $0.offset == point.offset }) {
            return index
        }
        if let block = textBlocks(doc.content).first(where: { $0.id == point.id }) {
            if let child = childPoint(block, offset: point.offset) {
                if let index = points.firstIndex(where: { $0.id == child.id && $0.offset == child.offset }) {
                    return index
                }
            }
        }
        return points.firstIndex(where: { $0.id == point.id }) ?? 0
    }

    private static func caretPoints(in text: NSAttributedString, doc: WysDocument) -> [WysPoint] {
        let blocks = textBlocks(doc.content)
        let fallback = WysPoint(id: blocks.first?.id ?? doc.id, offset: 0)
        var points = Array(repeating: fallback, count: text.length + 1)
        let ns = text.string as NSString
        text.enumerateAttribute(NSAttributedString.Key("wys.id"), in: NSRange(location: 0, length: text.length)) { value, range, _ in
            guard let id = value as? String else { return }
            let run = ns.substring(with: range)
            for utf16 in 0...range.length {
                let grapheme = ns.substring(with: NSRange(location: range.location, length: utf16)).count
                points[range.location + utf16] = WysPoint(id: id, offset: grapheme)
                _ = run
            }
        }
        var blockIndex = 0
        for i in 0..<text.length {
            if ns.character(at: i) == 10 {
                blockIndex += 1
                if blocks.indices.contains(blockIndex) {
                    points[i + 1] = startPoint(blocks[blockIndex])
                }
            }
        }
        if let last = blocks.last, last.plainText.isEmpty {
            points[text.length] = startPoint(last)
        }
        return points
    }

    private static func startPoint(_ block: WysNode) -> WysPoint {
        if let child = block.content?.first {
            return WysPoint(id: child.id, offset: 0)
        }
        return WysPoint(id: block.id, offset: 0)
    }

    private static func childPoint(_ block: WysNode, offset: Int) -> WysPoint? {
        var remaining = offset
        for child in block.content ?? [] {
            let len = child.plainText.count
            if remaining <= len {
                return WysPoint(id: child.id, offset: remaining)
            }
            remaining -= len
        }
        if let last = block.content?.last {
            return WysPoint(id: last.id, offset: last.plainText.count)
        }
        return WysPoint(id: block.id, offset: 0)
    }
}

private extension Array {
    subscript(safe index: Int) -> Element? {
        indices.contains(index) ? self[index] : nil
    }
}
