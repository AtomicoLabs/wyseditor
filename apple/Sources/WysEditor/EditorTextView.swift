#if canImport(UIKit)
import UIKit

public final class EditorTextView: UITextView, UITextViewDelegate {
    public let controller: EditorController
    public var markedBlockIDs: Set<String> = [] {
        didSet { refreshMarginMarks() }
    }
    public var revealBlockID: String?
    public var onBlockFrames: (([String: CGRect]) -> Void)?
    public var allowsEditing: Bool = true {
        didSet {
            controller.allowsEditing = allowsEditing
            isEditable = allowsEditing
            isSelectable = true
        }
    }
    public var noteSpans: [NoteSpan] = [] {
        didSet { paintNotes() }
    }
    public var revealNote: NoteReveal?
    public var onSelectNote: ((String) -> Void)?
    public var onSelection: ((NoteSelection?) -> Void)?
    public var onAddNote: ((NoteSelection?) -> Void)?
    public private(set) var reloadCount = 0
    private var applying = false
    private var clipboard = ""
    private var marginMarks: [String: UIView] = [:]

    public init(controller: EditorController) {
        self.controller = controller
        super.init(frame: .zero, textContainer: nil)
        delegate = self
        isScrollEnabled = true
        isSelectable = true
        backgroundColor = controller.theme.canvasColor
        accessibilityLabel = controller.accessibilityLabel()
        let tap = UITapGestureRecognizer(target: self, action: #selector(handleNoteTap(_:)))
        tap.cancelsTouchesInView = false
        addGestureRecognizer(tap)
        reload()
    }

    required init?(coder: NSCoder) { nil }

    public func reload() {
        reloadCount += 1
        applying = true
        attributedText = controller.attributedString()
        selectedRange = EditorSelection.range(for: controller.state.selection, in: attributedText, doc: controller.state.doc)
        applying = false
        accessibilityLabel = controller.accessibilityLabel()
        paintNotes()
        refreshMarginMarks()
        reportBlockFrames()
    }

    public func applyReview(
        markedBlockIDs: Set<String>,
        noteSpans: [NoteSpan],
        revealBlockID: String?
    ) {
        self.markedBlockIDs = markedBlockIDs
        self.noteSpans = noteSpans
        self.revealBlockID = revealBlockID
        paintNotes()
        refreshMarginMarks()
        if revealBlockID != nil {
            revealMarkedBlock()
        }
        reportBlockFrames()
    }

    public func refreshPaint(theme: EditorTheme, horizontalInset: CGFloat) {
        controller.theme = theme
        textContainerInset = UIEdgeInsets(top: 8, left: horizontalInset, bottom: 8, right: horizontalInset)
        backgroundColor = theme.canvasColor
        reload()
    }

    public func syncSelectionFromView() {
        let selection = EditorSelection.selection(from: selectedRange, in: attributedText, doc: controller.state.doc)
        try? controller.setSelection(selection)
        onSelection?(controller.noteSelection())
    }

    public func location(block: Int, offset: Int) -> Int {
        EditorSelection.location(block: block, offset: offset, in: attributedText, doc: controller.state.doc)
    }

    public func coreCaretLocation() -> Int {
        EditorSelection.location(for: controller.state.selection.head, in: attributedText, doc: controller.state.doc)
    }

    public func textViewDidChangeSelection(_ textView: UITextView) {
        if applying { return }
        syncSelectionFromView()
    }

    public func textView(_ textView: UITextView, shouldChangeTextIn range: NSRange, replacementText text: String) -> Bool {
        if applying { return true }
        if markedTextRange != nil { return true }
        if !allowsEditing {
            selectedRange = range
            syncSelectionFromView()
            return false
        }
        do {
            selectedRange = range
            syncSelectionFromView()
            if text == "\t" {
                handleTab(shift: false)
                return false
            } else if text == "\n" {
                try controller.split()
            } else if text.isEmpty {
                if range.length > 0 {
                    try controller.deleteSelection()
                } else {
                    try controller.deleteBackward()
                }
            } else {
                try controller.insertText(text)
            }
            reload()
        } catch {
            return false
        }
        return false
    }

    public override func cut(_ sender: Any?) {
        if !allowsEditing { return }
        syncSelectionFromView()
        clipboard = selectedText()
        UIPasteboard.general.string = clipboard
        try? controller.deleteSelection()
        reload()
    }

    public override func paste(_ sender: Any?) {
        if !allowsEditing { return }
        syncSelectionFromView()
        if let image = UIPasteboard.general.image, let data = image.jpegData(compressionQuality: 0.9) {
            Task { try? await pasteImage(bytes: data, filename: "paste.jpg") }
            return
        }
        let pasted = UIPasteboard.general.string ?? ""
        let text = pasted.isEmpty ? clipboard : pasted
        if !text.isEmpty {
            try? controller.paste(text)
            reload()
        }
    }

    public func pasteImage(bytes: Data, filename: String) async throws {
        guard allowsEditing else { return }
        _ = try await controller.insertImage(bytes: bytes, filename: filename)
        reload()
    }

    private func selectedText() -> String {
        let range = selectedRange
        guard range.length > 0, let text = attributedText?.string else { return clipboard }
        return (text as NSString).substring(with: range)
    }

    @objc public func undo(_ sender: Any?) {
        if !allowsEditing { return }
        try? controller.undo()
        reload()
    }

    @objc public func redo(_ sender: Any?) {
        if !allowsEditing { return }
        try? controller.redo()
        reload()
    }

    public func hasMarginMark(for id: String) -> Bool {
        marginMarks[id] != nil
    }

    public func revealMarkedBlock() {
        guard let id = revealBlockID, let range = EditorReview.range(for: id, in: attributedText, doc: controller.state.doc) else { return }
        scrollRangeToVisible(range)
        layoutIfNeeded()
    }

    public func isBlockVisible(_ id: String) -> Bool {
        guard let rect = blockFrame(id) else { return false }
        return bounds.intersects(rect) || visibleRect.intersects(rect)
    }

    public func reportBlockFrames() {
        layoutIfNeeded()
        var frames: [String: CGRect] = [:]
        for id in EditorReview.reviewIDs(in: controller.state.doc) {
            if let rect = blockFrame(id), bounds.intersects(rect) || visibleRect.intersects(rect) || bounds.height == 0 {
                frames[id] = rect
            }
        }
        onBlockFrames?(frames)
    }

    private func refreshMarginMarks() {
        marginMarks.values.forEach { $0.removeFromSuperview() }
        marginMarks.removeAll()
        layoutIfNeeded()
        for id in markedBlockIDs {
            guard let rect = blockFrame(id) else { continue }
            let mark = UIView(frame: CGRect(x: 2, y: rect.minY, width: 3, height: max(rect.height, 12)))
            mark.backgroundColor = controller.theme.accentColor
            mark.isUserInteractionEnabled = false
            addSubview(mark)
            marginMarks[id] = mark
        }
    }

    private func blockFrame(_ id: String) -> CGRect? {
        guard let range = EditorReview.range(for: id, in: attributedText, doc: controller.state.doc) else { return nil }
        let glyphs = layoutManager.glyphRange(forCharacterRange: range, actualCharacterRange: nil)
        var rect = layoutManager.boundingRect(forGlyphRange: glyphs, in: textContainer)
        rect.origin.x += textContainerInset.left
        rect.origin.y += textContainerInset.top
        if rect.height == 0 { rect.size.height = font?.lineHeight ?? 16 }
        if rect.width == 0 { rect.size.width = max(bounds.width - textContainerInset.left - textContainerInset.right, 1) }
        return rect
    }

    private var visibleRect: CGRect {
        CGRect(origin: contentOffset, size: bounds.size)
    }

    public func hasNotePaint(_ id: String) -> Bool {
        var found = false
        attributedText.enumerateAttribute(NSAttributedString.Key("wys.note"), in: NSRange(location: 0, length: attributedText.length)) { value, _, stop in
            if value as? String == id {
                found = true
                stop.pointee = true
            }
        }
        return found
    }

    public func selectNote(at location: Int) {
        guard location >= 0, location < attributedText.length else { return }
        if let id = attributedText.attribute(NSAttributedString.Key("wys.note"), at: location, effectiveRange: nil) as? String {
            onSelectNote?(id)
        }
    }

    public func revealNotedSpan() {
        guard let id = revealNote?.id, let span = noteSpans.first(where: { $0.id == id }),
              let range = EditorNotes.nsRange(for: span, in: attributedText, doc: controller.state.doc) else { return }
        scrollRangeToVisible(range)
        layoutIfNeeded()
    }

    public func isNoteVisible(_ id: String) -> Bool {
        guard let span = noteSpans.first(where: { $0.id == id }),
              let range = EditorNotes.nsRange(for: span, in: attributedText, doc: controller.state.doc) else { return false }
        let glyphs = layoutManager.glyphRange(forCharacterRange: range, actualCharacterRange: nil)
        var rect = layoutManager.boundingRect(forGlyphRange: glyphs, in: textContainer)
        rect.origin.x += textContainerInset.left
        rect.origin.y += textContainerInset.top
        return bounds.intersects(rect) || visibleRect.intersects(rect)
    }

    public func offersAddNote() -> Bool {
        syncSelectionFromView()
        return controller.noteSelection() != nil
    }

    public func addNoteFromMenu() {
        syncSelectionFromView()
        guard let payload = controller.noteSelection() else { return }
        onAddNote?(payload)
    }

    public func handleTab(shift: Bool) {
        if !allowsEditing { return }
        syncSelectionFromView()
        if shift {
            try? controller.outdent()
        } else {
            try? controller.indent()
        }
        reload()
    }

    public func textView(_ textView: UITextView, editMenuForTextIn range: NSRange, suggestedActions: [UIMenuElement]) -> UIMenu? {
        var actions = suggestedActions
        if offersAddNote() {
            let add = UIAction(title: "Add note") { [weak self] _ in
                self?.addNoteFromMenu()
            }
            actions.append(add)
        }
        return UIMenu(children: actions)
    }

    public override func pressesBegan(_ presses: Set<UIPress>, with event: UIPressesEvent?) {
        if let key = presses.first?.key, key.keyCode == .keyboardTab {
            handleTab(shift: key.modifierFlags.contains(.shift))
            return
        }
        super.pressesBegan(presses, with: event)
    }

    @objc private func handleNoteTap(_ gesture: UITapGestureRecognizer) {
        let point = gesture.location(in: self)
        guard let position = closestPosition(to: point) else { return }
        selectNote(at: offset(from: beginningOfDocument, to: position))
    }

    private func paintNotes() {
        guard attributedText.length >= 0 else { return }
        applying = true
        let selected = selectedRange
        let painted = NSMutableAttributedString(attributedString: controller.attributedString())
        for span in noteSpans {
            guard let range = EditorNotes.nsRange(for: span, in: painted, doc: controller.state.doc), range.length > 0 else { continue }
            painted.addAttribute(.backgroundColor, value: controller.theme.highlightColor, range: range)
            painted.addAttribute(NSAttributedString.Key("wys.note"), value: span.id, range: range)
        }
        attributedText = painted
        selectedRange = selected
        applying = false
    }
}

#elseif canImport(AppKit)
import AppKit

public final class EditorTextView: NSTextView, NSTextViewDelegate {
    public let controller: EditorController
    public var markedBlockIDs: Set<String> = [] {
        didSet { refreshMarginMarks() }
    }
    public var revealBlockID: String?
    public var onBlockFrames: (([String: CGRect]) -> Void)?
    public var allowsEditing: Bool = true {
        didSet {
            controller.allowsEditing = allowsEditing
            isEditable = allowsEditing
            isSelectable = true
        }
    }
    public var noteSpans: [NoteSpan] = [] {
        didSet { paintNotes() }
    }
    public var revealNote: NoteReveal?
    public var onSelectNote: ((String) -> Void)?
    public var onSelection: ((NoteSelection?) -> Void)?
    public var onAddNote: ((NoteSelection?) -> Void)?
    public private(set) var reloadCount = 0
    private var applying = false
    private var marginMarks: [String: NSView] = [:]

