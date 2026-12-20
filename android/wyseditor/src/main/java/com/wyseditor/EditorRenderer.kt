package com.wyseditor

import android.graphics.BitmapFactory
import android.graphics.Typeface
import android.text.SpannableStringBuilder
import android.text.Spanned
import android.text.style.AbsoluteSizeSpan
import android.text.style.ForegroundColorSpan
import android.text.style.ImageSpan
import android.text.style.StrikethroughSpan
import android.text.style.StyleSpan
import android.text.style.TypefaceSpan
import android.text.style.UnderlineSpan

object EditorRenderer {
    fun spannable(doc: WysDocument, theme: EditorTheme): SpannableStringBuilder {
        val out = SpannableStringBuilder()
        render(doc.content, out, theme, BlockStyle.Paragraph, null)
        return out
    }

    private enum class BlockStyle { Paragraph, Heading, Quote, Aside, List }

    private fun render(
        nodes: List<WysNode>,
        out: SpannableStringBuilder,
        theme: EditorTheme,
        style: BlockStyle,
        listMarker: String?,
    ) {
        nodes.forEachIndexed { index, node ->
            if (index > 0) out.append("\n")
            when (node.type) {
                "heading" -> appendTextBlock(node, out, theme, BlockStyle.Heading, null, node.level ?: 1)
                "quote" -> render(node.content, out, theme, BlockStyle.Quote, null)
                "aside" -> render(node.content, out, theme, BlockStyle.Aside, "▸ ")
                "bulletList", "orderedList", "taskList" -> {
                    node.content.forEachIndexed { i, item ->
                        if (i > 0) out.append("\n")
                        val marker = when (node.type) {
                            "orderedList" -> "${(node.start ?: 1) + i}. "
                            "taskList" -> if (item.checked == true) "☑ " else "☐ "
                            else -> "• "
                        }
                        render(item.content, out, theme, BlockStyle.List, marker)
                    }
                }
                "horizontalRule" -> appendStyled(out, "———", theme, BlockStyle.Paragraph, emptyList(), 1)
                "image" -> {
                    val start = out.length
                    out.append("\uFFFC")
                    val bitmap = node.src?.let { BitmapFactory.decodeFile(it) }
                    if (bitmap != null) {
                        out.setSpan(ImageSpan(bitmap), start, out.length, Spanned.SPAN_EXCLUSIVE_EXCLUSIVE)
                    }
                    if (!node.caption.isNullOrEmpty()) {
                        out.append("\n")
                        appendStyled(out, node.caption ?: "", theme, BlockStyle.Paragraph, emptyList(), 1)
                    }
                }
                else -> appendTextBlock(node, out, theme, style, listMarker, 1)
            }
        }
    }

    private fun appendTextBlock(
        node: WysNode,
        out: SpannableStringBuilder,
        theme: EditorTheme,
        style: BlockStyle,
        prefix: String?,
        level: Int,
    ) {
        if (prefix != null) appendStyled(out, prefix, theme, style, emptyList(), level)
        if (node.content.isEmpty()) {
            appendStyled(out, "", theme, style, emptyList(), level)
            return
        }
        node.content.forEach { child ->
            if (child.type == "hardBreak") {
                appendStyled(out, "\u2028", theme, style, emptyList(), level)
            } else {
                appendStyled(out, child.text ?: "", theme, style, child.marks, level)
            }
        }
    }

    private fun appendStyled(
        out: SpannableStringBuilder,
        text: String,
        theme: EditorTheme,
        style: BlockStyle,
        marks: List<WysMark>,
        level: Int,
    ) {
        val start = out.length
        out.append(text)
        val end = out.length
        if (start == end) return
        var color = theme.textColor
        var size = theme.bodySizeSp
        var bold = false
        var italic = style == BlockStyle.Quote
        var underline = false
        var strike = false
        var mono = false
        if (style == BlockStyle.Heading) {
            size = theme.headingSize(level)
            bold = true
        }
        if (style == BlockStyle.Quote || style == BlockStyle.Aside) color = theme.secondaryColor
        marks.forEach { mark ->
            when (mark.type) {
                "bold" -> bold = true
                "italic" -> italic = true
                "underline" -> underline = true
                "strike" -> strike = true
                "code" -> mono = true
                "fontSize" -> mark.size?.let { size = it.toFloat() }
                "link" -> {
                    color = theme.accentColor
                    underline = true
                }
            }
        }
        out.setSpan(AbsoluteSizeSpan(size.toInt(), true), start, end, Spanned.SPAN_EXCLUSIVE_EXCLUSIVE)
        out.setSpan(ForegroundColorSpan(color), start, end, Spanned.SPAN_EXCLUSIVE_EXCLUSIVE)
        if (bold && italic) {
            out.setSpan(StyleSpan(Typeface.BOLD_ITALIC), start, end, Spanned.SPAN_EXCLUSIVE_EXCLUSIVE)
        } else if (bold) {
            out.setSpan(StyleSpan(Typeface.BOLD), start, end, Spanned.SPAN_EXCLUSIVE_EXCLUSIVE)
        } else if (italic) {
            out.setSpan(StyleSpan(Typeface.ITALIC), start, end, Spanned.SPAN_EXCLUSIVE_EXCLUSIVE)
        }
        if (underline) out.setSpan(UnderlineSpan(), start, end, Spanned.SPAN_EXCLUSIVE_EXCLUSIVE)
        if (strike) out.setSpan(StrikethroughSpan(), start, end, Spanned.SPAN_EXCLUSIVE_EXCLUSIVE)
        if (mono) out.setSpan(TypefaceSpan("monospace"), start, end, Spanned.SPAN_EXCLUSIVE_EXCLUSIVE)
    }
}
