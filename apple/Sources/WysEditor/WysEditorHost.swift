import SwiftUI

public struct WysEditorHost<Header: View>: View {
    @Binding public var document: String
    public var profile: EditorProfile
    public var theme: EditorTheme
    public var horizontalInset: CGFloat
    public var onChange: (String) -> Void
    public var imageUploader: (any ImageUploading)?
    public var allowsEditing: Bool
    public var markedBlockIDs: Set<String>
    public var revealBlockID: String?
    public var onBlockFrames: ([String: CGRect]) -> Void
    public var noteSpans: [NoteSpan]
    public var revealNote: NoteReveal?
    public var onSelection: (NoteSelection?) -> Void
    public var onSelectNote: (String) -> Void
    public var header: Header

    @State private var session: HostSession?

    public init(
        document: Binding<String>,
        profile: EditorProfile = .standard,
        theme: EditorTheme = .standard,
        horizontalInset: CGFloat = 16,
        imageUploader: (any ImageUploading)? = nil,
        allowsEditing: Bool = true,
        markedBlockIDs: Set<String> = [],
        revealBlockID: String? = nil,
        onBlockFrames: @escaping ([String: CGRect]) -> Void = { _ in },
        noteSpans: [NoteSpan] = [],
        revealNote: NoteReveal? = nil,
        onSelection: @escaping (NoteSelection?) -> Void = { _ in },
        onSelectNote: @escaping (String) -> Void = { _ in },
        onChange: @escaping (String) -> Void = { _ in },
        @ViewBuilder header: () -> Header
    ) {
        _document = document
        self.profile = profile
        self.theme = theme
        self.horizontalInset = horizontalInset
        self.imageUploader = imageUploader
        self.allowsEditing = allowsEditing
        self.markedBlockIDs = markedBlockIDs
        self.revealBlockID = revealBlockID
        self.onBlockFrames = onBlockFrames
        self.noteSpans = noteSpans
        self.revealNote = revealNote
        self.onSelection = onSelection
        self.onSelectNote = onSelectNote
        self.onChange = onChange
        self.header = header()
    }

    public init(
        document: Binding<String>,
        profile: EditorProfile = .standard,
        theme: EditorTheme = .standard,
        horizontalInset: CGFloat = 16,
        imageUploader: (any ImageUploading)? = nil,
        allowsEditing: Bool = true,
        markedBlockIDs: Set<String> = [],
        revealBlockID: String? = nil,
        onBlockFrames: @escaping ([String: CGRect]) -> Void = { _ in },
        noteSpans: [NoteSpan] = [],
        revealNote: NoteReveal? = nil,
        onSelection: @escaping (NoteSelection?) -> Void = { _ in },
        onSelectNote: @escaping (String) -> Void = { _ in },
        onChange: @escaping (String) -> Void = { _ in }
    ) where Header == EmptyView {
        self.init(
            document: document,
            profile: profile,
            theme: theme,
            horizontalInset: horizontalInset,
            imageUploader: imageUploader,
            allowsEditing: allowsEditing,
            markedBlockIDs: markedBlockIDs,
            revealBlockID: revealBlockID,
            onBlockFrames: onBlockFrames,
            noteSpans: noteSpans,
            revealNote: revealNote,
            onSelection: onSelection,
            onSelectNote: onSelectNote,
            onChange: onChange,
            header: { EmptyView() }
        )
    }

    public var body: some View {
        VStack(spacing: 0) {
            header
            if allowsEditing {
                EditorFormatBar(profile: profile) { command in
                    applyToolbar(command)
                }
            }
            if let session {
                EditorSurface(
                    controller: session.controller,
                    horizontalInset: horizontalInset,
                    theme: theme,
                    allowsEditing: allowsEditing,
                    markedBlockIDs: markedBlockIDs,
                    revealBlockID: revealBlockID,
                    onBlockFrames: onBlockFrames,
                    noteSpans: noteSpans,
                    revealNote: revealNote,
                    onSelection: onSelection,
                    onSelectNote: onSelectNote
                )
            }
        }
        .onAppear(perform: ensureSession)
        .onChange(of: document) { _, next in
            guard let session, (try? session.controller.exportJSON()) != next else { return }
            try? session.controller.loadDocument(next)
            session.controller.theme = theme
        }
    }

    public func makeController() throws -> EditorController {
        try EditorController(documentJSON: document, theme: theme, profile: profile, imageUploader: imageUploader)
    }

    public func publishChange(from controller: EditorController) {
        let json = (try? controller.exportJSON()) ?? document
        document = json
        onChange(json)
    }

    private func ensureSession() {
        guard session == nil else { return }
        guard let controller = try? makeController() else { return }
        controller.onChange = { json in
            document = json
            onChange(json)
        }
        session = HostSession(controller: controller)
    }

