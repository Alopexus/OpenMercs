// mover <seconds> <amplitude px> <period s>: moves the mouse left and right
// with relative motion events (what a game's mouse look reads), for seconds.
import CoreGraphics
import Foundation
import ApplicationServices
let args = CommandLine.arguments
let seconds = Double(args.count > 1 ? args[1] : "10") ?? 10
let amp = Double(args.count > 2 ? args[2] : "15") ?? 15
let period = Double(args.count > 3 ? args[3] : "2") ?? 2
print("trusted for events:", AXIsProcessTrusted())
let start = Date()
var t = 0.0
while t < seconds {
    let phase = sin(2 * Double.pi * t / period)
    let dx = Int64(phase * amp)
    let here = CGEvent(source: nil)?.location ?? CGPoint(x: 800, y: 500)
    if let e = CGEvent(mouseEventSource: nil, mouseType: .mouseMoved, mouseCursorPosition: here, mouseButton: .left) {
        e.setIntegerValueField(.mouseEventDeltaX, value: dx)
        e.setIntegerValueField(.mouseEventDeltaY, value: 0)
        e.post(tap: .cghidEventTap)
    }
    usleep(16000)
    t = Date().timeIntervalSince(start)
}
print("done")
