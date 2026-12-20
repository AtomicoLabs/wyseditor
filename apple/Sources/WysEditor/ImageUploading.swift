import Foundation

public protocol ImageUploading: Sendable {
    func upload(bytes: Data, filename: String) async throws -> String
}
