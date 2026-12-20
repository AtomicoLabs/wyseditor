package com.wyseditor

internal object WysNative {
    init {
        System.loadLibrary("wys_jni")
    }

    external fun sessionNew(json: String?): Long
    external fun sessionFree(ptr: Long)
    external fun sessionApply(ptr: Long, command: String): String
    external fun sessionState(ptr: Long): String
    external fun exportDoc(ptr: Long, kind: String): String
    external fun importDoc(kind: String, input: String): String
    external fun roundtrip(json: String): String
}