    public init(controller: EditorController) {
        self.controller = controller
        let storage = NSTextStorage()
        let layout = NSLayoutManager()
        storage.addLayoutManager(layout)
        let container = NSTextContainer(size: NSSize(width: 640, height: CGFloat.greatestFiniteMagnitude))
        layout.addTextContainer(container)
        super.init(frame: NSRect(x: 0, y: 0, width: 640, height: 480), textContainer: container)
        isRichText = true
        isSelectable = true
        delegate = self
        backgroundColor = controller.theme.canvasColor
        setAccessibilityLabel(controller.accessibilityLabel())
        reload()
    }

    required init?(coder: NSCoder) { nil }

    public func reload() {
        reloadCount += 1
        applying = true
        textStorage?.setAttributedString(controller.attributedString())
        setSelectedRange(EditorSelection.range(for: controller.state.selection, in: attributedString(), doc: controller.state.doc))
        applying = false
        setAccessibilityLabel(controller.accessibilityLabel())
        paintNotes()
        refreshMarginMarks()
        reportBlockFrames()
    }

    public func applyReview(
        markedBlockIDs: Set<String>,
        noteSpans: [NoteSpan],
        revealBlockID: String?
    ) {
        self.markedBlockIDs = markedBlockIDs
        self.noteSpans = noteSpans
        self.revealBlockID = revealBlockID
        paintNotes()
        refreshMarginMarks()
        if revealBlockID != nil {
            revealMarkedBlock()
        }
        reportBlockFrames()
    }

