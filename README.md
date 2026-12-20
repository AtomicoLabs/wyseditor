# WysEditor

[![CI](https://github.com/AtomicoLabs/wyseditor/actions/workflows/ci.yml/badge.svg)](https://github.com/AtomicoLabs/wyseditor/actions/workflows/ci.yml)
[![Coverage](https://img.shields.io/badge/coverage-100%25-brightgreen.svg)](https://github.com/AtomicoLabs/wyseditor/actions/workflows/ci.yml)
[![License](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)

WysEditor is a multiplatform WYSIWYG editor. One Rust document core owns the tree, the caret, and every edit. Apple, Android, and Web views render that document and send commands back. The saved file is WysEditor JSON, with a stable `id` on every node.

The host app never has to reconstruct editing behavior. It loads a document, shows a view, and writes the JSON back.

## Why we built it

Writing apps need an editor that feels native, keeps a document the host can review, and does not drag a web CMS into the process. Ghost Koenig and Lexical are excellent inside Ghost. They are a poor fit for a native manuscript editor: the document format, the card model, and the editing surface all assume a browser.

WysEditor started as the editing layer for that native path. The core is small, the schema is explicit, and every platform speaks the same commands. A host such as WritePal can drop a Koenig dependency, keep block identity for review and notes, and still import or export Markdown and HTML.

## Capabilities

**Blocks.** Paragraphs, headings 1–6, quotes, asides, bulleted lists, numbered lists, task lists, dividers, and images with optional alt text and caption. Unknown nodes round-trip as opaque cards, so a later schema does not lose data.

**Marks.** Bold, italic, underline, strikethrough, inline code, links, font family, and font size.

**Editing.** Insert, split, join, delete backward and forward, selection delete, indent, outdent, undo, redo, paste, and task toggle. Typing a burst is one undo step. The caret is a grapheme offset on a node, not a UTF-16 index in a view.

**Shortcuts.** Markdown-style input rules fire as you type:

| Type | Result |
|---|---|
| `# ` … `###### ` | Heading 1–6 |
| `> ` | Quote |
| `>> ` | Aside |
| `- ` or `* ` | Bulleted list |
| `1. ` | Numbered list |
| `[ ] ` or `[x] ` | Task list |
| `---`, `***`, `___` | Divider |
| `**bold**`, `*italic*`, `~~strike~~`, `` `code` `` | Inline mark |
| `[label](url)` | Link |

**Images.** A simple core image is a root block: `src`, `alt`, and `caption`. The web view renders a figure. Apple uses a text attachment plus caption. Android uses an image span plus caption. The host supplies upload through `ImageUploading` on Apple.

**Profiles.** `standard` exposes the full schema. `manuscript` hides task lists, underline, inline code, and fonts, which is the set a long-form writing app usually wants.

**Host hooks.** Read-only mode, marked block ids, reveal a block, block frames, selection payloads, and note spans. Review and notes stay in the host. The editor only paints and reports.

**Codecs.** JSON is the stored format. Markdown, HTML, and Ghost Lexical are import and export surfaces.

## Architecture

```
Host app
  └── Platform view   Apple / Android / Web
        └── Session   commands in, document + selection out
              └── wys-core
                    ├── typed tree, stable ids, grapheme caret
                    ├── schema, normalize, undo
                    └── wys-codec   JSON, Markdown, HTML, Ghost
```

The core is the source of truth. After every command the view reloads from the session and restores the caret from core selection. Views do not keep a second document.

Plugins describe optional cards. Built-in plugins today are task lists and images. A node the core does not know becomes `opaque` and survives a round trip.

## Document format

```json
{
  "type": "doc",
  "id": "doc",
  "content": [
    {
      "type": "paragraph",
      "id": "n1",
      "content": [{ "type": "text", "id": "n2", "text": "Hello" }]
    },
    {
      "type": "image",
      "id": "n3",
      "src": "assets/pier.jpg",
      "alt": "Pier",
      "caption": "At dusk"
    }
  ]
}
```

Every node has an `id`. Those ids are the block identity a host should persist. Selection is a pair of points: `{ "id": "n2", "offset": 5 }`. Offsets are grapheme counts.

## Use it

### Web

Build the WASM package, then serve the repo root:

```bash
./scripts/build-wasm.sh
python3 -m http.server 4173
```

Open [http://127.0.0.1:4173/web/index.html](http://127.0.0.1:4173/web/index.html). The demo page mounts the editor, a format bar, and an inspector with key-to-paint latency and live export.

Embed the same modules in another page:

```js
import { loadEngine } from "./web/src/session.js";
import { EditorController, EditorView } from "./web/src/editor.js";

const { WysSession } = await loadEngine();
const session = new WysSession(savedJSON);
const controller = new EditorController(session);
const view = new EditorView(document.getElementById("editor"), controller);

controller.insertText("Hello");
view.reload();

const json = controller.exportDoc("json");
const markdown = controller.markdown();
```

`WysSession` also accepts no argument for an empty document. `import_doc(kind, input)` loads Markdown, HTML, Ghost, or JSON.

### Apple

The Swift package is `WysEditor`. It builds on iOS 18 and macOS 14. Build the FFI once, then depend on the package:

```bash
./scripts/build-apple-ffi.sh
```

```swift
import SwiftUI
import WysEditor

struct ManuscriptScreen: View {
    @State private var document = ""

    var body: some View {
        WysEditorHost(
            document: $document,
            profile: .manuscript,
            imageUploader: uploader,
            onChange: { json in document = json },
            toolbar: .custom { context in
                FormatBar(context: context)
            }
        ) {
            Text("Title")
        }
    }
}
```

`document` is WysEditor JSON. `profile: .manuscript` hides the marks and blocks a manuscript surface does not need. Pass `allowsEditing: false` for review, `markedBlockIDs` and `revealBlockID` to highlight a block, and `noteSpans` to paint a note.

`toolbar` is `.builtIn` by default. Use `.hidden` for no bar, or `.custom { context in ... }` to draw your own. `EditorToolbarContext` carries `theme`, `horizontalInset`, `profile`, `allowsEditing`, live `formatting`, and the actions `toggleMark`, `setBlock`, `setLink`, `insertDivider`, `insertImage`, `indent`, `outdent`, `undo`, and `redo`.

Lower-level hosts can drive `EditorController` directly:

```swift
let controller = try EditorController(documentJSON: saved, profile: .manuscript)
try controller.insertText("Hello")
try controller.setBlock("heading", level: 1)
try controller.setLink("https://example.com")
try controller.indent()
let json = try controller.export("json")
let markdown = try controller.export("markdown")
try controller.importDocument(kind: "html", input: "<p>Imported</p>")
let words = controller.wordCount
```

Image paste and drop call `ImageUploading.upload(bytes:filename:)` and insert the returned URL.

### Android

Build the JNI library, then bind the view:

```bash
./scripts/build-android-ffi.sh
```

```kotlin
val controller = EditorController(documentJson = saved)
val view = findViewById<EditorView>(R.id.editor)
view.bind(controller)

controller.insertText("Hello")
controller.setBlock("quote")
view.reload()
```

`EditorController` applies the same command maps as the other platforms. `rendered()` returns the spannable the view draws.

### Rust

```rust
use wys_core::{Command, Session};
use wys_codec::{doc_to_markdown, markdown_to_doc};

let mut session = Session::empty();
session.apply(Command::InsertText { text: "Hello".into() })?;
session.apply(Command::SetBlock { block: "heading".into(), level: Some(1) })?;

let markdown = doc_to_markdown(&session.doc);
let imported = markdown_to_doc("# Title")?;
```

Commands are also JSON, which is what the FFI, JNI, and WASM layers send:

```json
{ "op": "insertText", "text": "Hello" }
{ "op": "setBlock", "block": "heading", "level": 1 }
{ "op": "insertImage", "src": "assets/pier.jpg", "alt": "Pier", "caption": "At dusk" }
{ "op": "insertDivider" }
```

## Codecs

| Format | Import | Export |
|---|---|---|
| JSON | `doc_from_json` | `doc_to_json` |
| Markdown | `markdown_to_doc` | `doc_to_markdown` |
| HTML | `html_to_doc` | `doc_to_html` |
| Ghost | `ghost_to_doc` | `doc_to_ghost` |

Markdown images with a following caption line become one image block. HTML figures round-trip with alt text and caption. Ghost import keeps unknown cards as opaque nodes.

## Tests

The suite is test-gated: core commands, codecs, Apple, Android, and Web all replay the same document behavior.

```bash
cargo test --workspace
./scripts/test-apple.sh
./scripts/test-android.sh
./scripts/test-web.sh
```

Web coverage includes an essay session that types, formats, cuts, pastes, undoes, and checks document, core selection, and DOM caret after every step. Atomic blocks share a caret contract in `fixtures/sessions/atoms.json`: Backspace beside an image, divider, or opaque card selects the atom, and the next Backspace deletes it.

Coverage is measured with `cargo llvm-cov --workspace`. The badge reports line coverage of the Rust workspace.

## Repository layout

| Path | Role |
|---|---|
| `crates/wys-core` | Document, commands, schema, undo |
| `crates/wys-codec` | JSON, Markdown, HTML, Ghost |
| `crates/wys-ffi` | C ABI for Apple |
| `crates/wys-jni` | JNI for Android |
| `crates/wys-wasm` | WASM for the web view |
| `apple/` | Swift package and SwiftUI host |
| `android/` | Kotlin view and sample app |
| `web/` | Contenteditable view and Playwright tests |
| `fixtures/` | Replay documents and caret sessions |

## License

MIT. See [LICENSE](LICENSE).
