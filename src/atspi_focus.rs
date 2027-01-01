use std::io::{BufRead, BufReader};
use std::process::{Command, Stdio};
use std::sync::mpsc::Sender;
const SCRIPT: &str = r#"import gi, time, sys
gi.require_version("Atspi","2.0")
from gi.repository import Atspi
last = None
last_cnt = -1
while True:
    found = False
    try:
        d = Atspi.get_desktop(0)
        for i in range(d.get_child_count()):
            app = d.get_child_at_index(i)
            if not app or app.get_name() == "Sourcerer": continue
            stack = [(app, 0)]
            while stack:
                n, depth = stack.pop()
                if depth > 25: continue
                try:
                    if n.get_role_name() == "entry" and n.get_state_set().contains(Atspi.StateType.FOCUSED):
                        p = n.get_parent(); web = False
                        while p is not None:
                            if p.get_role_name() in ("landmark", "document web", "document frame"): web = True; break
                            p = p.get_parent()
                        if web: found = True
                except Exception: pass
                try:
                    for j in range(n.get_child_count()): stack.append((n.get_child_at_index(j), depth+1))
                except Exception: pass
    except Exception: pass
    cnt = 0
    try:
        d = Atspi.get_desktop(0)
        for i in range(d.get_child_count()):
            app = d.get_child_at_index(i)
            if not app or app.get_name() != "Floorp": continue
            stack = [(app, 0)]
            while stack:
                n, depth = stack.pop()
                if depth > 30: continue
                try:
                    if n.get_role_name() == "button" and (n.get_name() or "") == "Copier la réponse": cnt += 1
                except Exception: pass
                try:
                    for j in range(n.get_child_count()): stack.append((n.get_child_at_index(j), depth+1))
                except Exception: pass
    except Exception: pass
    if cnt != last_cnt:
        last_cnt = cnt; print("C" + str(cnt), flush=True)
    if found != last:
        last = found; print("1" if found else "0", flush=True)
    time.sleep(0.3)
"#;
pub fn spawn(tx: Sender<String>) {
    std::thread::spawn(move || {
        let Ok(mut child) = Command::new("python3").args(["-c", SCRIPT]).stdout(Stdio::piped()).stderr(Stdio::null()).spawn() else { return };
        let Some(out) = child.stdout.take() else { return };
        for line in BufReader::new(out).lines() {
            let Ok(l) = line else { break };
            let _ = tx.send(l.trim().to_string());
        }
    });
}

const GRAB: &str = r#"import gi
gi.require_version("Atspi","2.0")
from gi.repository import Atspi
d = Atspi.get_desktop(0)
for i in range(d.get_child_count()):
    app = d.get_child_at_index(i)
    if not app or app.get_name() != "Floorp": continue
    stack = [(app, 0)]
    while stack:
        n, depth = stack.pop()
        if depth > 30: continue
        try:
            if n.get_role_name() == "entry":
                p = n.get_parent(); web = False
                while p is not None:
                    if p.get_role_name() in ("landmark", "document web", "document frame"): web = True; break
                    p = p.get_parent()
                if web:
                    n.get_component_iface().grab_focus(); raise SystemExit
        except SystemExit: raise
        except Exception: pass
        try:
            for j in range(n.get_child_count()): stack.append((n.get_child_at_index(j), depth+1))
        except Exception: pass
"#;
pub fn grab_input() {
    std::thread::spawn(|| { let _ = Command::new("python3").args(["-c", GRAB]).stdout(Stdio::null()).stderr(Stdio::null()).status(); });
}

const CLICK: &str = r#"import gi, time
gi.require_version("Atspi","2.0")
from gi.repository import Atspi
from evdev import UInput, AbsInfo, ecodes as e
time.sleep(1.0)
def search():
    d = Atspi.get_desktop(0); btns = []; entry = None
    for i in range(d.get_child_count()):
        app = d.get_child_at_index(i)
        if not app or app.get_name() != "Floorp": continue
        stack = [(app, 0)]
        while stack:
            n, depth = stack.pop()
            if depth > 30: continue
            try:
                if n.get_role_name() == "entry": entry = n
                if n.get_role_name() == "button" and (n.get_name() or "") == "Copier la réponse":
                    art = ""; ay = -9999; par = n.get_parent()
                    while par is not None:
                        if par.get_role_name() == "article":
                            art = par.get_name() or ""
                            ay = par.get_component_iface().get_extents(Atspi.CoordType.SCREEN).y
                            break
                        par = par.get_parent()
                    r = n.get_component_iface().get_extents(Atspi.CoordType.SCREEN)
                    if art.startswith("Réponse") and r.x > 600 and 150 <= r.y < 1000: btns.append((ay, r.y, r.x + r.width//2 - 8, r.y + r.height//2 - 8))
            except Exception: pass
            try:
                for j in range(n.get_child_count()): stack.append((n.get_child_at_index(j), depth+1))
            except Exception: pass
    if not btns: return [], entry
    latest = max(b[0] for b in btns)
    targets = sorted([b for b in btns if b[0] == latest], key=lambda b: b[1])
    return targets, entry
targets, entry = search()
if not targets and entry is not None:
    try: entry.get_component_iface().grab_focus()
    except Exception: pass
    kb = UInput({e.EV_KEY: [e.KEY_END]}, name="Sourcerer Clavier")
    time.sleep(0.5)
    kb.write(e.EV_KEY, e.KEY_END, 1); kb.syn(); time.sleep(0.1)
    kb.write(e.EV_KEY, e.KEY_END, 0); kb.syn(); kb.close()
    time.sleep(1.0)
    targets, entry = search()
cap = {e.EV_KEY: [e.BTN_LEFT], e.EV_ABS: [(e.ABS_X, AbsInfo(0, 0, 1920, 0, 0, 0)), (e.ABS_Y, AbsInfo(0, 0, 1080, 0, 0, 0))]}
ui = UInput(cap, name="Sourcerer Pointeur")
time.sleep(0.5)
for idx in range(len(targets)):
    targets, entry = search()
    if idx >= len(targets): break
    ay, y, cx, cy = targets[idx]
    ui.write(e.EV_ABS, e.ABS_X, cx); ui.write(e.EV_ABS, e.ABS_Y, cy); ui.syn()
    time.sleep(0.6)
    ui.write(e.EV_KEY, e.BTN_LEFT, 1); ui.syn(); time.sleep(0.12)
    ui.write(e.EV_KEY, e.BTN_LEFT, 0); ui.syn()
    time.sleep(4.0)
ui.close()
"#;
pub fn click_copy() {
    std::thread::spawn(|| { let _ = Command::new("python3").args(["-c", CLICK]).stdout(Stdio::null()).stderr(Stdio::null()).status(); });
}
