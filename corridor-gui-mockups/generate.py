#!/usr/bin/env python3
"""Generate the corridor-GUI redesign mockup as figcraft node.create commands.

Three top-level frames (one PNG each on export): Status, Corridors, Baselines.
Design language is borrowed from repopull's theme.py palette; typography is
scaled up (15px body, 24px page titles) per the KDE-HIG complaint.
"""
import json

# ---- KDE Breeze Dark tokens, straight from /usr/share/color-schemes/BreezeDark.colors
# on this machine, with three documented lifts where the scheme has no token
# for the role (line/hover tones) or where its own choice fails contrast.
BG          = "#141618"  # [Colors:View] BackgroundNormal
SURFACE     = "#202326"  # [Colors:Window] BackgroundNormal
SURFACE2    = "#292c30"  # [Colors:Button] BackgroundNormal
RAISED      = "#3b4147"  # one step above Button bg; hover tone (derived)
LINE        = "#31363b"  # border / separator (derived; scheme has no line token)
TEXT        = "#fcfcfc"  # ForegroundNormal
MUTED       = "#a1a9b1"  # ForegroundInactive
FAINT       = "#777d83"  # ForegroundInactive pulled toward BG; meta text only
ACCENT      = "#3daee9"  # Selection / DecorationFocus / ForegroundActive
ACCENT_TEXT = "#101418"  # dark text on accent: ~7:1; Breeze's white-on-blue is 2.6:1
OK          = "#27ae60"  # ForegroundPositive
WARN        = "#f67400"  # ForegroundNeutral
DANGER      = "#da4453"  # ForegroundNegative — strokes and badges
DANGER_TEXT = "#e2596a"  # Negative lifted to clear AA 4.5:1 for text on dark
FONT        = "Cantarell"
MONO        = "Fira Code"

def blend(fg, bg, alpha):
    """Pre-compute fg@alpha over bg so translucent fills survive any renderer."""
    f = fg.lstrip("#"); b = bg.lstrip("#")
    out = []
    for i in (0, 2, 4):
        c = int(b[i:i+2], 16) + (int(f[i:i+2], 16) - int(b[i:i+2], 16)) * alpha
        out.append(round(c))
    return "#%02x%02x%02x" % tuple(out)

def rect(x, y, w, h, fill=None, stroke=None, sw=1.0, r=0, name=None):
    props = {}
    if fill:   props["fill"] = fill
    if stroke: props["stroke"] = stroke; props["strokeWeight"] = sw
    if r:      props["cornerRadius"] = r
    p = {"type": "rectangle", "x": x, "y": y, "width": w, "height": h, "props": props}
    if name: p["name"] = name
    return p

def ell(x, y, w, h, fill=None, stroke=None, sw=1.0):
    props = {}
    if fill:   props["fill"] = fill
    if stroke: props["stroke"] = stroke; props["strokeWeight"] = sw
    return {"type": "ellipse", "x": x, "y": y, "width": w, "height": h, "props": props}

def text(x, y, s, size=13, color=TEXT, weight=400, w=None, align=None, ls=None, mono=False):
    props = {"fontFamily": MONO if mono else FONT,
             "fontSize": size, "fontWeight": weight, "fill": color}
    if w is not None: props["width"] = w
    if align: props["textAlign"] = align
    if ls is not None: props["letterSpacing"] = ls
    return {"type": "text", "x": x, "y": y, "text": s, "props": props}

# ---------------------------------------------------------------- chrome

