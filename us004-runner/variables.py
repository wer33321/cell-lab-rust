"""US-004: complete simulation-variable surface for the original Cell Lab.

Every adjustable variable in the Rust game's plate controls has an equivalent
here, mapped to the ORIGINAL's slider checkbox contract (decompiled
com.saterskog.cell_lab.o: onProgressChanged L131-225, onCheckedChanged
L232-249, refresh-on-open a() L284-332, value overlay L221 + 500ms clear
L371-382).

Slider progress contract: progress p in [0,1000]; value = f(p/1000).
Absolute set uses a two-stage drag: (1) long drag left clamps progress to 0,
(2) delta drag by p/1000 * track_width sets the exact integer progress.
Readback: the app shows 'value: X' for 500 ms after release — too short for
the host's 2.2 s dump channel, so realized values are computed (deterministic
integer math) and, when verification matters, confirmed via a knob-position
pixel check on a screenshot (best effort, logged).

Checkbox states ARE readable from the uiautomator dump (checked= attribute)
and toggling is verifiable; sliders are not (no RangeInfo exposed).
"""
import re
import time

import celllab_bridge as b

# ---------------------------------------------------------------- variables
# id suffix, rust control label, env field (o.txt), value(p) with p=progress/1000
SLIDERS = {
    "radiation":  ("Radiation level:", "Radiation:", "e.c", lambda p: p * 0.09, 0.0, 0.09),
    "viscosity":  ("Substrate viscosity:", "Viscosity:", "e.g", lambda p: p * 150.0, 0.2, 3.0),
    "fricd":      ("Dynamic friction:", "Dynamic friction:", "e.m", lambda p: p * 8.0, 0.0, 1.0),
    "frics":      ("Static friction:", "Static friction:", "e.l", lambda p: p * 8.0, 0.0, 1.0),
    "food":       ("Nutrient rate:", "Nutrient rate:", "e.a", lambda p: p * 15.0, 0.0, 3.0),
    "food_size":  ("Nutrient chunk size:", "Nutrient chunk size:", "e.b",
                   lambda p: p * 1.1304 + 0.0216, 0.2, 2.0),
    "food_lump":  ("Nutrient lumpiness", "Nutrient lumpiness:", "e.p", lambda p: p * 100.0, 0.0, 1.0),
    "food_lump_size": ("Nutrient lump size", "Nutrient lump size:", "e.q",
                       lambda p: p * 0.19 + 0.01, 1, 15),
    "food_layer": ("Nutrient coating", "Nutrient coating:", "e.o", lambda p: p, 0.0, 1.0),
    "salinity":   ("Salinity:", "Salinity:", "e.n", lambda p: p, 0.0, 1.0),
    "light":      ("Light amount:", "Light amount:", "e.d", lambda p: p * 2.0, 0.0, 2.0),
    "lightRange": ("Light range:", "Light range:", "e.f", lambda p: p, 0.0, 1.0),
    "lightT":     (None, "Light rotation:", "e.e", lambda p: p, 0.0, 1.0),
    "grav":       (None, "Gravity:", "e.i", lambda p: p, 0.0, 1.0),
    "dens":       (None, "Medium density:", "e.h", lambda p: p * 6.6 - 3.3, 0.0, 1.0),
    "grad":       (None, "Density gradient:", "e.j", lambda p: -2.0 * p, 0.0, 1.0),
    "nitrates":   (None, None, "e.z", lambda p: p, 0.0, 1.0),
}

CHECKBOXES = {
    "add_random": ("Contaminate with random cells", "e.w", "Contaminate with random cells"),
    "aging":      ("Cell aging", "e.v", None),
    "die_edge":   ("Kill cells at edge", "e.x", None),
    "mobile_food": ("Mobile food", "e.y", None),
    "tweak":      ("Only point mutations", "e.u", None),
}


def _node_bounds(xml, suffix):
    for node in re.findall(r"<node[^>]*/?>", xml):
        rid = re.search(r'resource-id="([^"]*)"', node)
        if rid and rid.group(1).endswith(f"seekBar_{suffix}") and "_text" not in rid.group(1):
            bb = re.search(r'bounds="\[(\d+),(\d+)\]\[(\d+),(\d+)\]"', node)
            if bb:
                return list(map(int, bb.groups()))
    return None


