use std::collections::HashMap;
use std::sync::mpsc::Sender;
use wayland_client::{globals::{registry_queue_init, GlobalListContents}, protocol::wl_registry::WlRegistry, Connection, Dispatch, Proxy, QueueHandle};
use wayland_protocols_wlr::foreign_toplevel::v1::client::{zwlr_foreign_toplevel_handle_v1::{Event as HEvent, ZwlrForeignToplevelHandleV1}, zwlr_foreign_toplevel_manager_v1::{Event as MEvent, ZwlrForeignToplevelManagerV1}};
struct S { apps: HashMap<u32, (String, bool)>, tx: Sender<String> }
impl Dispatch<WlRegistry, GlobalListContents> for S {
    fn event(_s: &mut Self, _r: &WlRegistry, _e: <WlRegistry as Proxy>::Event, _d: &GlobalListContents, _c: &Connection, _q: &QueueHandle<Self>) {}
}
impl Dispatch<ZwlrForeignToplevelManagerV1, ()> for S {
    fn event(s: &mut Self, _m: &ZwlrForeignToplevelManagerV1, e: MEvent, _d: &(), _c: &Connection, _q: &QueueHandle<Self>) {
        if let MEvent::Toplevel { toplevel } = e { s.apps.insert(toplevel.id().protocol_id(), (String::new(), false)); }
    }
    wayland_client::event_created_child!(S, ZwlrForeignToplevelManagerV1, [0 => (ZwlrForeignToplevelHandleV1, ())]);
}
impl Dispatch<ZwlrForeignToplevelHandleV1, ()> for S {
    fn event(s: &mut Self, h: &ZwlrForeignToplevelHandleV1, e: HEvent, _d: &(), _c: &Connection, _q: &QueueHandle<Self>) {
        let id = h.id().protocol_id();
        match e {
            HEvent::AppId { app_id } => { let e = s.apps.entry(id).or_default(); e.0 = app_id; if e.1 { let _ = s.tx.send(e.0.clone()); } }
            HEvent::State { state } => {
                let active = state.chunks_exact(4).any(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]) == 2);
                let e = s.apps.entry(id).or_default(); e.1 = active;
                if active && !e.0.is_empty() { let _ = s.tx.send(e.0.clone()); }
            }
            HEvent::Closed => { s.apps.remove(&id); }
            _ => {}
        }
    }
}
pub fn spawn(tx: Sender<String>) {
    std::thread::spawn(move || {
        let Ok(conn) = Connection::connect_to_env() else { return };
        let Ok((globals, mut queue)) = registry_queue_init::<S>(&conn) else { return };
        let qh = queue.handle();
        let Ok(_mgr) = globals.bind::<ZwlrForeignToplevelManagerV1, _, _>(&qh, 3..=3, ()) else { return };
        let mut s = S { apps: HashMap::new(), tx };
        loop { if queue.blocking_dispatch(&mut s).is_err() { break; } }
    });
}