def sidebar(selected, badge_corridors="3", badge_baselines="2"):
    """Left navigation rail + its live-state block. Returns child nodes."""
    c = []
    c.append(rect(0, 0, 248, 744, fill=SURFACE))
    c.append(rect(247, 0, 1, 744, fill=LINE))
    # brand
    c.append(rect(20, 20, 30, 30, fill=ACCENT, r=8))
    c.append(text(27, 26, "↔", 15, ACCENT_TEXT, 700))
    c.append(text(60, 20, "Corridor", 20, TEXT, 700))
    c.append(text(60, 46, "Strata ↔ DSH context corridor", 12, MUTED))
    # nav
    items = [("Status", None), ("Corridors", badge_corridors),
             ("Baselines", badge_baselines), ("Watch", None), ("Settings", None)]
    y = 96
    for name, badge in items:
        sel = name == selected
        if sel:
            c.append(rect(12, y, 224, 40, fill=SURFACE2, r=8))
            c.append(rect(12, y, 3, 40, fill=ACCENT, r=2))
        c.append(text(32, y + 11, name, 15, TEXT if sel else MUTED, 600 if sel else 500))
        if badge:
            c.append(rect(196, y + 10, 30, 20, fill=RAISED, r=10))
            c.append(text(196, y + 14, badge, 11, TEXT, 600, w=30, align="center"))
        y += 46
    # live state block
    c.append(text(24, 556, "LIVE STATE", 11, MUTED, 700, ls=1))
    c.append(rect(24, 578, 88, 26, fill=blend(OK, SURFACE, 0.15),
                  stroke=blend(OK, SURFACE, 0.35), r=13))
    c.append(text(24, 585, "ALIGNED", 12, OK, 700, w=88, align="center"))
    c.append(text(24, 614, "wall 262,144 · ratio 0.75", 12, MUTED))
    c.append(text(24, 634, "checked 12:31:05", 12, FAINT))
    c.append(rect(24, 698, 200, 1, fill=LINE))
    c.append(text(24, 710, "v0.1.0 · CLI found", 11, FAINT))
    return c

def statusbar(left, right="watch: idle · CLI: strata-dsh-corridor.sh"):
    return [rect(0, 744, 1120, 36, fill=SURFACE),
            rect(0, 744, 1120, 1, fill=LINE),
            text(24, 754, left, 13, MUTED),
            text(660, 755, right, 12, FAINT, w=436, align="right")]

def header(title, desc):
    return [text(280, 26, title, 24, TEXT, 700),
            text(280, 62, desc, 13, MUTED, w=800)]

def button(x, y, w, label, kind="secondary"):
    """secondary | primary | danger — the three affordance styles."""
    if kind == "primary":
        return [rect(x, y, w, 38, fill=ACCENT, r=8),
                text(x, y + 10, label, 14, ACCENT_TEXT, 600, w=w, align="center")]
    if kind == "danger":
        return [rect(x, y, w, 38, fill=BG, stroke=DANGER, r=8),
                text(x, y + 10, label, 14, DANGER_TEXT, 600, w=w, align="center")]
    return [rect(x, y, w, 38, fill=SURFACE2, stroke=LINE, r=8),
            text(x, y + 10, label, 14, TEXT, 500, w=w, align="center")]

def card(x, y, w, h, heading):
    return [rect(x, y, w, h, fill=SURFACE, stroke=LINE, r=10),
            text(x + 24, y + 18, heading, 11, MUTED, 700, ls=1)]

def setting_row(x, y, w, title, hint, value, value_color=TEXT, value_mono=False):
    """repopull SettingRow: bold title + muted hint left, value right, rule below."""
    nodes = [text(x, y + 6, title, 15, TEXT, 600, w=w - 220),
             text(x, y + 28, hint, 13, MUTED, w=w - 220),
             text(x + w - 420, y + 10, value, 14, value_color, 600,
                  w=420, align="right", mono=value_mono),
             rect(x, y + 50, w, 1, fill=LINE)]
    return nodes

def recent_commands(y):
    """Compact ledger of recent CLI calls — the on-demand home for raw output."""
    c = card(280, y, 808, 134, "RECENT COMMANDS")
    c.append(text(560, y + 18, "Show raw output →", 12, ACCENT, 600, w=504, align="right"))
    rows = [
        ("status 256k-corridor --json", "12:31:05"),
        ("list --json", "12:31:05"),
        ("apply 256k-corridor --skip-poll", "12:24:10"),
    ]
    ry = y + 44
    for cmd, when in rows:
        c.append(ell(304, ry + 4, 8, 8, fill=OK))
        c.append(text(322, ry, cmd, 13, TEXT, mono=True))
        c.append(text(600, ry + 1, when, 12, FAINT, w=160, align="right"))
        ry += 30
    return c

# ---------------------------------------------------------------- frame 1: Status

