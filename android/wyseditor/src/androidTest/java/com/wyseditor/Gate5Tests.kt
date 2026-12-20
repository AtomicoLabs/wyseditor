package com.wyseditor

import android.view.ContextThemeWrapper
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import org.json.JSONArray
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith

@RunWith(AndroidJUnit4::class)
class Gate5Tests {
    @Test
    fun roundtripFfi() {
        val json = """{"type":"doc","id":"doc","content":[{"type":"paragraph","id":"p1","content":[]}]}"""
        val out = WysSession.roundtrip(json)
        assertTrue(out.contains("paragraph"))
    }

    @Test
    fun replayCorpus() {
        listOf("gate0/empty.json", "gate1/type-hello.json", "gate1/split.json").forEach { path ->
            replayFixture(path)
        }
    }

    @Test
    fun typeOnEditorView() {
        val context = ContextThemeWrapper(
            InstrumentationRegistry.getInstrumentation().targetContext,
            android.R.style.Theme_Material_Light,
        )
        EditorController().use { controller ->
            val view = EditorView(context)
            view.bind(controller)
            view.typeText("H")
            view.typeText("i")
            assertEquals("Hi", controller.state.doc.content[0].plainText)
            view.typeText("\n")
            assertEquals(2, controller.state.doc.content.size)
            view.typeBackspace()
            view.typeBackspace()
            assertEquals(1, controller.state.doc.content.size)
        }
    }

    @Test
    fun imeCommitDoesNotUseViewAsModel() {
        EditorController().use { controller ->
            controller.insertText("ñ")
            assertEquals("ñ", controller.state.doc.content[0].plainText)
        }
    }

    @Test
    fun pasteMultiline() {
        EditorController().use { controller ->
            controller.paste("One\nTwo")
            assertEquals(2, controller.state.doc.content.size)
            assertEquals("OneTwo", controller.state.doc.plainText)
        }
    }

    @Test
    fun themeSwapDoesNotChangeDocument() {
        EditorController().use { controller ->
            controller.insertText("Hello")
            val before = controller.state.doc
            controller.theme = EditorTheme.inverted
            assertEquals(before, controller.state.doc)
            assertTrue(controller.rendered().isNotEmpty())
        }
    }

    @Test
    fun accessibilityLabels() {
        EditorController().use { controller ->
            controller.insertText("Title")
            controller.setBlock("heading", 1)
            assertTrue(controller.accessibilityLabel().contains("Heading 1"))
        }
    }

    @Test
    fun pluginReplay() {
        EditorController().use { controller ->
            controller.insertText("Todo")
            controller.setBlock("taskList")
            controller.toggleTask()
            assertEquals("taskList", controller.state.doc.content[0].type)
            assertEquals(true, controller.state.doc.content[0].content.first().checked)
            controller.insertImage("https://cdn.example/a.jpg", "Pier", "North pier")
            assertTrue(containsType(controller.state.doc.content, "image"))
            assertTrue(controller.session.export("markdown").contains("cdn.example"))
        }
    }

    private fun replayFixture(path: String) {
        val fixture = JSONObject(loadAsset(path))
        val doc = fixture.getJSONObject("doc").toString()
        WysSession(doc).use { session ->
            val script = fixture.getJSONArray("script")
            for (i in 0 until script.length()) {
                session.apply(script.getJSONObject(i).toString())
            }
            val state = JSONObject(session.state().raw)
            val expect = fixture.getJSONObject("expect")
            assertTrue("$path doc", jsonEquals(state.getJSONObject("doc"), expect.getJSONObject("doc")))
            assertTrue(
                "$path selection",
                jsonEquals(state.getJSONObject("selection"), expect.getJSONObject("selection")),
            )
        }
        val context = ContextThemeWrapper(
            InstrumentationRegistry.getInstrumentation().targetContext,
            android.R.style.Theme_Material_Light,
        )
        EditorController(doc).use { controller ->
            val view = EditorView(context)
            view.bind(controller)
            val script = fixture.getJSONArray("script")
            replayOnView(view, script)
            val expect = fixture.getJSONObject("expect")
            val actualDoc = JSONObject(controller.session.export("json"))
            assertTrue("$path view doc", jsonEquals(actualDoc, expect.getJSONObject("doc")))
        }
    }

    private fun replayOnView(view: EditorView, script: JSONArray) {
        for (i in 0 until script.length()) {
            val command = script.getJSONObject(i)
            when (command.getString("op")) {
                "insertText" -> command.getString("text").forEach { view.typeText(it.toString()) }
                "split" -> view.typeText("\n")
                "deleteBackward" -> view.typeBackspace()
                else -> {
                    view.controller.session.apply(command.toString())
                    view.controller.apply(mapOf("op" to "breakUndoGroup"))
                    view.reload()
                }
            }
        }
    }

    private fun loadAsset(path: String): String {
        val assets = InstrumentationRegistry.getInstrumentation().context.assets
        return assets.open(path).bufferedReader().readText()
    }
}
