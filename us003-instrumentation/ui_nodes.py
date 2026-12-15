import re, sys

sys.path.insert(0, ".")
import celllab_bridge as b

xml = b.ui_dump()
for node in re.findall(r"<node[^>]*/?>", xml):
    text = re.search(r'text="([^"]*)"', node)
    bounds = re.search(r'bounds="\[(\d+),(\d+)\]\[(\d+),(\d+)\]"', node)
    if text and bounds and text.group(1).strip():
        x1, y1, x2, y2 = map(int, bounds.groups())
        print(f"{text.group(1)!r:44s} center=({(x1 + x2) // 2},{(y1 + y2) // 2})")