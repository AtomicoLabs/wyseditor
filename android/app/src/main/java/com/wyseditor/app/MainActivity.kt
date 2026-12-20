package com.wyseditor.app

import android.app.Activity
import android.os.Bundle
import android.widget.LinearLayout
import com.wyseditor.EditorController
import com.wyseditor.EditorView

class MainActivity : Activity() {
    private lateinit var controller: EditorController

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        controller = EditorController()
        val editor = EditorView(this)
        editor.bind(controller)
        val root = LinearLayout(this)
        root.orientation = LinearLayout.VERTICAL
        root.addView(
            editor,
            LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.MATCH_PARENT,
                LinearLayout.LayoutParams.MATCH_PARENT,
            ),
        )
        setContentView(root)
    }

    override fun onDestroy() {
        controller.close()
        super.onDestroy()
    }
}