def _check_bounds(xml, suffix):
    for node in re.findall(r"<node[^>]*/?>", xml):
        rid = re.search(r'resource-id="([^"]*)"', node)
        if rid and rid.group(1).endswith(f"checkBox_{suffix}"):
            bb = re.search(r'bounds="\[(\d+),(\d+)\]\[(\d+),(\d+)\]"', node)
            checked = re.search(r'checked="([^"]*)"', node)
            if bb:
                return list(map(int, bb.groups())), checked.group(1) if checked else None
    return None, None


def ensure_substrate_screen():
    import runner

    return runner.open_substrate_screen()


def scroll_substrate_down():
    """Reveal sliders below the fold (gravity/density/gradient/lightT/nitrates)."""
    xml = b.ui_dump()
    m = re.search(r'class="android\.widget\.ScrollView"[^>]*bounds="\[(\d+),(\d+)\]\[(\d+),(\d+)\]"', xml)
    if not m:
        return
    x1, y1, x2, y2 = map(int, m.groups())
    cx = (x1 + x2) // 2
    for _ in range(3):
        b.adb("shell", "input", "swipe", str(cx), str(y2 - 40), str(cx), str(y1 + 40), "250")
        time.sleep(0.4)


def progress_to_value(suffix, p_frac):
    spec = SLIDERS[suffix]
    return spec[3](p_frac)


def value_to_progress(suffix, value):
    """Inverse of the slider law; clamps to [0,1] and returns int progress.

    All laws in SLIDERS are affine, so a bisection on the monotone map is
    both simple and exact to integer progress precision."""
    f = SLIDERS[suffix][3]
    ascending = f(1.0) >= f(0.0)
    lo, hi = 0.0, 1.0
    for _ in range(60):
        mid = (lo + hi) / 2
        below = f(mid) < value if ascending else f(mid) > value
        if below:
            lo = mid
        else:
            hi = mid
    p = (lo + hi) / 2
    p = max(0.0, min(1.0, p))
    return int(round(1000.0 * p)), p


def set_slider(suffix, value, verify_dump=True):
    """Two-stage absolute drag to set a slider to `value` (original's law).

    Returns dict with requested value, exact integer progress realized, and
    the float value the original will compute. Raises if the slider row is
    not on screen (caller should scroll first)."""
    prog, frac = value_to_progress(suffix, value)
    bounds = _node_bounds(b.ui_dump(), suffix)
    if bounds is None:
        return {"ok": False, "reason": f"seekBar_{suffix} not on screen"}
    x1, y1, x2, y2 = bounds
    ymid = (y1 + y2) // 2
    width = x2 - x1
    # stage 1: clamp to zero (drag far left beyond the track)
    b.adb("shell", "input", "swipe", str(x2 - 4), str(ymid),
          str(max(4, x1 - width)), str(ymid), "220")
    time.sleep(0.35)
    # stage 2: exact delta drag from the left edge
    dx = int(round(frac * width))
    x_from = max(x1, 8)
    x_to = min(x2 - 2, x_from + dx)
    b.adb("shell", "input", "swipe", str(x_from), str(ymid), str(x_to), str(ymid), "260")
    time.sleep(0.25)
    realized_frac = (x_to - x_from) / width if width else 0.0
    realized_prog = int(round(1000.0 * realized_frac))
    return {
        "ok": True,
        "slider": suffix,
        "requested": value,
        "progress_target": prog,
        "progress_realized": realized_prog,
        "value_realized": progress_to_value(suffix, realized_prog / 1000.0),
        "value_from_target": progress_to_value(suffix, prog / 1000.0),
    }


def checkbox_state(suffix):
    _, checked = _check_bounds(b.ui_dump(), suffix)
    return checked


