import SwiftUI

extension SensoryFeedback {
    /// The vibration of every tap in the app: short and firm, below full strength.
    /// iOS skips it when System Haptics is off in Settings.
    static var tap: SensoryFeedback { .impact(flexibility: .solid, intensity: 0.7) }
}