    public func refreshPaint(theme: EditorTheme, horizontalInset: CGFloat) {
        controller.theme = theme
        textContainerInset = NSSize(width: horizontalInset, height: 8)
        backgroundColor = theme.canvasColor
        reload()
    }

    public func syncSelectionFromView() {
        let selection = EditorSelection.selection(from: selectedRange(), in: attributedString(), doc: controller.state.doc)
        try? controller.setSelection(selection)
        onSelection?(controller.noteSelection())
    }

    public func location(block: Int, offset: Int) -> Int {
        EditorSelection.location(block: block, offset: offset, in: attributedString(), doc: controller.state.doc)
    }

    public func coreCaretLocation() -> Int {
        EditorSelection.location(for: controller.state.selection.head, in: attributedString(), doc: controller.state.doc)
    }

    public func textViewDidChangeSelection(_ notification: Notification) {
        if applying { return }
        syncSelectionFromView()
    }

    public override func insertText(_ insertString: Any, replacementRange: NSRange) {
        if applying {
            super.insertText(insertString, replacementRange: replacementRange)
            return
        }
        if hasMarkedText() {
            super.insertText(insertString, replacementRange: replacementRange)
            return
        }
        if !allowsEditing { return }
        let text = (insertString as? String) ?? (insertString as? NSAttributedString)?.string ?? ""
        do {
            if replacementRange.location != NSNotFound {
                setSelectedRange(replacementRange)
            }
            syncSelectionFromView()
            if text == "\t" {
                handleTab(shift: false)
                return
            } else if text == "\n" {
                try controller.split()
            } else {
                try controller.insertText(text)
            }
            reload()
        } catch {}
    }

