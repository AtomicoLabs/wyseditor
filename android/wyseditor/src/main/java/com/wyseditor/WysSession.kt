package com.wyseditor

class WysException(message: String) : Exception(message)

class WysSession(documentJson: String? = null) : AutoCloseable {
    private var handle: Long = WysNative.sessionNew(documentJson)

    fun apply(commandJson: String): WysState {
        ensureOpen()
        return parseState(WysNative.sessionApply(handle, commandJson))
    }

    fun apply(command: Map<String, Any?>): WysState {
        val obj = org.json.JSONObject()
        command.forEach { (key, value) ->
            if (value != null) obj.put(key, value)
        }
        return apply(obj.toString())
    }

    fun state(): WysState {
        ensureOpen()
        return parseState(WysNative.sessionState(handle))
    }

    fun export(kind: String): String {
        ensureOpen()
        return WysNative.exportDoc(handle, kind)
    }

    override fun close() {
        if (handle != 0L) {
            WysNative.sessionFree(handle)
            handle = 0
        }
    }

    private fun ensureOpen() {
        if (handle == 0L) throw WysException("session closed")
    }

    companion object {
        fun roundtrip(json: String): String = WysNative.roundtrip(json)

        fun importDocument(kind: String, input: String): String = WysNative.importDoc(kind, input)
    }
}
