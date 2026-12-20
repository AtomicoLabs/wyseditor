import Foundation

#if canImport(UIKit)
import UIKit
#elseif canImport(AppKit)
import AppKit
#endif

enum EditorRenderer {
    static func attributed(_ doc: WysDocument, theme: EditorTheme) -> NSAttributedString {
        let out = NSMutableAttributedString()
        render(nodes: doc.content, into: out, theme: theme, style: .paragraph, listMarker: nil)
        return out
    }

    private enum BlockStyle {
        case paragraph, heading(Int), quote, aside, list
    }

    private static func render(
        nodes: [WysNode],
        into out: NSMutableAttributedString,
        theme: EditorTheme,
        style: BlockStyle,
        listMarker: String?
    ) {
        for (index, node) in nodes.enumerated() {
            if index > 0 { out.append(NSAttributedString(string: "\n")) }
            switch node.type {
            case "heading":
                appendTextBlock(node, into: out, theme: theme, style: .heading(node.level ?? 1), prefix: nil)
            case "quote":
                render(nodes: node.content ?? [], into: out, theme: theme, style: .quote, listMarker: nil)
            case "aside":
                render(nodes: node.content ?? [], into: out, theme: theme, style: .aside, listMarker: "▸ ")
            case "bulletList", "orderedList", "taskList":
                let items = node.content ?? []
                for (i, item) in items.enumerated() {
                    if i > 0 { out.append(NSAttributedString(string: "\n")) }
                    let marker: String
                    if node.type == "orderedList" {
                        marker = "\((node.start ?? 1) + i). "
                    } else if node.type == "taskList" {
                        marker = (item.checked ?? false) ? "☑ " : "☐ "
                    } else {
                        marker = "• "
                    }
                    render(nodes: item.content ?? [], into: out, theme: theme, style: .list, listMarker: marker)
                }
            case "horizontalRule":
                out.append(styled("———", theme: theme, style: .paragraph, marks: [], id: node.id))
            case "image":
                out.append(imageAttachment(node, theme: theme))
                if let caption = node.caption, !caption.isEmpty {
                    out.append(NSAttributedString(string: "\n"))
                    out.append(styled(caption, theme: theme, style: .paragraph, marks: [], id: node.id))
                }
            default:
                appendTextBlock(node, into: out, theme: theme, style: style, prefix: listMarker)
            }
        }
    }

    private static func imageAttachment(_ node: WysNode, theme: EditorTheme) -> NSAttributedString {
        let attachment = NSTextAttachment()
        if let src = node.src, let image = loadImage(src) {
            attachment.image = image
        }
        let rendered = NSMutableAttributedString(attachment: attachment)
        rendered.addAttribute(NSAttributedString.Key("wys.id"), value: node.id, range: NSRange(location: 0, length: rendered.length))
        _ = theme
        return rendered
    }

    private static func loadImage(_ src: String) -> WysImage? {
        if src.hasPrefix("data:"), let comma = src.firstIndex(of: ",") {
            let encoded = String(src[src.index(after: comma)...])
            if let data = Data(base64Encoded: encoded) {
                return WysImage(data: data)
            }
        }
        if let url = URL(string: src), url.isFileURL {
            return WysImage(contentsOfFile: url.path)
        }
        if FileManager.default.fileExists(atPath: src) {
            return WysImage(contentsOfFile: src)
        }
        return nil
    }

    private static func appendTextBlock(
        _ node: WysNode,
        into out: NSMutableAttributedString,
        theme: EditorTheme,
        style: BlockStyle,
        prefix: String?
    ) {
        if let prefix {
            out.append(styled(prefix, theme: theme, style: style, marks: [], id: node.id))
        }
        let content = node.content ?? []
        if content.isEmpty {
            out.append(styled("", theme: theme, style: style, marks: [], id: node.id))
            return
        }
        for child in content {
            if child.type == "hardBreak" {
                out.append(styled("\u{2028}", theme: theme, style: style, marks: [], id: child.id))
            } else {
                out.append(styled(child.text ?? "", theme: theme, style: style, marks: child.marks ?? [], id: child.id))
            }
        }
    }

    private static func styled(
        _ text: String,
        theme: EditorTheme,
        style: BlockStyle,
        marks: [WysMark],
        id: String
    ) -> NSAttributedString {
        var font = theme.bodyFont
        var color = theme.textColor
        switch style {
        case .heading(let level):
            font = theme.headingFont(level: level)
        case .quote:
            font = italic(theme.bodyFont)
            color = theme.secondaryColor
        case .aside:
            color = theme.secondaryColor
        default:
            break
        }
        var traitsBold = false
        var traitsItalic = false
        var underline = false
        var strike = false
        for mark in marks {
            switch mark.type {
            case "bold": traitsBold = true
            case "italic": traitsItalic = true
            case "underline": underline = true
            case "strike": strike = true
            case "code": font = theme.monoFont
            case "fontFamily":
                if let name = mark.name, let custom = WysFont(name: name, size: font.pointSize) {
                    font = custom
                }
            case "fontSize":
                if let size = mark.size {
                    font = WysFont(descriptor: font.fontDescriptor, size: size) ?? font
                }
            case "link":
                color = theme.accentColor
                underline = true
            default:
                break
            }
        }
        if traitsBold { font = bold(font) }
        if traitsItalic { font = italic(font) }
        var attrs: [NSAttributedString.Key: Any] = [
            .font: font,
            .foregroundColor: color,
            .paragraphStyle: paragraphStyle(theme: theme, style: style),
            NSAttributedString.Key("wys.id"): id,
        ]
        if underline { attrs[.underlineStyle] = NSUnderlineStyle.single.rawValue }
        if strike { attrs[.strikethroughStyle] = NSUnderlineStyle.single.rawValue }
        return NSAttributedString(string: text, attributes: attrs)
    }

    private static func paragraphStyle(theme: EditorTheme, style: BlockStyle) -> NSParagraphStyle {
        let paragraph = NSMutableParagraphStyle()
        switch style {
        case .quote, .aside:
            paragraph.headIndent = theme.quoteInset
            paragraph.firstLineHeadIndent = theme.quoteInset
        case .list:
            paragraph.headIndent = theme.listInset
            paragraph.firstLineHeadIndent = theme.listInset
        default:
            break
        }
        return paragraph
    }

    private static func bold(_ font: WysFont) -> WysFont {
        #if canImport(UIKit)
        let desc = font.fontDescriptor.withSymbolicTraits(font.fontDescriptor.symbolicTraits.union(.traitBold))
        return desc.map { UIFont(descriptor: $0, size: font.pointSize) } ?? font
        #else
        let desc = font.fontDescriptor.withSymbolicTraits(font.fontDescriptor.symbolicTraits.union(.bold))
        return NSFont(descriptor: desc, size: font.pointSize) ?? font
        #endif
    }

    private static func italic(_ font: WysFont) -> WysFont {
        #if canImport(UIKit)
        let desc = font.fontDescriptor.withSymbolicTraits(font.fontDescriptor.symbolicTraits.union(.traitItalic))
        return desc.map { UIFont(descriptor: $0, size: font.pointSize) } ?? font
        #else
        let desc = font.fontDescriptor.withSymbolicTraits(font.fontDescriptor.symbolicTraits.union(.italic))
        return NSFont(descriptor: desc, size: font.pointSize) ?? font
        #endif
    }
}