def frame_status():
    c = sidebar("Status")
    c += header("Status",
                "Live health of the corridor — this page only reads; it never changes your settings.")
    # header-right controls
    c.append(text(752, 37, "auto-refresh", 13, MUTED))
    c.append(rect(846, 36, 34, 18, fill=ACCENT, r=9))
    c.append(ell(862, 38, 14, 14, fill=TEXT))
    c += button(968, 26, 124, "Refresh now")
    # verdict banner
    c.append(rect(280, 94, 808, 64, fill=blend(OK, BG, 0.10),
                  stroke=blend(OK, BG, 0.35), r=10))
    c.append(ell(302, 120, 12, 12, fill=OK))
    c.append(text(326, 110, "ALIGNED — Strata's wall and DSH's window agree", 15, OK, 600))
    c.append(text(740, 118, "checked 12:31:05 · refreshes every 5 s", 12, MUTED, w=328, align="right"))
    # the five numbers card
    c += card(280, 174, 808, 330, "THE FIVE NUMBERS")
    rows = [
        ("What Strata allows (the engine wall)",
         "Strata's live n_ctx — the hard ceiling every request must fit under", "262,144 (256K)"),
        ("What DSH thinks the window is",
         "From the last logged request; must equal the wall above", "262,144 (256K)"),
        ("Output cap per reply",
         "Largest single reply DSH will ask for", "32,768"),
        ("Compaction trigger ratio",
         "Compaction starts at window × ratio; 0.75 is the verified corridor value", "0.75"),
        ("KV memory mode",
         "baseline — Strata resolves INT8 (near-lossless KV)", "automatic"),
    ]
    y = 214
    for t, h, v in rows:
        c += setting_row(304, y, 760, t, h, v, value_mono=True)
        y += 54
    # quiet reassurance + way to the action page
    c.append(ell(280, 528, 10, 10, fill=OK))
    c.append(text(298, 524, "No warnings — the gate arithmetic passes with 32,768 tokens of margin.", 13, MUTED))
    c.append(text(280, 560, "Switch corridor →", 14, ACCENT, 600))
    c.append(text(400, 562, "browse the declared corridors and preview a switch on the Corridors page", 13, MUTED))
    c += recent_commands(600)
    c += statusbar("Auto-refresh on · last check 12:31:05 · corridor ALIGNED")
    return {"command": "node.create",
            "params": {"type": "frame", "name": "corridor-status", "x": 0, "y": 0,
                       "width": 1120, "height": 780, "props": {"fill": BG}, "children": c}}

# ---------------------------------------------------------------- frame 2: Corridors

def pill(x, y, w, label, fg, bg):
    return [rect(x, y, w, 20, fill=blend(fg, bg, 0.15), stroke=blend(fg, bg, 0.35), r=10),
            text(x, y + 4, label, 10, fg, 700, w=w, align="center")]

def frame_corridors():
    c = sidebar("Corridors")
    c += header("Corridors",
                "Browse the declared corridors, preview a switch, then apply it — the CLI re-checks the gate and refuses anything unsafe.")
    # profile list (library column)
    rows = [
        ("128k-stable", "window 131,072 (128K) · ratio 0.70 · safe", None),
        ("256k-corridor", "window 262,144 (256K) · ratio 0.75 · safe", ("ACTIVE", OK)),
        ("512k-experimental", "window 524,288 (512K) · ratio 0.75", ("EXPERIMENTAL", WARN)),
    ]
    y = 96
    for name, sub, badge in rows:
        sel = name == "256k-corridor"
        c.append(rect(280, y, 336, 84, fill=SURFACE,
                      stroke=ACCENT if sel else LINE, sw=1.5 if sel else 1.0, r=10))
        if sel:
            c.append(rect(281, y + 1, 3, 82, fill=ACCENT, r=2))
        c.append(text(300, y + 12, name, 15, TEXT, 600))
        c.append(text(300, y + 38, sub, 12, MUTED, w=300))
        if badge:
            label, color = badge
            pw = 64 if label == "ACTIVE" else 104
            c += pill(616 - pw - 12, y + 12, pw, label, color, SURFACE)
        y += 92
    c.append(text(280, 384, "512k-experimental needs a risk acknowledgement", 12, FAINT, w=336))
    c.append(text(280, 402, "before its Apply button unlocks.", 12, FAINT, w=336))
    # detail card (detail pane)
    c.append(rect(640, 96, 448, 424, fill=SURFACE, stroke=LINE, r=10))
    c.append(text(664, 112, "256k-corridor", 18, TEXT, 700))
    c += pill(664, 142, 64, "gate ok", OK, SURFACE)
    c += pill(736, 142, 52, "safe", MUTED, SURFACE2)
    c.append(text(664, 178, "WHAT CHANGES WHEN YOU APPLY", 11, MUTED, 700, ls=1))
    det = [
        ("DSH contextWindow", "written under ~/.dsh", "262,144"),
        ("Compaction policy", "hot-reloads, no restart", "ratio 0.75"),
        ("Strata instance file", "then Unload → Load in Strata", "n_ctx 262,144"),
        ("Gate arithmetic", "trigger + output ≤ wall", "229,376 ≤ 262,144", OK),
    ]
    y = 200
    for row in det:
        t, h, v = row[0], row[1], row[2]
        vc = row[3] if len(row) > 3 else TEXT
        c += setting_row(664, y, 400, t, h, v, value_color=vc, value_mono=True)
        y += 52
    c += button(664, 428, 150, "Preview changes")
    c += button(830, 428, 234, "Apply 256k-corridor", "primary")
    c.append(text(664, 478, "Applying writes config files; a backup of the current", 12, FAINT, w=400))
    c.append(text(664, 494, "state is kept first, and the gate is re-checked.", 12, FAINT, w=400))
    c += recent_commands(556)
    c += statusbar("Corridors: 3 declared · 1 active (256k-corridor) · unsafe profiles are refused by the CLI",
                   right="dry run writes nothing")
    return {"command": "node.create",
            "params": {"type": "frame", "name": "corridor-corridors", "x": 1200, "y": 0,
                       "width": 1120, "height": 780, "props": {"fill": BG}, "children": c}}

