// keys <step>... : esc, down, up, return, left, right as keys, or click:X,Y
// (screen points) as a left click; 0.6 s between steps.
import CoreGraphics
import Foundation
let codes: [String: CGKeyCode] = ["esc": 53, "down": 125, "up": 126, "return": 36, "left": 123, "right": 124]
for step in CommandLine.arguments.dropFirst() {
    if step.hasPrefix("click:") {
        let xy = step.dropFirst(6).split(separator: ",").compactMap { Double($0) }
        guard xy.count == 2 else { continue }
        let at = CGPoint(x: xy[0], y: xy[1])
        CGEvent(mouseEventSource: nil, mouseType: .mouseMoved, mouseCursorPosition: at, mouseButton: .left)?.post(tap: .cghidEventTap)
        usleep(150000)
        for type in [CGEventType.leftMouseDown, .leftMouseUp] {
            CGEvent(mouseEventSource: nil, mouseType: type, mouseCursorPosition: at, mouseButton: .left)?.post(tap: .cghidEventTap)
            usleep(80000)
        }
    } else if let code = codes[step] {
        for down in [true, false] {
            CGEvent(keyboardEventSource: nil, virtualKey: code, keyDown: down)?.post(tap: .cghidEventTap)
            usleep(80000)
        }
    } else { print("no step \(step)") }
    usleep(600000)
}
print("posted")