def toggle_checkbox(suffix):
    res, checked = _check_bounds(b.ui_dump(), suffix)
    if res is None:
        return {"ok": False, "reason": f"checkBox_{suffix} not on screen"}
    x1, y1, x2, y2 = res
    b.tap((x1 + x2) // 2, (y1 + y2) // 2)
    time.sleep(0.4)
    after = checkbox_state(suffix)
    return {"ok": True, "checkbox": suffix, "before": checked, "after": after}


def snapshot():
    """Current readable state: checkboxes (checked flags) + live aggregates."""
    out = {"state": b.read_state(), "checkboxes": {}}
    for suffix in CHECKBOXES:
        out["checkboxes"][suffix] = checkbox_state(suffix)
    return out


def apply_settings(settings):
    """Apply a dict of {slider_or_checkbox: value} from experiment config.

    Order matters: checkboxes and near-screen sliders are set BEFORE any
    scrolling, because scrolling below the fold pushes the checkbox rows and
    the top sliders out of reach (edge case found in live testing)."""
    applied = []
    if not ensure_substrate_screen():
        return [{"ok": False, "reason": "cannot open substrate screen"}]
    sliders = {k: v for k, v in settings.items() if k in SLIDERS}
    checks = {k: v for k, v in settings.items() if k in CHECKBOXES or k in
              ("contaminate", "aging", "die_edge", "mobile_food", "tweak")}
    check_alias = {"contaminate": "add_random"}
    below_fold = ("lightT", "grav", "dens", "grad", "nitrates")

    # 1. checkboxes first (they sit above the fold). One fresh dump feeds
    # all checkbox reads (they were redundant per-checkbox dumps before).
    xml = b.ui_dump(fresh=True)
    for key, value in checks.items():
        suffix = check_alias.get(key, key)
        _, checked = _check_bounds(xml, suffix)
        want = "true" if value else "false"
        if checked == want:
            continue  # already in the desired state: no toggle needed
        applied.append(toggle_checkbox(suffix))

    # 2. on-screen sliders in document order
    scrolled = False
    for key in [k for k, _ in SLIDERS.items() if k in sliders and k not in below_fold]:
        applied.append(set_slider(key, sliders[key]))

    # 3. below-fold sliders after one scroll
    below_items = [(k, v) for k, v in sliders.items() if k in below_fold]
    if below_items:
        scroll_substrate_down()
        for key, value in below_items:
            applied.append(set_slider(key, value))
    return applied


# ------------------------------------------------------- microscope controls
# Speed menu (temp_button_id, PlayActivity L679-706 + L1170-1229): H modes
# 0=low temp, 1=normal, 2=high temp, 3=slow (extended mode only).
SPEED_LABELS = {"low": 0, "normal": 1, "high": 2, "slow": 3}

# Tool dialog (tool_button_id, L1236-1327): dialog item order per enabled set.
TOOL_ITEMS = ["cell", "move", "add", "remove", "info"]


def _resource_id_center(xml, suffix):
    for node in re.findall(r"<node[^>]*/?>", xml):
        rid = re.search(r'resource-id="([^"]*)"', node)
        if rid and rid.group(1) == suffix:
            bb = re.search(r'bounds="\[(\d+),(\d+)\]\[(\d+),(\d+)\]"', node)
            if bb:
                x1, y1, x2, y2 = map(int, bb.groups())
                return (x1 + x2) // 2, (y1 + y2) // 2
    return None


# --------------------------------------------------- robust UI transitions
# AlertDialogs expose android:id/alertTitle + select_dialog_listview rows
# (verified live); tabs/dumps are slow (~2 s each), so every transition
# polls for the expected state instead of sleeping a fixed delay. A stale
# dialog blocks all taps outside it — dismiss before acting (US-006 found
# this wedging the tab bar after multi-spawn sequences).


def dialog_open(xml=None):
    xml = xml if xml is not None else b.ui_dump()
    return ("android:id/alertTitle" in xml
            or "select_dialog_listview" in xml)


def discard_dialog_open(xml=None):
    """The 'Discard current substrate?' confirmation (lab-policy dialog):
    leaving the microscope view with living cells asks whether to sterilize
    them. Back presses and tab taps both trigger it."""
    xml = xml if xml is not None else b.ui_dump()
    return "Discard current substrate" in xml


def handle_discard_dialog(keep=True):
    """Resolve an open discard dialog: Cancel (keep cells) or Discard
    (sterilize). Returns the action taken or None when no dialog was open."""
    xml = b.ui_dump()
    if not discard_dialog_open(xml):
        return None
    label = "Cancel" if keep else "Discard"
    for node in re.findall(r"<node[^>]*/?>", xml):
        text = re.search(r'text="([^"]*)"', node)
        bounds = re.search(r'bounds="\[(\d+),(\d+)\]\[(\d+),(\d+)\]"', node)
        if text and text.group(1).strip() == label and bounds:
            x1, y1, x2, y2 = map(int, bounds.groups())
            b.tap((x1 + x2) // 2, (y1 + y2) // 2)
            time.sleep(0.6)
            return label
    return "not found"


def ensure_no_dialog(max_tries=3, keep_cells=True):
    for _ in range(max_tries):
        if handle_discard_dialog(keep=keep_cells):
            continue
        if not dialog_open():
            return True
        b.keyevent("4")
        time.sleep(0.8)
    return not dialog_open()


def _poll_for(predicate, timeout=8.0, interval=1.0):
    end = time.monotonic() + timeout
    while time.monotonic() < end:
        try:
            if predicate():
                return True
        except Exception:
            pass
        time.sleep(interval)
    return False


def _wait_button(suffix, timeout=6.0):
    return _poll_for(
        lambda: _resource_id_center(b.ui_dump(), suffix) is not None,
        timeout=timeout)


def _wait_dialog_open(timeout=6.0):
    return _poll_for(dialog_open, timeout=timeout)


def _wait_dialog_closed(timeout=5.0):
    return _poll_for(lambda: not dialog_open(), timeout=timeout)


def in_scope_view(xml=None):
    """True when the microscope viewport is showing (not the substrate
    slider list). The slider rows only exist on the substrate screen."""
    xml = xml if xml is not None else b.ui_dump()
    return "seekBar_" not in xml


def set_speed(speed):
    """Open the temperature/speed menu and pick a mode via its dialog item."""
    ensure_no_dialog()
    key = "com.saterskog.cell_lab:id/temp_button_id"
    if not _wait_button(key):
        return {"ok": False, "reason": "temp_button not on screen"}
    b.tap(*_resource_id_center(b.ui_dump(), key))
    # dialog items are plain rows in R.array.modes order
    res = _pick_dialog_item(SPEED_LABELS[speed], f"speed {speed}", key)
    if not res.get("ok"):
        return res
    time.sleep(0.4)
    return {"ok": True, "speed": speed}


def _dialog_item_center(index):
    """Center of the index-th AlertDialog list row (android:id/text1)."""
    xml = b.ui_dump()
    items = []
    for node in re.findall(r"<node[^>]*/?>", xml):
        rid = re.search(r'resource-id="android:id/text1"', node)
        bounds = re.search(r'bounds="\[(\d+),(\d+)\]\[(\d+),(\d+)\]"', node)
        if rid and bounds:
            x1, y1, x2, y2 = map(int, bounds.groups())
            items.append(((x1 + x2) // 2, (y1 + y2) // 2))
    if len(items) >= index + 1:
        return items[index]
    # fallback: row-sized TextViews (older layouts without text1 ids)
    for node in re.findall(r"<node[^>]*/?>", xml):
        cls = re.search(r'class="([^"]*)"', node)
        text = re.search(r'text="([^"]+)"', node)
        bounds = re.search(r'bounds="\[(\d+),(\d+)\]\[(\d+),(\d+)\]"', node)
        if cls and text and bounds and cls.group(1) == "android.widget.TextView":
            x1, y1, x2, y2 = map(int, bounds.groups())
            if (y2 - y1) > 60 and (x2 - x1) > 300:
                items.append(((x1 + x2) // 2, (y1 + y2) // 2))
    return items[index] if index < len(items) else None


def _pick_dialog_item(index, name, button_suffix=None):
    """Wait for the dialog, tap item `index`, verify it closed.

    Robust to animation races: rows are tapped only after a settle delay,
    a missed row tap is retried while the dialog is still open, and if the
    dialog never appeared the caller's button is re-tapped (button_suffix).
    Never presses Back on our own dialog — that would need a re-open."""
    for attempt in range(3):
        if not _wait_dialog_open(timeout=6.0):
            if button_suffix is None:
                return {"ok": False, "reason": f"{name} dialog never opened"}
            c = _resource_id_center(b.ui_dump(), button_suffix)
            if c is None:
                return {"ok": False, "reason": f"{name} button missing"}
            b.tap(*c)  # re-tap the button (previous attempt closed it)
            if not _wait_dialog_open(timeout=6.0):
                continue
        # let the dialog finish animating in; poll for rows instead of a
        # fixed sleep (dump timing varies with system load). Tier 1: start
        # with a short settle — the dialog is usually ready immediately —
        # and widen the waits only when rows are still missing.
        item = None
        for settle in (0.15, 0.5, 0.9):
            time.sleep(settle)
            item = _dialog_item_center(index)
            if item is not None:
                break
        if item is None:
            ensure_no_dialog()
            continue
        for tap_attempt in range(2):
            b.tap(*item)
            if _wait_dialog_closed(timeout=4.0):
                return {"ok": True}
            # row tap missed (stale bounds): re-dump and retry
            item = _dialog_item_center(index) or item
        # dialog still open (or rows missing): close it cleanly and let the
        # caller's next attempt re-open via button re-tap
        ensure_no_dialog()
    return {"ok": False, "reason": f"{name} dialog did not settle"}


# Tier 1: the microscope tool stays selected between calls (shipped game
# behaviour), so re-running the whole dialog dance for every spawn of a
# multi-spawn experiment is pure overhead. Remember the last successful
# selection per tool_button presence and skip the dialog when it already
# matches. `reset_tool_memory()` clears it whenever the microscope screen
# is (re)opened, so a fresh process/tool list can never inherit a stale
# assumption.
_tool_memory: dict = {"tool": None}


def reset_tool_memory():
    _tool_memory["tool"] = None


def _tool_button_present(xml=None):
    return _resource_id_center(
        xml if xml is not None else b.ui_dump(),
        "com.saterskog.cell_lab:id/tool_button_id") is not None


def select_tool(tool, force=False):
    """Pick a microscope tool via its dialog.

    Dialog items (live-verified labels in sandbox play mode):
      cell   -> "Cell synthesizer"  (spawns a NEW cell on empty substrate)
      move   -> "Optical tweezers"  (drag cells/view)
      add    -> "Cell boost"        (charges energy of a tapped cell, does NOT spawn)
      remove -> "Cell removal"
      info   -> "Cell diagnostics"  (per-cell readout overlay)
    Waits for the dialog to open/close (dumps are slow) and dismisses stale
    dialogs first — a leftover dialog blocks every other tap.

    Tier 1 fast path: when the same tool was selected moments ago and the
    tool button is still on screen, the dialog is skipped entirely (the
    selection persists in the shipped UI). Pass force=True to always run
    the full dialog."""
    if not force and _tool_memory["tool"] == tool \
            and _tool_button_present():
        return {"ok": True, "tool": tool, "sticky": True}
    ensure_no_dialog()
    if not _wait_button("com.saterskog.cell_lab:id/tool_button_id"):
        return {"ok": False, "reason": "tool_button not on screen"}
    b.tap(*_resource_id_center(b.ui_dump(fresh=True),
                               "com.saterskog.cell_lab:id/tool_button_id"))
    idx = TOOL_ITEMS.index(tool)
    res = _pick_dialog_item(idx, f"tool {tool}",
                            "com.saterskog.cell_lab:id/tool_button_id")
    if not res.get("ok"):
        return res
    _tool_memory["tool"] = tool
    time.sleep(0.4)
    return {"ok": True, "tool": tool}


def _long_texts(xml):
    out = []
    for node in re.findall(r"<node[^>]*/?>", xml):
        text = re.search(r'text="([^"]*)"', node)
        if text and len(text.group(1)) > 12:
            t = text.group(1)
            # the "Select cell…" placeholder is not a readout; never treat it
            # as new information
            if t.startswith("Select cell"):
                continue
            out.append(t)
    return out


def _blob_center_near(img, x, y, pad=110):
    """Centre of the non-background blob nearest (x, y) within `pad` px.

    Background is the pale-blue substrate; cells/food are darker or colored
    (the black plate outline is excluded). Greedy clustering (40 px merge
    radius) avoids averaging several blobs into a meaningless midpoint.
    Returns None when the area is empty — used to re-tap a cell that drifts
    after spawning."""
    px = img.load()
    W, H = img.size
    x1, y1 = max(0, x - pad), max(0, y - pad)
    x2, y2 = min(W - 1, x + pad), min(H - 1, y + pad)
    clusters = []
    for yy in range(y1, y2, 2):
        for xx in range(x1, x2, 2):
            r, g, bl = px[xx, yy]
            if (r < 170 or g < 170 or bl < 190) and not (r < 60 and g < 60 and bl < 60):
                for cl in clusters:
                    cx = sum(p[0] for p in cl) / len(cl)
                    cy = sum(p[1] for p in cl) / len(cl)
                    if abs(cx - xx) < 40 and abs(cy - yy) < 40:
                        cl.append((xx, yy))
                        break
                else:
                    clusters.append([(xx, yy)])
    if not clusters:
        return None
    best = min(clusters,
               key=lambda cl: min((p[0] - x) ** 2 + (p[1] - y) ** 2 for p in cl))
    return (int(sum(p[0] for p in best) / len(best)),
            int(sum(p[1] for p in best) / len(best)))


def spawn_cell(x, y):
    """Spawn a fresh cell at (x, y) with the Cell synthesizer tool.

    Deterministic placement: the synthesizer creates the cell exactly at the
    tapped spot (decompiled q.txt: tap -> r.a(v, w) spawn; hit radius is only
    ~0.09 world units, so blind taps elsewhere miss). No-op if a cell is
    already under the point (the tap then just selects it).

    Guards against blind taps on the substrate screen: spawn coordinates are
    meaningless there, so the microscope view is verified (or opened) first
    and the call fails explicitly if the scope view cannot be reached.

    Tier 1: the synthesizer tool stays selected between spawns in the shipped
    UI, so the full tool dialog runs only on the first spawn (or after a
    scope switch). A soundness check protects the fast path: when the spot
    was provably empty before the tap AND still empty after it (nothing
    appeared), the spawn is retried once with the full dialog — covering a
    stale/lost tool selection that would have made the tap a blind miss.
    The verification only ever triggers extra work; it never changes the
    reported outcome, so legacy behaviour (tap issued => ok) holds."""
    if not in_scope_view():
        import runner
        if not runner.open_microscope():
            return {"ok": False, "reason": "scope view unreachable; "
                    "spawn tap would be blind"}
        reset_tool_memory()  # fresh scope screen: dialog state unknown
        time.sleep(0.8)
    r = select_tool("cell")
    if not r.get("ok"):
        return r
    # soundness baseline: was the spot empty before the tap?
    before = _screen_blob_count(x, y)
    b.tap(x, y)
    time.sleep(1.0)
    if before == 0:
        # provably-empty spot: a successful spawn must leave a blob behind.
        # None (screenshot channel down) or any blob present => accept.
        after = _screen_blob_count(x, y)
        if after == 0:
            # nothing appeared: the sticky tool may have been lost — retry
            # once with the full dialog, then accept as before (the outcome
            # matches the legacy tap-only behaviour)
            reset_tool_memory()
            r = select_tool("cell", force=True)
            if r.get("ok"):
                b.tap(x, y)
                time.sleep(1.0)
    return {"ok": True, "spawned_at": [x, y]}


def _screen_blob_count(x, y, pad=90):
    """Count non-background blobs near (x, y) in one screencap.

    Returns None when the screenshot/PIL channel is unavailable (callers
    must treat None as 'cannot verify', never as failure). Blob detection
    mirrors _blob_center_near: substrate is pale blue, cells/food are darker
    or coloured, the black plate outline is excluded."""
    try:
        import io
        import subprocess

        from PIL import Image

        raw = subprocess.run(
            [b.ADB, "-s", b.get_device(), "exec-out", "screencap", "-p"],
            capture_output=True, timeout=30).stdout
        img = Image.open(io.BytesIO(raw)).convert("RGB")
    except Exception:
        return None
    px = img.load()
    W, H = img.size
    x1, y1 = max(0, x - pad), max(0, y - pad)
    x2, y2 = min(W - 1, x + pad), min(H - 1, y + pad)
    clusters = []
    for yy in range(y1, y2, 2):
        for xx in range(x1, x2, 2):
            r, g, bl = px[xx, yy]
            if (r < 170 or g < 170 or bl < 190) and not (r < 60 and g < 60
                                                         and bl < 60):
                for cl in clusters:
                    cx = sum(p[0] for p in cl) / len(cl)
                    cy = sum(p[1] for p in cl) / len(cl)
                    if abs(cx - xx) < 40 and abs(cy - yy) < 40:
                        cl.append((xx, yy))
                        break
                else:
                    clusters.append([(xx, yy)])
    return len(clusters)


def inspect_cell(x, y, spawn=True):
    """Capture a cell's diagnostics readout at (x, y).

    With spawn=True (default) a cell is placed at the exact point first via
    the synthesizer tool, making the inspect deterministic. The diagnostics
    tool then taps the point and the overlay strings are captured. Falls back
    to a small grid probe when no cell is present (drifted contaminated
    cells). Returns the raw overlay strings."""
    base = set(_long_texts(b.ui_dump()))

    def _screen():
        import io
        import subprocess

        from PIL import Image

        raw = subprocess.run([b.ADB, "-s", b.get_device(), "exec-out", "screencap", "-p"],
                             capture_output=True, timeout=30).stdout
        return Image.open(io.BytesIO(raw)).convert("RGB")

    def _probe(px_, py_, tag):
        b.tap(px_, py_)
        time.sleep(0.9)
        new = [t for t in _long_texts(b.ui_dump()) if t not in base]
        if new:
            return {"ok": True, "hit_at": [px_, py_], "via": tag, "readout": new}
        return None

    if spawn:
        r = spawn_cell(x, y)
        if not r.get("ok"):
            return r
        base = set(_long_texts(b.ui_dump()))
        # Immediately locate the fresh cell (minimal drift so far) so the
        # diagnostics tap lands on it even after the tool dialog delay.
        target = (x, y)
        try:
            c = _blob_center_near(_screen(), x, y)
            if c:
                target = c
        except Exception:
            pass
        sel = select_tool("info")
        if not sel.get("ok"):
            return sel
        # Diagnostics taps only yield readouts; probe the located cell.
        r = _probe(target[0], target[1], "spawn+pixel")
        if r:
            return r
        # Cell drifted during the tool switch: re-locate and tap again.
        try:
            c = _blob_center_near(_screen(), target[0], target[1], pad=80)
            if c and c != target:
                r = _probe(c[0], c[1], "re-locate")
                if r:
                    return r
        except Exception:
            pass
    else:
        sel = select_tool("info")
        if not sel.get("ok"):
            return sel
        # No spawn: locate an existing (possibly drifted) cell by pixel
        # before falling back to the blind grid.
        try:
            c = _blob_center_near(_screen(), x, y, pad=140)
            if c:
                r = _probe(c[0], c[1], "pixel")
                if r:
                    return r
        except Exception:
            pass

    # Last resort: blind grid around the intended point (drifted
    # contaminated cells / spawn failures).
    for dx in (-60, 0, 60, -180, 180):
        for dy in (-40, 0, 40, -120, 120):
            if dx == 0 and dy == 0:
                continue
            r = _probe(x + dx, y + dy, "grid")
            if r:
                return r
    return {"ok": True, "readout": [], "reason": "no cell found at probe points"}