# ---------------------------------------------------------------- frame 3: Baselines

def frame_baselines():
    c = sidebar("Baselines")
    c += header("Baselines",
                "Your safety nets — revert restores an earlier config; a backup of the current state is always kept first.")
    # captured baselines
    c += card(280, 96, 808, 196, "CAPTURED BASELINES")
    caps = [
        ("shipped (known-good)", "the configuration verified healthy 2026-12-30, bundled with the app", "bundled"),
        ("pristine", "your config when you first applied a corridor", "captured"),
        ("before-512k", "captured 2026-12-30 14:02", "custom"),
    ]
    y = 134
    for t, h, badge in caps:
        c.append(text(304, y + 6, t, 15, TEXT, 600, w=560))
        c.append(text(304, y + 28, h, 13, MUTED, w=560))
        c += pill(1064 - 88, y + 12, 88, badge, MUTED, SURFACE2)
        c.append(rect(304, y + 50, 760, 1, fill=LINE))
        y += 52
    # revert
    c += card(280, 308, 808, 150, "REVERT TO")
    c.append(ell(306, 352, 16, 16, fill=SURFACE2, stroke=ACCENT, sw=1.5))
    c.append(ell(311, 357, 6, 6, fill=ACCENT))
    c.append(text(332, 350, "shipped (known-good)", 14, TEXT, 500))
    c.append(ell(306, 386, 16, 16, fill=SURFACE2, stroke=LINE, sw=1.5))
    c.append(text(332, 384, "pristine", 14, TEXT, 500))
    c += button(880, 352, 184, "Revert to shipped…", "danger")
    c.append(text(304, 424, "A confirmation dialog asks before anything is written.", 12, FAINT, w=560))
    # capture
    c += card(280, 474, 808, 110, "CAPTURE A NEW BASELINE")
    c.append(rect(304, 512, 240, 36, fill=SURFACE2, stroke=LINE, r=8))
    c.append(text(316, 521, "tag, e.g. before-512k", 13, FAINT))
    c += button(560, 512, 140, "Snapshot now")
    c.append(text(724, 521, "Writes a copy under baseline/<tag>.", 12, FAINT, w=340))
    c += recent_commands(600)
    c += statusbar("Baselines: 3 available · revert keeps a backup of the current state first",
                   right="")
    return {"command": "node.create",
            "params": {"type": "frame", "name": "corridor-baselines", "x": 2400, "y": 0,
                       "width": 1120, "height": 780, "props": {"fill": BG}, "children": c}}

commands = [frame_status(), frame_corridors(), frame_baselines()]
with open("corridor-redesign.json", "w") as f:
    json.dump(commands, f, indent=1)
print(f"wrote corridor-redesign.json with {len(commands)} frames,",
      sum(len(c["params"]["children"]) for c in commands), "nodes total")