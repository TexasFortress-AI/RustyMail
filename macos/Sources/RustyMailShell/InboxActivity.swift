import Foundation

/// One local Inbox, measured at the time of the snapshot. Counts are independent of unread flags.
public struct InboxActivity: Decodable, Sendable {
    public let account: String
    public let hour: Int
    public let day: Int
    public let checked: Int?
    public let progress: Int?
    public let failed: Bool
    public var suggested: Int? = nil
}

public struct MailActivity: Sendable {
    public enum Health: Equatable, Sendable {
        case paused, unavailable, empty, failed(Int), late(Int), syncing, waiting, resuming, current
    }

    public let rows: [InboxActivity]
    public let health: Health
    public let now: Int
    public let interval: Int
    public var hour: Int { rows.reduce(0) { $0 + $1.hour } }
    public var day: Int { rows.reduce(0) { $0 + $1.day } }
    private var oldestCheck: Int? { rows.compactMap(\.checked).min() }

    public init(_ snapshot: [InboxActivity]?, paused: Bool, interval: Int, waitingSince: Date,
                at date: Date = Date()) {
        let now = Int(date.timeIntervalSince1970)
        self.now = now
        self.interval = interval
        let rows = snapshot ?? []
        self.rows = rows
        let failures = rows.filter(\.failed).count
        let late = rows.filter { row in
            let last = row.progress ?? row.checked ?? Int(waitingSince.timeIntervalSince1970)
            return now - last > interval * 2 || last > now + 60
        }.count
        if paused { health = .paused }
        else if snapshot == nil { health = .unavailable }
        else if rows.isEmpty { health = .empty }
        else if failures > 0 { health = .failed(failures) }
        // After a restart the first scheduled check waits one full interval.
        // Time spent with the app closed is not a missed check.
        else if late > 0 && now - Int(waitingSince.timeIntervalSince1970) <= interval {
            health = .resuming
        }
        else if late > 0 { health = .late(late) }
        else if rows.contains(where: { $0.progress != nil }) { health = .syncing }
        else if rows.contains(where: { $0.checked == nil }) { health = .waiting }
        else { health = .current }
    }

    public func age(_ stamp: Int) -> String {
        let seconds = now - stamp
        if seconds < -60 { return "time unavailable" }
        if seconds < 60 { return "just now" }
        if seconds < 3600 { return "\(seconds / 60) min ago" }
        if seconds < 86400 { return "\(seconds / 3600) hr ago" }
        return "\(seconds / 86400) d ago"
    }

    public var title: String {
        switch health {
        case .paused: return "Downloads paused"
        case .unavailable: return "Inbox activity unavailable"
        case .empty: return "No active inboxes"
        case .waiting: return "Waiting for first inbox check"
        case .resuming: return "Waiting for next inbox check"
        case .failed(let count): return count == 1 ? "1 inbox check failed" : "\(count) inbox checks failed"
        case .late(let count): return count == 1 ? "1 inbox check overdue" : "\(count) inbox checks overdue"
        case .current, .syncing:
            return hour == 1 ? "1 email in the past hour" : "\(hour) emails in the past hour"
        }
    }

    public var detail: String {
        switch health {
        case .current:
            guard let oldestCheck else { return "" }
            if rows.count > 1 {
                let subject = rows.count == 2 ? "Both inboxes" : "All \(rows.count) inboxes"
                return subject + " checked " + (now - oldestCheck < 60 ? "just now" : "within \((now - oldestCheck + 59) / 60) min")
            }
            return "Inbox checked " + age(oldestCheck)
        case .syncing: return "Downloading…"
        case .failed, .late: return "See details"
        case .unavailable: return "Retrying automatically"
        case .empty: return "Add an account in Accounts"
        case .waiting, .resuming: return "Checks every " + cadence
        case .paused:
            if let last = rows.compactMap(\.checked).max() { return "Last inbox check " + age(last) }
            return "Sign-in stays active"
        }
    }

    public var cadence: String {
        if interval % 3600 == 0 { return interval == 3600 ? "hour" : "\(interval / 3600) hours" }
        if interval % 60 == 0 { return interval == 60 ? "minute" : "\(interval / 60) minutes" }
        return "\(interval) seconds"
    }

    public func status(for row: InboxActivity) -> String {
        let last = row.checked.map { "Checked " + age($0) }
        if health == .paused { return last ?? "No check yet" }
        if row.failed {
            return row.checked.map { "Failed · Last success " + age($0) } ?? "Check failed"
        }
        if health == .resuming { return last ?? "No completed check yet" }
        if let progress = row.progress {
            return now - progress > interval * 2 ? "Download stalled" : "Downloading…"
        }
        if let stamp = row.checked, now - stamp > interval * 2 { return "Overdue · " + age(stamp) }
        return last ?? "No completed check yet"
    }

    public func needsAttention(_ row: InboxActivity) -> Bool {
        if health == .paused || health == .resuming { return false }
        if row.failed { return true }
        guard let time = row.progress ?? row.checked else { return health != .waiting }
        return now - time > interval * 2 || time > now + 60
    }
}
