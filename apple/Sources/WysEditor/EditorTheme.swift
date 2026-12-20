import Foundation
#if canImport(UIKit)
import UIKit
public typealias WysFont = UIFont
public typealias WysColor = UIColor
public typealias WysImage = UIImage
#elseif canImport(AppKit)
import AppKit
public typealias WysFont = NSFont
public typealias WysColor = NSColor
public typealias WysImage = NSImage
#endif

public struct EditorTheme: @unchecked Sendable {
    public var bodyFont: WysFont
    public var headingFonts: [WysFont]
    public var monoFont: WysFont
    public var textColor: WysColor
    public var secondaryColor: WysColor
    public var accentColor: WysColor
    public var highlightColor: WysColor
    public var canvasColor: WysColor
    public var quoteInset: CGFloat
    public var listInset: CGFloat

    public init(
        bodyFont: WysFont,
        headingFonts: [WysFont],
        monoFont: WysFont,
        textColor: WysColor,
        secondaryColor: WysColor,
        accentColor: WysColor,
        highlightColor: WysColor,
        canvasColor: WysColor,
        quoteInset: CGFloat = 16,
        listInset: CGFloat = 22
    ) {
        self.bodyFont = bodyFont
        self.headingFonts = headingFonts
        self.monoFont = monoFont
        self.textColor = textColor
        self.secondaryColor = secondaryColor
        self.accentColor = accentColor
        self.highlightColor = highlightColor
        self.canvasColor = canvasColor
        self.quoteInset = quoteInset
        self.listInset = listInset
    }

    public static var standard: EditorTheme {
        #if canImport(UIKit)
        let body = UIFont.preferredFont(forTextStyle: .body)
        return EditorTheme(
            bodyFont: body,
            headingFonts: [
                .preferredFont(forTextStyle: .largeTitle),
                .preferredFont(forTextStyle: .title1),
                .preferredFont(forTextStyle: .title2),
                .preferredFont(forTextStyle: .title3),
                .preferredFont(forTextStyle: .headline),
                .preferredFont(forTextStyle: .body),
            ],
            monoFont: .monospacedSystemFont(ofSize: body.pointSize, weight: .regular),
            textColor: .label,
            secondaryColor: .secondaryLabel,
            accentColor: .systemBlue,
            highlightColor: .systemYellow.withAlphaComponent(0.35),
            canvasColor: .systemBackground
        )
        #else
        let body = NSFont.systemFont(ofSize: NSFont.systemFontSize)
        return EditorTheme(
            bodyFont: body,
            headingFonts: [
                .systemFont(ofSize: 28, weight: .semibold),
                .systemFont(ofSize: 24, weight: .semibold),
                .systemFont(ofSize: 20, weight: .semibold),
                .systemFont(ofSize: 18, weight: .medium),
                .systemFont(ofSize: 16, weight: .medium),
                .systemFont(ofSize: 14, weight: .medium),
            ],
            monoFont: .monospacedSystemFont(ofSize: body.pointSize, weight: .regular),
            textColor: .labelColor,
            secondaryColor: .secondaryLabelColor,
            accentColor: .controlAccentColor,
            highlightColor: .systemYellow.withAlphaComponent(0.35),
            canvasColor: .textBackgroundColor
        )
        #endif
    }

    public func headingFont(level: Int) -> WysFont {
        let index = min(max(level, 1), 6) - 1
        guard headingFonts.indices.contains(index) else { return bodyFont }
        return headingFonts[index]
    }
}