    public override func insertNewline(_ sender: Any?) {
        if !allowsEditing { return }
        syncSelectionFromView()
        try? controller.split()
        reload()
    }

    public override func insertTab(_ sender: Any?) {
        handleTab(shift: false)
    }

    public override func insertBacktab(_ sender: Any?) {
        handleTab(shift: true)
    }

    public override func menu(for event: NSEvent) -> NSMenu? {
        let menu = super.menu(for: event) ?? NSMenu()
        if offersAddNote() {
            menu.addItem(.separator())
            let item = NSMenuItem(title: "Add note", action: #selector(addNoteMenuItem(_:)), keyEquivalent: "")
            item.target = self
            menu.addItem(item)
        }
        return menu
    }

    @objc private func addNoteMenuItem(_ sender: Any?) {
        addNoteFromMenu()
    }

    public func offersAddNote() -> Bool {
        syncSelectionFromView()
        return controller.noteSelection() != nil
    }

    public func addNoteFromMenu() {
        syncSelectionFromView()
        guard let payload = controller.noteSelection() else { return }
        onAddNote?(payload)
    }

    public func handleTab(shift: Bool) {
        if !allowsEditing { return }
        syncSelectionFromView()
        if shift {
            try? controller.outdent()
        } else {
            try? controller.indent()
        }
        reload()
    }

    public override func deleteBackward(_ sender: Any?) {
        if !allowsEditing { return }
        syncSelectionFromView()
        if selectedRange().length > 0 {
            try? controller.deleteSelection()
        } else {
            try? controller.deleteBackward()
        }
        reload()
    }

    public override func cut(_ sender: Any?) {
        if !allowsEditing { return }
        syncSelectionFromView()
        copy(sender)
        try? controller.deleteSelection()
        reload()
    }

    public override func paste(_ sender: Any?) {
        if !allowsEditing { return }
        syncSelectionFromView()
        if let image = NSImage(pasteboard: NSPasteboard.general),
           let tiff = image.tiffRepresentation,
           let bitmap = NSBitmapImageRep(data: tiff),
           let data = bitmap.representation(using: .jpeg, properties: [:]) {
            Task { try? await pasteImage(bytes: data, filename: "paste.jpg") }
            return
        }
        if let text = NSPasteboard.general.string(forType: .string) {
            try? controller.paste(text)
            reload()
        }
    }

    public func pasteImage(bytes: Data, filename: String) async throws {
        guard allowsEditing else { return }
        _ = try await controller.insertImage(bytes: bytes, filename: filename)
        reload()
    }

    @objc public func undo(_ sender: Any?) {
        if !allowsEditing { return }
        try? controller.undo()
        reload()
    }

    @objc public func redo(_ sender: Any?) {
        if !allowsEditing { return }
        try? controller.redo()
        reload()
    }

    public func commitMarked(_ text: String) {
        if !allowsEditing { return }
        try? controller.insertText(text)
        reload()
    }

    public func hasMarginMark(for id: String) -> Bool {
        marginMarks[id] != nil
    }

    public func revealMarkedBlock() {
        guard let id = revealBlockID, let range = EditorReview.range(for: id, in: attributedString(), doc: controller.state.doc) else { return }
        scrollRangeToVisible(range)
        layoutSubtreeIfNeeded()
    }

    public func isBlockVisible(_ id: String) -> Bool {
        guard let rect = blockFrame(id) else { return false }
        return visibleRect.intersects(rect)
    }

    public func reportBlockFrames() {
        layoutSubtreeIfNeeded()
        var frames: [String: CGRect] = [:]
        for id in EditorReview.reviewIDs(in: controller.state.doc) {
            if let rect = blockFrame(id), visibleRect.intersects(rect) || bounds.height == 0 {
                frames[id] = rect
            }
        }
        onBlockFrames?(frames)
    }

    private func refreshMarginMarks() {
        marginMarks.values.forEach { $0.removeFromSuperview() }
        marginMarks.removeAll()
        layoutSubtreeIfNeeded()
        for id in markedBlockIDs {
            guard let rect = blockFrame(id) else { continue }
            let mark = NSView(frame: NSRect(x: 2, y: rect.minY, width: 3, height: max(rect.height, 12)))
            mark.wantsLayer = true
            mark.layer?.backgroundColor = controller.theme.accentColor.cgColor
            addSubview(mark)
            marginMarks[id] = mark
        }
    }

    private func blockFrame(_ id: String) -> CGRect? {
        guard let layoutManager, let textContainer else { return nil }
        guard let range = EditorReview.range(for: id, in: attributedString(), doc: controller.state.doc) else { return nil }
        let glyphs = layoutManager.glyphRange(forCharacterRange: range, actualCharacterRange: nil)
        var rect = layoutManager.boundingRect(forGlyphRange: glyphs, in: textContainer)
        rect.origin.x += textContainerOrigin.x
        rect.origin.y += textContainerOrigin.y
        if rect.height == 0 { rect.size.height = font?.boundingRectForFont.height ?? 16 }
        if rect.width == 0 { rect.size.width = max(bounds.width, 1) }
        return rect
    }

    public func hasNotePaint(_ id: String) -> Bool {
        var found = false
        attributedString().enumerateAttribute(NSAttributedString.Key("wys.note"), in: NSRange(location: 0, length: attributedString().length)) { value, _, stop in
            if value as? String == id {
                found = true
                stop.pointee = true
            }
        }
        return found
    }

    public func selectNote(at location: Int) {
        guard location >= 0, location < attributedString().length else { return }
        if let id = attributedString().attribute(NSAttributedString.Key("wys.note"), at: location, effectiveRange: nil) as? String {
            onSelectNote?(id)
        }
    }

    public func revealNotedSpan() {
        guard let id = revealNote?.id, let span = noteSpans.first(where: { $0.id == id }),
              let range = EditorNotes.nsRange(for: span, in: attributedString(), doc: controller.state.doc) else { return }
        scrollRangeToVisible(range)
        layoutSubtreeIfNeeded()
    }

    public func isNoteVisible(_ id: String) -> Bool {
        guard let span = noteSpans.first(where: { $0.id == id }),
              let range = EditorNotes.nsRange(for: span, in: attributedString(), doc: controller.state.doc),
              let layoutManager, let textContainer else { return false }
        let glyphs = layoutManager.glyphRange(forCharacterRange: range, actualCharacterRange: nil)
        var rect = layoutManager.boundingRect(forGlyphRange: glyphs, in: textContainer)
        rect.origin.x += textContainerOrigin.x
        rect.origin.y += textContainerOrigin.y
        return visibleRect.intersects(rect)
    }

    public override func mouseDown(with event: NSEvent) {
        super.mouseDown(with: event)
        let point = convert(event.locationInWindow, from: nil)
        let location = characterIndexForInsertion(at: point)
        selectNote(at: location)
    }

    private func paintNotes() {
        applying = true
        let selected = selectedRange()
        let painted = NSMutableAttributedString(attributedString: controller.attributedString())
        for span in noteSpans {
            guard let range = EditorNotes.nsRange(for: span, in: painted, doc: controller.state.doc), range.length > 0 else { continue }
            painted.addAttribute(.backgroundColor, value: controller.theme.highlightColor, range: range)
            painted.addAttribute(NSAttributedString.Key("wys.note"), value: span.id, range: range)
        }
        textStorage?.setAttributedString(painted)
        setSelectedRange(selected)
        applying = false
    }
}
#endif
