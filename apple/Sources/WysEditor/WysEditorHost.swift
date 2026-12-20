import SwiftUI

public struct WysEditorHost<Header: View, ToolbarContent: View>: View {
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
    public var onAddNote: (NoteSelection?) -> Void
    public var toolbar: EditorToolbar<ToolbarContent>
    public var header: Header

    @State private var session = HostSession()

    public var toolbarKind: EditorToolbarKind { toolbar.kind }
    public var showsBuiltInToolbar: Bool { allowsEditing && toolbarKind == .builtIn }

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
        onAddNote: @escaping (NoteSelection?) -> Void = { _ in },
        onChange: @escaping (String) -> Void = { _ in },
        toolbar: EditorToolbar<ToolbarContent>,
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
        self.onAddNote = onAddNote
        self.onChange = onChange
        self.toolbar = toolbar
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
        onAddNote: @escaping (NoteSelection?) -> Void = { _ in },
        onChange: @escaping (String) -> Void = { _ in },
        toolbar: EditorToolbar<ToolbarContent>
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
            onAddNote: onAddNote,
            onChange: onChange,
            toolbar: toolbar,
            header: { EmptyView() }
        )
    }

    public var body: some View {
        VStack(spacing: 0) {
            header
            toolbarView
            if let controller = session.controller {
                EditorSurface(
                    controller: controller,
                    horizontalInset: horizontalInset,
                    theme: theme,
                    allowsEditing: allowsEditing,
                    markedBlockIDs: markedBlockIDs,
                    revealBlockID: revealBlockID,
                    onBlockFrames: onBlockFrames,
                    noteSpans: noteSpans,
                    revealNote: revealNote,
                    onSelection: onSelection,
                    onSelectNote: onSelectNote,
                    onAddNote: onAddNote
                )
            }
        }
        .onAppear(perform: ensureSession)
        .onChange(of: document) { _, next in
            guard let controller = session.controller, (try? controller.exportJSON()) != next else { return }
            try? controller.loadDocument(next)
            controller.theme = theme
        }
    }

    public func makeController() throws -> EditorController {
        let controller = try EditorController(documentJSON: document, theme: theme, profile: profile, imageUploader: imageUploader)
        controller.allowsEditing = allowsEditing
        return controller
    }

    public func makeToolbarContext(for controller: EditorController) -> EditorToolbarContext {
        EditorToolbarContext(
            theme: theme,
            horizontalInset: horizontalInset,
            profile: profile,
            allowsEditing: allowsEditing && controller.allowsEditing,
            formatting: EditorFormatting.from(controller: controller),
            commands: profile.toolbarCommands,
            controller: controller,
            onChange: {
                if let json = try? controller.exportJSON() {
                    document = json
                    onChange(json)
                }
            }
        )
    }

    public func publishChange(from controller: EditorController) {
        let json = (try? controller.exportJSON()) ?? document
        document = json
        onChange(json)
    }

    @ViewBuilder
    private var toolbarView: some View {
        switch toolbar {
        case .builtIn:
            if allowsEditing, let controller = session.controller {
                EditorFormatBar(context: makeToolbarContext(for: controller))
            }
        case .hidden:
            EmptyView()
        case .custom(let builder):
            if let controller = session.controller {
                builder(makeToolbarContext(for: controller))
            }
        }
    }

    private func ensureSession() {
        guard session.controller == nil else { return }
        guard let controller = try? makeController() else { return }
        controller.onChange = { json in
            document = json
            onChange(json)
        }
        session.controller = controller
    }
}

extension WysEditorHost where ToolbarContent == EmptyView {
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
        onAddNote: @escaping (NoteSelection?) -> Void = { _ in },
        onChange: @escaping (String) -> Void = { _ in },
        @ViewBuilder header: () -> Header
    ) {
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
            onAddNote: onAddNote,
            onChange: onChange,
            toolbar: .builtIn,
            header: header
        )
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
        onAddNote: @escaping (NoteSelection?) -> Void = { _ in },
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
            onAddNote: onAddNote,
            onChange: onChange,
            toolbar: .builtIn,
            header: { EmptyView() }
        )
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
        onAddNote: @escaping (NoteSelection?) -> Void = { _ in },
        onChange: @escaping (String) -> Void = { _ in },
        toolbar: EditorToolbar<EmptyView>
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
            onAddNote: onAddNote,
            onChange: onChange,
            toolbar: toolbar,
            header: { EmptyView() }
        )
    }
}

private final class HostSession {
    var controller: EditorController?
}

private struct EditorFormatBar: View {
    var context: EditorToolbarContext

    var body: some View {
        ScrollView(.horizontal, showsIndicators: false) {
            HStack(spacing: 8) {
                ForEach(context.commands, id: \.self) { command in
                    Button(command) { run(command) }
                        .buttonStyle(.bordered)
                }
            }
            .padding(.horizontal, context.horizontalInset)
            .padding(.vertical, 8)
        }
    }

