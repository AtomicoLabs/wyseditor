import CWys
import Foundation

public struct WysPoint: Codable, Equatable, Sendable {
    public var id: String
    public var offset: Int
}

public struct WysSelection: Codable, Equatable, Sendable {
    public var anchor: WysPoint
    public var head: WysPoint
}

public struct WysState: Codable, Equatable, Sendable {
    public var doc: WysDocument
    public var selection: WysSelection
}

public struct WysDocument: Codable, Equatable, Sendable {
    public var type: String
    public var id: String
    public var content: [WysNode]
}

public struct WysMark: Codable, Equatable, Sendable {
    public var type: String
    public var href: String?
    public var name: String?
    public var size: Double?
}

public struct WysNode: Codable, Equatable, Sendable {
    public var type: String
    public var id: String
    public var content: [WysNode]?
    public var text: String?
    public var marks: [WysMark]?
    public var level: Int?
    public var start: Int?
    public var checked: Bool?
    public var src: String?
    public var alt: String?
    public var caption: String?
    public var kind: String?
    public var attrs: [String: String]?

    public var plainText: String {
        if let text { return text }
        return (content ?? []).map(\.plainText).joined()
    }

    public init(from decoder: Decoder) throws {
        let container = try decoder.container(keyedBy: CodingKeys.self)
        type = try container.decode(String.self, forKey: .type)
        id = try container.decode(String.self, forKey: .id)
        content = try container.decodeIfPresent([WysNode].self, forKey: .content)
        text = try container.decodeIfPresent(String.self, forKey: .text)
        marks = try container.decodeIfPresent([WysMark].self, forKey: .marks)
        level = try container.decodeIfPresent(Int.self, forKey: .level)
        start = try container.decodeIfPresent(Int.self, forKey: .start)
        checked = try container.decodeIfPresent(Bool.self, forKey: .checked)
        src = try container.decodeIfPresent(String.self, forKey: .src)
        alt = try container.decodeIfPresent(String.self, forKey: .alt)
        caption = try container.decodeIfPresent(String.self, forKey: .caption)
        kind = try container.decodeIfPresent(String.self, forKey: .kind)
        attrs = try container.decodeIfPresent([String: WysAttrString].self, forKey: .attrs)?.mapValues(\.value)
    }

    public func encode(to encoder: Encoder) throws {
        var container = encoder.container(keyedBy: CodingKeys.self)
        try container.encode(type, forKey: .type)
        try container.encode(id, forKey: .id)
        try container.encodeIfPresent(content, forKey: .content)
        try container.encodeIfPresent(text, forKey: .text)
        try container.encodeIfPresent(marks, forKey: .marks)
        try container.encodeIfPresent(level, forKey: .level)
        try container.encodeIfPresent(start, forKey: .start)
        try container.encodeIfPresent(checked, forKey: .checked)
        try container.encodeIfPresent(src, forKey: .src)
        try container.encodeIfPresent(alt, forKey: .alt)
        try container.encodeIfPresent(caption, forKey: .caption)
        try container.encodeIfPresent(kind, forKey: .kind)
        try container.encodeIfPresent(attrs, forKey: .attrs)
    }

    private enum CodingKeys: String, CodingKey {
        case type, id, content, text, marks, level, start, checked, src, alt, caption, kind, attrs
    }
}

private struct WysAttrString: Codable, Equatable, Sendable {
    var value: String

    init(from decoder: Decoder) throws {
        let container = try decoder.singleValueContainer()
        if let text = try? container.decode(String.self) {
            value = text
        } else if let flag = try? container.decode(Bool.self) {
            value = flag ? "true" : "false"
        } else if let number = try? container.decode(Double.self) {
            value = String(number)
        } else {
            value = ""
        }
    }

    func encode(to encoder: Encoder) throws {
        var container = encoder.singleValueContainer()
        try container.encode(value)
    }
}

public final class WysSessionHandle: @unchecked Sendable {
    private var raw: OpaquePointer?

    public init(documentJSON: String? = nil) {
        if let documentJSON {
            raw = documentJSON.withCString { wys_session_new($0) }
        } else {
            raw = wys_session_new(nil)
        }
    }

    public func replace(documentJSON: String?) {
        if let raw {
            wys_session_free(raw)
        }
        if let documentJSON {
            raw = documentJSON.withCString { wys_session_new($0) }
        } else {
            raw = wys_session_new(nil)
        }
    }

    deinit {
        if let raw {
            wys_session_free(raw)
        }
    }

    public func apply(_ command: [String: Any]) throws -> WysState {
        let data = try JSONSerialization.data(withJSONObject: command)
        let json = String(decoding: data, as: UTF8.self)
        let result = json.withCString { wys_session_apply(raw, $0) }
        return try decodeState(result)
    }

    public func state() throws -> WysState {
        try decodeState(wys_session_state(raw))
    }

    public func export(_ kind: String) throws -> String {
        let ptr = kind.withCString { wys_export(raw, $0) }
        defer { wys_string_free(ptr) }
        guard let ptr else { throw WysError.message("export failed") }
        return String(cString: ptr)
    }

    public static func roundtrip(_ json: String) throws -> String {
        let ptr = json.withCString { wys_roundtrip($0) }
        defer { wys_string_free(ptr) }
        guard let ptr else { throw WysError.message("roundtrip failed") }
        return String(cString: ptr)
    }

    public static func importDocument(kind: String, input: String) throws -> String {
        let ptr = kind.withCString { kindPtr in
            input.withCString { inputPtr in
                wys_import(kindPtr, inputPtr)
            }
        }
        defer { wys_string_free(ptr) }
        guard let ptr else { throw WysError.message("import failed") }
        return String(cString: ptr)
    }

    private func decodeState(_ ptr: UnsafeMutablePointer<CChar>?) throws -> WysState {
        defer { wys_string_free(ptr) }
        guard let ptr else { throw WysError.message("null state") }
        let text = String(cString: ptr)
        if text.contains("\"error\"") {
            throw WysError.message(text)
        }
        return try JSONDecoder().decode(WysState.self, from: Data(text.utf8))
    }
}

public enum WysError: Error {
    case message(String)
}
