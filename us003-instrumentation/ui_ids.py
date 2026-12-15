import re, sys

sys.path.insert(0, ".")
import celllab_bridge as b

xml = b.ui_dump()
for node in re.findall(r"<node[^>]*/?>", xml):
    rid = re.search(r'resource-id="([^"]*)"', node)
    cls = re.search(r'class="([^"]*)"', node)
    click = re.search(r'clickable="([^"]*)"', node)
    bounds = re.search(r'bounds="\[(\d+),(\d+)\]\[(\d+),(\d+)\]"', node)
    if not (rid and bounds):
        continue
    x1, y1, x2, y2 = map(int, bounds.groups())
    label = rid.group(1) or cls.group(1) if cls else rid.group(1)
    print(f"{label:52s} click={click.group(1) if click else '?':5s} center=({(x1+x2)//2},{(y1+y2)//2})")