    private func run(_ command: String) {
        switch command {
        case "bold", "italic", "underline", "strike", "code":
            context.toggleMark(command)
        case "link":
            context.setLink("https://example.com")
        case "heading":
            context.setBlock("heading", 1)
        case "quote":
            context.setBlock("quote")
        case "aside":
            context.setBlock("aside")
        case "bulletList":
            context.setBlock("bulletList")
        case "orderedList":
            context.setBlock("orderedList")
        case "task":
            context.setBlock("taskList")
        case "divider":
            context.insertDivider()
        case "image":
            context.insertImage(src: "assets/placeholder.jpg")
        default:
            break
        }
    }
}

private final class SurfaceState {
    var json = ""
    var inset: CGFloat = -1
    var theme: EditorTheme?

    func paintChanged(controller: EditorController, theme: EditorTheme, inset: CGFloat) -> Bool {
        let next = (try? controller.exportJSON()) ?? ""
        return next != json
            || inset != self.inset
            || !themePaintEquals(self.theme, theme)
    }

    func remember(controller: EditorController, theme: EditorTheme, inset: CGFloat) {
        json = (try? controller.exportJSON()) ?? ""
        self.inset = inset
        self.theme = theme
    }
}

private func themePaintEquals(_ current: EditorTheme?, _ next: EditorTheme) -> Bool {
    guard let current else { return false }
    return current.quoteInset == next.quoteInset
        && current.listInset == next.listInset
        && current.bodyFont == next.bodyFont
        && current.headingFonts == next.headingFonts
        && current.monoFont == next.monoFont
        && current.textColor == next.textColor
        && current.secondaryColor == next.secondaryColor
        && current.accentColor == next.accentColor
        && current.highlightColor == next.highlightColor
        && current.canvasColor == next.canvasColor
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
    var onAddNote: (NoteSelection?) -> Void

    func makeCoordinator() -> SurfaceState { SurfaceState() }

    func makeUIView(context: Context) -> EditorTextView {
        let view = EditorTextView(controller: controller)
        view.textContainerInset = UIEdgeInsets(top: 8, left: horizontalInset, bottom: 8, right: horizontalInset)
        view.backgroundColor = theme.canvasColor
        apply(view)
        context.coordinator.remember(controller: controller, theme: theme, inset: horizontalInset)
        return view
    }

    func updateUIView(_ view: EditorTextView, context: Context) {
        let paintChanged = context.coordinator.paintChanged(controller: controller, theme: theme, inset: horizontalInset)
        view.allowsEditing = allowsEditing
        view.onBlockFrames = onBlockFrames
        view.revealNote = revealNote
        view.onSelection = onSelection
        view.onSelectNote = onSelectNote
        view.onAddNote = onAddNote
        if paintChanged {
            view.refreshPaint(theme: theme, horizontalInset: horizontalInset)
        }
        view.applyReview(markedBlockIDs: markedBlockIDs, noteSpans: noteSpans, revealBlockID: revealBlockID)
        if revealNote != nil {
            view.revealNotedSpan()
        }
        context.coordinator.remember(controller: controller, theme: theme, inset: horizontalInset)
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
        view.onAddNote = onAddNote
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
    var onAddNote: (NoteSelection?) -> Void

    func makeCoordinator() -> SurfaceState { SurfaceState() }

    func makeNSView(context: Context) -> NSScrollView {
        let view = EditorTextView(controller: controller)
        view.textContainerInset = NSSize(width: horizontalInset, height: 8)
        view.backgroundColor = theme.canvasColor
        apply(view)
        context.coordinator.remember(controller: controller, theme: theme, inset: horizontalInset)
        let scroll = NSScrollView()
        scroll.documentView = view
        scroll.hasVerticalScroller = true
        return scroll
    }

    func updateNSView(_ scroll: NSScrollView, context: Context) {
        guard let view = scroll.documentView as? EditorTextView else { return }
        let paintChanged = context.coordinator.paintChanged(controller: controller, theme: theme, inset: horizontalInset)
        view.allowsEditing = allowsEditing
        view.onBlockFrames = onBlockFrames
        view.revealNote = revealNote
        view.onSelection = onSelection
        view.onSelectNote = onSelectNote
        view.onAddNote = onAddNote
        if paintChanged {
            view.refreshPaint(theme: theme, horizontalInset: horizontalInset)
        }
        view.applyReview(markedBlockIDs: markedBlockIDs, noteSpans: noteSpans, revealBlockID: revealBlockID)
        if revealNote != nil {
            view.revealNotedSpan()
        }
        context.coordinator.remember(controller: controller, theme: theme, inset: horizontalInset)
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
        view.onAddNote = onAddNote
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
