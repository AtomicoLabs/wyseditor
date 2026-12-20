package com.wyseditor

import org.json.JSONArray
import org.json.JSONObject

data class WysPoint(val id: String, val offset: Int)

data class WysSelection(val anchor: WysPoint, val head: WysPoint)

data class WysMark(
    val type: String,
    val href: String? = null,
    val name: String? = null,
    val size: Double? = null,
)

data class WysNode(
    val type: String,
    val id: String,
    val content: List<WysNode> = emptyList(),
    val text: String? = null,
    val marks: List<WysMark> = emptyList(),
    val level: Int? = null,
    val start: Int? = null,
    val checked: Boolean? = null,
    val src: String? = null,
    val alt: String? = null,
    val caption: String? = null,
) {
    val plainText: String
        get() = text ?: content.joinToString("") { it.plainText }
}

data class WysDocument(
    val type: String,
    val id: String,
    val content: List<WysNode>,
) {
    val plainText: String
        get() = content.joinToString("") { it.plainText }
}

data class WysState(
    val doc: WysDocument,
    val selection: WysSelection,
    val raw: String,
)

internal fun parseState(json: String): WysState {
    val obj = JSONObject(json)
    if (obj.has("error")) {
        throw WysException(obj.getString("error"))
    }
    return WysState(
        doc = parseDocument(obj.getJSONObject("doc")),
        selection = parseSelection(obj.getJSONObject("selection")),
        raw = json,
    )
}

internal fun parseDocument(obj: JSONObject): WysDocument {
    return WysDocument(
        type = obj.optString("type", "doc"),
        id = obj.optString("id", "doc"),
        content = parseNodes(obj.optJSONArray("content")),
    )
}

internal fun parseSelection(obj: JSONObject): WysSelection {
    return WysSelection(
        anchor = parsePoint(obj.getJSONObject("anchor")),
        head = parsePoint(obj.getJSONObject("head")),
    )
}

internal fun parsePoint(obj: JSONObject): WysPoint {
    return WysPoint(obj.getString("id"), obj.getInt("offset"))
}

internal fun parseNodes(array: JSONArray?): List<WysNode> {
    if (array == null) return emptyList()
    return (0 until array.length()).map { parseNode(array.getJSONObject(it)) }
}

internal fun parseNode(obj: JSONObject): WysNode {
    val marks = obj.optJSONArray("marks")
    return WysNode(
        type = obj.getString("type"),
        id = obj.optString("id"),
        content = parseNodes(obj.optJSONArray("content")),
        text = if (obj.has("text")) obj.getString("text") else null,
        marks = if (marks == null) emptyList() else (0 until marks.length()).map { parseMark(marks.get(it)) },
        level = if (obj.has("level")) obj.getInt("level") else null,
        start = if (obj.has("start")) obj.getInt("start") else null,
        checked = if (obj.has("checked")) obj.getBoolean("checked") else null,
        src = if (obj.has("src")) obj.getString("src") else null,
        alt = if (obj.has("alt")) obj.getString("alt") else null,
        caption = if (obj.has("caption")) obj.getString("caption") else null,
    )
}

internal fun parseMark(value: Any): WysMark {
    return if (value is JSONObject) {
        WysMark(
            type = value.getString("type"),
            href = if (value.has("href")) value.getString("href") else null,
            name = if (value.has("name")) value.getString("name") else null,
            size = if (value.has("size")) value.getDouble("size") else null,
        )
    } else {
        WysMark(type = value.toString())
    }
}

fun jsonEquals(left: Any?, right: Any?): Boolean {
    val a = unwrap(left)
    val b = unwrap(right)
    if (a == null || a == JSONObject.NULL) return b == null || b == JSONObject.NULL
    if (b == null || b == JSONObject.NULL) return false
    if (a is JSONObject && b is JSONObject) {
        val keys = mutableSetOf<String>()
        a.keys().forEach { keys.add(it) }
        b.keys().forEach { keys.add(it) }
        return keys.all { key -> jsonEquals(a.opt(key), b.opt(key)) }
    }
    if (a is JSONArray && b is JSONArray) {
        if (a.length() != b.length()) return false
        return (0 until a.length()).all { jsonEquals(a.opt(it), b.opt(it)) }
    }
    if (a is Number && b is Number) return a.toDouble() == b.toDouble()
    return a == b
}

private fun unwrap(value: Any?): Any? {
    if (value == null || value == JSONObject.NULL) return null
    if (value is JSONObject && value.length() == 0) return value
    return value
}

fun containsType(nodes: List<WysNode>, type: String): Boolean {
    return nodes.any { it.type == type || containsType(it.content, type) }
}
