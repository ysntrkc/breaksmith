// Lists the visible windows of the app: x y width height layer
import CoreGraphics
import Foundation
let list = CGWindowListCopyWindowInfo([.optionOnScreenOnly], kCGNullWindowID) as! [[String: Any]]
for window in list where window["kCGWindowOwnerName"] as? String == "Breaksmith" {
  let b = window["kCGWindowBounds"] as! [String: Any]
  let n = { (k: String) in Int(truncating: b[k] as! NSNumber) }
  if n("Width") > 100 && n("Height") > 60 { print(n("X"), n("Y"), n("Width"), n("Height"), window["kCGWindowLayer"]!) }
}
