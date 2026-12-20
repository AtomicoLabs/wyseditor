package com.wyseditor

import android.content.Context
import android.text.Editable
import android.text.InputType
import android.text.TextWatcher
import android.util.AttributeSet
import android.view.inputmethod.EditorInfo
import android.view.inputmethod.InputConnection
import android.view.inputmethod.InputConnectionWrapper
import android.widget.EditText

class EditorView @JvmOverloads constructor(
    context: Context,
    attrs: AttributeSet? = null,
) : EditText(context, attrs) {
    lateinit var controller: EditorController
        private set
    private var applying = false
    private var composing = false

    init {
        inputType = InputType.TYPE_CLASS_TEXT or
            InputType.TYPE_TEXT_FLAG_MULTI_LINE or
            InputType.TYPE_TEXT_FLAG_NO_SUGGESTIONS
        isSingleLine = false
        addTextChangedListener(object : TextWatcher {
            override fun beforeTextChanged(s: CharSequence?, start: Int, count: Int, after: Int) {}
            override fun onTextChanged(s: CharSequence?, start: Int, before: Int, count: Int) {}
            override fun afterTextChanged(s: Editable?) {}
        })
    }

    fun bind(controller: EditorController) {
        this.controller = controller
        setBackgroundColor(controller.theme.canvasColor)
        setTextColor(controller.theme.textColor)
        reload()
    }

    fun reload() {
        applying = true
        setText(controller.rendered())
        setSelection(text?.length ?: 0)
        contentDescription = controller.accessibilityLabel()
        applying = false
    }

    fun typeText(text: String) {
        if (text == "\n") controller.split() else controller.insertText(text)
        reload()
    }

    fun typeBackspace() {
        controller.deleteBackward()
        reload()
    }

    override fun onCreateInputConnection(outAttrs: EditorInfo): InputConnection? {
        val base = super.onCreateInputConnection(outAttrs) ?: return null
        return object : InputConnectionWrapper(base, true) {
            override fun setComposingText(text: CharSequence?, newCursorPosition: Int): Boolean {
                composing = true
                return super.setComposingText(text, newCursorPosition)
            }

            override fun finishComposingText(): Boolean {
                composing = false
                return super.finishComposingText()
            }

            override fun commitText(text: CharSequence?, newCursorPosition: Int): Boolean {
                if (applying) return super.commitText(text, newCursorPosition)
                val value = text?.toString().orEmpty()
                composing = false
                if (value == "\n") controller.split() else if (value.isNotEmpty()) controller.insertText(value)
                reload()
                return true
            }

            override fun deleteSurroundingText(beforeLength: Int, afterLength: Int): Boolean {
                if (applying || composing) return super.deleteSurroundingText(beforeLength, afterLength)
                if (beforeLength > 0) {
                    controller.deleteBackward()
                    reload()
                    return true
                }
                return super.deleteSurroundingText(beforeLength, afterLength)
            }
        }
    }

    override fun onTextContextMenuItem(id: Int): Boolean {
        if (id == android.R.id.paste) {
            val clipboard = context.getSystemService(Context.CLIPBOARD_SERVICE) as android.content.ClipboardManager
            val pasted = clipboard.primaryClip?.getItemAt(0)?.coerceToText(context)?.toString()
            if (!pasted.isNullOrEmpty()) {
                controller.paste(pasted)
                reload()
                return true
            }
        }
        return super.onTextContextMenuItem(id)
    }
}
