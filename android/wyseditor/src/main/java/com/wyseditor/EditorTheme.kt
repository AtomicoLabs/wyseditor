package com.wyseditor

import android.graphics.Color
import android.graphics.Typeface

data class EditorTheme(
    val bodySizeSp: Float = 16f,
    val headingSizesSp: List<Float> = listOf(28f, 24f, 20f, 18f, 16f, 14f),
    val textColor: Int = Color.parseColor("#111111"),
    val secondaryColor: Int = Color.parseColor("#666666"),
    val accentColor: Int = Color.parseColor("#0B57D0"),
    val canvasColor: Int = Color.WHITE,
    val quoteInsetDp: Int = 16,
    val listInsetDp: Int = 22,
    val typeface: Typeface = Typeface.SANS_SERIF,
    val monoTypeface: Typeface = Typeface.MONOSPACE,
) {
    fun headingSize(level: Int): Float {
        val index = (level.coerceIn(1, 6) - 1)
        return headingSizesSp.getOrElse(index) { bodySizeSp }
    }

    companion object {
        val standard = EditorTheme()
        val inverted = EditorTheme(
            textColor = Color.WHITE,
            secondaryColor = Color.parseColor("#BBBBBB"),
            canvasColor = Color.parseColor("#111111"),
            accentColor = Color.parseColor("#8AB4F8"),
        )
    }
}
