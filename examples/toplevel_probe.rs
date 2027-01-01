use std::collections::HashMap;
use wayland_client::{globals::{registry_queue_init, GlobalListContents}, protocol::wl_registry::WlRegistry, Connection, Dispatch, Proxy, QueueHandle};
use wayland_protocols_wlr::foreign_toplevel::v1::client::{zwlr_foreign_toplevel_handle_v1::{Event as HEvent, ZwlrForeignToplevelHandleV1}, zwlr_foreign_toplevel_manager_v1::{Event as MEvent, ZwlrForeignToplevelManagerV1}};
#[derive(Default)]
struct S { apps: HashMap<u32, (String, bool)> }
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
            HEvent::AppId { app_id } => { println!("APPID {id}: {app_id}"); s.apps.entry(id).or_default().0 = app_id; }
            HEvent::State { state } => {
                println!("STATE {id}: {:?}", state); let active = state.chunks_exact(4).any(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]) == 2);
                s.apps.entry(id).or_default().1 = active;
                if active { println!("ACTIF: {}", s.apps.get(&id).map(|a| a.0.as_str()).unwrap_or("?")); }
            }
            HEvent::Closed => { s.apps.remove(&id); }
            _ => {}
        }
    }
}
fn main() {
    let conn = Connection::connect_to_env().expect("wayland");
    let (globals, mut queue) = registry_queue_init::<S>(&conn).expect("registry");
    let qh = queue.handle();
    let _mgr: ZwlrForeignToplevelManagerV1 = globals.bind(&qh, 3..=3, ()).expect("manager"); println!("manager lie");
    let mut s = S::default(); queue.roundtrip(&mut s).expect("roundtrip"); println!("roundtrip ok, {} fenetres", s.apps.len());
    loop { queue.blocking_dispatch(&mut s).expect("dispatch"); }
}
