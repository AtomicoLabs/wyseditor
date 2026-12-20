package com.wyseditor

class EditorController(
    documentJson: String? = null,
    var theme: EditorTheme = EditorTheme.standard,
) : AutoCloseable {
    val session = WysSession(documentJson)
    var state: WysState = session.state()
        private set

    fun apply(command: Map<String, Any?>): WysState {
        state = session.apply(command)
        return state
    }

    fun insertText(text: String) = apply(mapOf("op" to "insertText", "text" to text))
    fun split() = apply(mapOf("op" to "split"))
    fun deleteBackward() = apply(mapOf("op" to "deleteBackward"))
    fun toggleMark(mark: String) = apply(mapOf("op" to "toggleMark", "mark" to mark))
    fun setBlock(block: String, level: Int? = null) =
        apply(buildMap {
            put("op", "setBlock")
            put("block", block)
            if (level != null) put("level", level)
        })
    fun undo() = apply(mapOf("op" to "undo"))
    fun redo() = apply(mapOf("op" to "redo"))
    fun paste(text: String) = apply(mapOf("op" to "paste", "text" to text))
    fun toggleTask() = apply(mapOf("op" to "toggleTask"))
    fun insertImage(src: String, alt: String = "", caption: String = "") =
        apply(mapOf("op" to "insertImage", "src" to src, "alt" to alt, "caption" to caption))

    fun replay(script: List<Map<String, Any?>>) {
        script.forEach { apply(it) }
    }

    fun rendered() = EditorRenderer.spannable(state.doc, theme)

    fun accessibilityLabel(): String {
        return state.doc.content.joinToString(". ") { node ->
            when (node.type) {
                "heading" -> "Heading ${node.level ?: 1}, ${node.plainText}"
                "quote" -> "Quote, ${node.plainText}"
                "aside" -> "Aside, ${node.plainText}"
                "bulletList", "orderedList", "taskList" -> "List, ${node.plainText}"
                else -> node.plainText
            }
        }
    }

    override fun close() = session.close()
}