    private func applyToolbar(_ command: String) {
        guard let controller = session?.controller else { return }
        switch command {
        case "bold", "italic", "underline", "strike", "code":
            try? controller.toggleMark(command)
        case "heading":
            try? controller.setBlock("heading", level: 1)
        case "quote":
            try? controller.setBlock("quote")
        case "aside":
            try? controller.setBlock("aside")
        case "bulletList":
            try? controller.setBlock("bulletList")
        case "orderedList":
            try? controller.setBlock("orderedList")
        case "task":
            try? controller.setBlock("taskList")
        case "divider":
            try? controller.insertText("---")
        default:
            break
        }
    }
}

private final class HostSession {
    let controller: EditorController
    init(controller: EditorController) {
        self.controller = controller
    }
}

private struct EditorFormatBar: View {
    var profile: EditorProfile
    var onCommand: (String) -> Void

    var body: some View {
        ScrollView(.horizontal, showsIndicators: false) {
            HStack(spacing: 8) {
                ForEach(profile.toolbarCommands, id: \.self) { command in
                    Button(command) { onCommand(command) }
                        .buttonStyle(.bordered)
                }
            }
            .padding(.horizontal, 12)
            .padding(.vertical, 8)
        }
    }
}

#if canImport(UIKit)
import UIKit

private struct EditorSurface: UIViewRepresentable {
    var controller: EditorController
    var horizontalInset: CGFloat
    var theme: EditorTheme
    var allowsEditing: Bool
    var markedBlockIDs: Set<String>
    var revealBlockID: String?
    var onBlockFrames: ([String: CGRect]) -> Void
    var noteSpans: [NoteSpan]
    var revealNote: NoteReveal?
    var onSelection: (NoteSelection?) -> Void
    var onSelectNote: (String) -> Void

    func makeUIView(context: Context) -> EditorTextView {
        let view = EditorTextView(controller: controller)
        view.textContainerInset = UIEdgeInsets(top: 8, left: horizontalInset, bottom: 8, right: horizontalInset)
        view.backgroundColor = theme.canvasColor
        apply(view)
        return view
    }

    func updateUIView(_ view: EditorTextView, context: Context) {
        view.textContainerInset = UIEdgeInsets(top: 8, left: horizontalInset, bottom: 8, right: horizontalInset)
        view.backgroundColor = theme.canvasColor
        apply(view)
        view.reload()
    }

    private func apply(_ view: EditorTextView) {
        view.allowsEditing = allowsEditing
        view.markedBlockIDs = markedBlockIDs
        view.revealBlockID = revealBlockID
        view.onBlockFrames = onBlockFrames
        view.noteSpans = noteSpans
        view.revealNote = revealNote
        view.onSelection = onSelection
        view.onSelectNote = onSelectNote
        if revealBlockID != nil {
            view.revealMarkedBlock()
        }
        if revealNote != nil {
            view.revealNotedSpan()
        }
        view.reportBlockFrames()
    }
}

#elseif canImport(AppKit)
import AppKit

private struct EditorSurface: NSViewRepresentable {
    var controller: EditorController
    var horizontalInset: CGFloat
    var theme: EditorTheme
    var allowsEditing: Bool
    var markedBlockIDs: Set<String>
    var revealBlockID: String?
    var onBlockFrames: ([String: CGRect]) -> Void
    var noteSpans: [NoteSpan]
    var revealNote: NoteReveal?
    var onSelection: (NoteSelection?) -> Void
    var onSelectNote: (String) -> Void

    func makeNSView(context: Context) -> NSScrollView {
        let view = EditorTextView(controller: controller)
        view.textContainerInset = NSSize(width: horizontalInset, height: 8)
        view.backgroundColor = theme.canvasColor
        apply(view)
        let scroll = NSScrollView()
        scroll.documentView = view
        scroll.hasVerticalScroller = true
        return scroll
    }

    func updateNSView(_ scroll: NSScrollView, context: Context) {
        guard let view = scroll.documentView as? EditorTextView else { return }
        view.textContainerInset = NSSize(width: horizontalInset, height: 8)
        view.backgroundColor = theme.canvasColor
        apply(view)
        view.reload()
    }

    private func apply(_ view: EditorTextView) {
        view.allowsEditing = allowsEditing
        view.markedBlockIDs = markedBlockIDs
        view.revealBlockID = revealBlockID
        view.onBlockFrames = onBlockFrames
        view.noteSpans = noteSpans
        view.revealNote = revealNote
        view.onSelection = onSelection
        view.onSelectNote = onSelectNote
        if revealBlockID != nil {
            view.revealMarkedBlock()
        }
        if revealNote != nil {
            view.revealNotedSpan()
        }
        view.reportBlockFrames()
    }
}
#endif
