use crate::app::App;
use std::fs;

impl App {
    pub fn install_desktop_only(&mut self) {
        let bin = self.project_bin_name();
        let toml = fs::read_to_string(self.root_dir.join("Cargo.toml")).unwrap_or_default();
        let (mut desc, mut in_pkg) = (format!("App Rust {bin}"), false);
        for l in toml.lines() {
            let tr = l.trim();
            if tr.starts_with('[') { in_pkg = tr == "[package]"; continue; }
            if in_pkg { if let Some(d) = tr.strip_prefix("description").and_then(|r| r.trim().strip_prefix('=')) { let c = d.trim().trim_matches('"'); if !c.is_empty() { desc = c.to_string(); } } }
        }
        let mut chs = bin.chars();
        let title_bin = match chs.next() { Some(c) => c.to_uppercase().collect::<String>() + chs.as_str(), None => bin.clone() };
        let home = std::env::var_os("HOME").map(std::path::PathBuf::from).unwrap_or_else(|| std::path::PathBuf::from("."));
        let (png, svg) = (self.root_dir.join(format!("{bin}.png")), self.root_dir.join(format!("{bin}.svg")));
        let icon_name = if png.is_file() {
            let dst = home.join(format!(".local/share/icons/hicolor/256x256/apps/{bin}.png"));
            if let Some(par) = dst.parent() { let _ = fs::create_dir_all(par); }
            let _ = fs::copy(&png, &dst); bin.clone()
        } else if svg.is_file() {
            let dst = home.join(format!(".local/share/icons/hicolor/scalable/apps/{bin}.svg"));
            if let Some(par) = dst.parent() { let _ = fs::create_dir_all(par); }
            let _ = fs::copy(&svg, &dst); bin.clone()
        } else { "utilities-terminal".into() };
        let apps = home.join(".local/share/applications");
        let _ = fs::create_dir_all(&apps);
        let content = format!("[Desktop Entry]
Type=Application
Name={title_bin}
Comment={desc}
Exec={bin}
Icon={icon_name}
Terminal=false
Categories=Development;Utility;
");
        match fs::write(apps.join(format!("{bin}.desktop")), content) {
            Ok(()) => { let _ = std::process::Command::new("update-desktop-database").arg(&apps).status(); self.status_message = format!("✓ {bin}.desktop installé (~/.local/share/applications)"); }
            Err(e) => { self.status_message = format!("✗ Erreur .desktop : {e}"); }
        }
    }
    pub fn open_makepkg_modal(&mut self) { self.close_all_modals(); self.makepkg_modal = Some(0); }
    pub fn run_makepkg_install(&mut self, profile: usize) {
        let bin = self.project_bin_name();
        let toml = fs::read_to_string(self.root_dir.join("Cargo.toml")).unwrap_or_default();
        let (mut ver, mut desc, mut in_pkg) = (String::from("0.1.0"), format!("App Rust {bin}"), false);
        for l in toml.lines() {
            let tr = l.trim();
            if tr.starts_with('[') { in_pkg = tr == "[package]"; continue; }
            if in_pkg {
                if let Some(v) = tr.strip_prefix("version").and_then(|r| r.trim().strip_prefix('=')) { let c = v.trim().trim_matches('"'); if !c.is_empty() { ver = c.replace('-', "_"); } }
                if let Some(d) = tr.strip_prefix("description").and_then(|r| r.trim().strip_prefix('=')) { let c = d.trim().trim_matches('"'); if !c.is_empty() { desc = c.to_string(); } }
            }
        }
        let (lbl, c_f, r_f) = match profile { 1 => ("v3", "-march=x86-64-v3 -mtune=generic", "x86-64-v3"), 2 => ("native", "-march=native", "native"), _ => ("generic", "-march=x86-64 -mtune=generic", "x86-64") };
        let rdir = self.root_dir.display().to_string().replace('"', r#"\""#);
        let sdesc = format!("{} [{lbl}]", desc.replace('"', r#"\""#));
        let base = crate::clipboard::ram_dir().join(format!("makepkg_{bin}")).display().to_string();
        let tgt = format!("{base}/target");
        let mut chs = bin.chars();
        let title_bin = match chs.next() { Some(c) => c.to_uppercase().collect::<String>() + chs.as_str(), None => bin.clone() };
        let (has_png, has_svg) = (self.root_dir.join(format!("{bin}.png")).is_file(), self.root_dir.join(format!("{bin}.svg")).is_file());
        let icon_name = if has_png || has_svg { bin.clone() } else { "utilities-terminal".to_string() };
        let icon_inst = if has_png { format!("  install -Dm644 \"{rdir}/{bin}.png\" \"$pkgdir/usr/share/icons/hicolor/256x256/apps/{bin}.png\"
") }
            else if has_svg { format!("  install -Dm644 \"{rdir}/{bin}.svg\" \"$pkgdir/usr/share/icons/hicolor/scalable/apps/{bin}.svg\"
") }
            else { String::new() };
        let pkgb = format!("pkgname={bin}
pkgver={ver}
pkgrel=1
pkgdesc=\"{sdesc}\"
arch=('x86_64' 'aarch64')
license=('MIT')
makedepends=('cargo')
build() {{
  export CFLAGS=\"{c_f} -O2 -pipe -fno-plt\"
  export CXXFLAGS=\"$CFLAGS\"
  export RUSTFLAGS=\"-C target-cpu={r_f}\"
  export CARGO_TARGET_DIR=\"{tgt}\"
  cd \"{rdir}\"
  cargo build --release --locked
}}
package() {{
  install -Dm755 \"{tgt}/release/{bin}\" \"$pkgdir/usr/bin/{bin}\"
{icon_inst}  install -dm755 \"$pkgdir/usr/share/applications\"
  printf '%s\n' \"[Desktop Entry]\" \"Version=1.0\" \"Type=Application\" \"Name={title_bin}\" \"Comment={sdesc}\" \"Exec={bin}\" \"Icon={icon_name}\" \"Terminal=false\" \"Categories=Development;Utility;\" > \"$pkgdir/usr/share/applications/{bin}.desktop\"
}}
");
        let shm_pkg = format!("{base}/PKGBUILD");
        let _ = fs::create_dir_all(&base);
        if let Err(err) = fs::write(&shm_pkg, pkgb) { self.status_message = format!("✗ RAM PKGBUILD : {err}"); return; }
        let cmd = format!("mkdir -p {base}/build {base}/pkg {base}/src {base}/log {tgt}; cd {base}; env BUILDDIR={base}/build PKGDEST={base}/pkg SRCDEST={base}/src LOGDEST={base}/log makepkg -f --noconfirm; set st $status; if test $st -eq 0; pkexec pacman -U --noconfirm {base}/pkg/*.pkg.tar*; set st $status; update-desktop-database -q ~/.local/share/applications /usr/share/applications 2>/dev/null; end; rm -rf {base}; test $st -eq 0");
        self.launch_custom_cargo(cmd);
    }
}
