use std::io::{BufRead, BufReader};
use std::process::{Command, Stdio};
use std::sync::mpsc::Sender;
const SCRIPT: &str = r#"import gi, time, sys
gi.require_version("Atspi","2.0")
from gi.repository import Atspi
last = None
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
    if found != last:
        last = found; print("1" if found else "0", flush=True)
    time.sleep(0.3)
"#;
pub fn spawn(tx: Sender<bool>) {
    std::thread::spawn(move || {
        let Ok(mut child) = Command::new("python3").args(["-c", SCRIPT]).stdout(Stdio::piped()).stderr(Stdio::null()).spawn() else { return };
        let Some(out) = child.stdout.take() else { return };
        for line in BufReader::new(out).lines() {
            let Ok(l) = line else { break };
            let _ = tx.send(l.trim() == "1");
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
