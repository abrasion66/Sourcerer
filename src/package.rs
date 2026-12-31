//! Generation PKGBUILD et installation makepkg.
//! La version vient de Cargo.toml, ne pas la recopier ici.
use crate::app::App;
use std::fs;

fn title_bin(bin: &str) -> String { let mut chs = bin.chars(); match chs.next() { Some(c) => c.to_uppercase().collect::<String>() + chs.as_str(), None => bin.to_string() } }
fn copy_icon(src: &std::path::Path, dst: &std::path::Path) { if let Some(par) = dst.parent() { let _ = fs::create_dir_all(par); } let _ = fs::copy(src, dst); }

impl App {
    pub fn package_desc(&self, bin: &str) -> String { self.package_field("description").unwrap_or_else(|| format!("App Rust {bin}")) }
    pub fn install_desktop_only(&mut self) { self.makepkg_last = 5; self.save_cfg();
        let bin = self.project_bin_name();
        let desc = self.package_desc(&bin);
        let title_bin = title_bin(&bin);
        let home = std::env::var_os("HOME").map(std::path::PathBuf::from).unwrap_or_else(|| std::path::PathBuf::from("."));
        let (png, svg) = (self.root_dir.join(format!("assets/{bin}.png")), self.root_dir.join(format!("assets/{bin}.svg")));
        let icon_name = if png.is_file() {
            let dst = home.join(format!(".local/share/icons/hicolor/256x256/apps/{bin}.png"));
            copy_icon(&png, &dst); bin.clone()
        } else if svg.is_file() {
            let dst = home.join(format!(".local/share/icons/hicolor/scalable/apps/{bin}.svg"));
            copy_icon(&svg, &dst); bin.clone()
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
StartupWMClass={bin}
Categories=Development;Utility;
");
        match fs::write(apps.join(format!("{bin}.desktop")), content) {
            Ok(()) => { let _ = std::process::Command::new("update-desktop-database").arg(&apps).status(); self.status_message = format!("✓ {bin}.desktop installé (~/.local/share/applications)"); }
            Err(e) => { self.status_message = format!("✗ Erreur .desktop : {e}"); }
        }
    }
    pub fn open_makepkg_modal(&mut self) { self.close_all_modals(); self.makepkg_modal = Some(self.makepkg_last.min(5)); }
    pub fn run_makepkg_install(&mut self, profile: usize) { self.makepkg_last = profile.min(5); self.save_cfg();
        let bin = self.project_bin_name();
        let ver = self.package_field("version").map(|v| v.replace(char::from(45), "_")).unwrap_or_else(|| "0.1.0".into());
        let desc = self.package_desc(&bin);
        let (lbl, c_f, r_f, x_f, r_x) = match profile {
                1 => ("v3",
                "-march=x86-64-v3 -mtune=generic -O2",
                "x86-64-v3",
                "",
            ""),
                2 => ("native",
                "-march=native -O2",
                "native",
                "",
            ""),
                3 => ("SUPER",
                "-march=native -O3",
                "native",
                " --config profile.release.lto=true --config profile.release.codegen-units=1 --config profile.release.strip=true",
            ""),
                4 => ("BOLT",
                "-march=native -O3",
                "native",
                " --config profile.release.lto=true --config profile.release.codegen-units=1 --config profile.release.strip=false",
            " -C link-arg=-Wl,--emit-relocs"),
                _ => ("generic",
                "-march=x86-64 -mtune=generic -O2",
                "x86-64",
                "",
            "")
        };
        let rdir = self.root_dir.display().to_string().replace('"', r#"\""#);
        let sdesc = format!("{} [{lbl}]", desc.replace('"', r#"\""#));
        let base = crate::clipboard::ram_dir().join(format!("makepkg_{bin}")).display().to_string();
        let tgt = crate::clipboard::target_dir(&bin).display().to_string();
        let bolt = if profile == 4 { format!("  llvm-bolt {tgt}/release/{bin} -o {tgt}/release/{bin}.bolt -split-functions -split-all-cold -split-eh -dyno-stats\n") } else { String::new() };
        let bin_src = if profile == 4 { format!("{tgt}/release/{bin}.bolt") } else { format!("{tgt}/release/{bin}") };
        let title_bin = title_bin(&bin);
        let (has_png, has_svg) = (self.root_dir.join(format!("assets/{bin}.png")).is_file(), self.root_dir.join(format!("assets/{bin}.svg")).is_file());
        let icon_name = if has_png || has_svg { bin.clone() } else { "utilities-terminal".to_string() };
        let icon_inst = if has_png { format!("  install -Dm644 \"{rdir}/assets/{bin}.png\" \"$pkgdir/usr/share/icons/hicolor/256x256/apps/{bin}.png\"
") }
            else if has_svg { format!("  install -Dm644 \"{rdir}/assets/{bin}.svg\" \"$pkgdir/usr/share/icons/hicolor/scalable/apps/{bin}.svg\"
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
  export CFLAGS=\"{c_f} -pipe -fno-plt\"
  export CXXFLAGS=\"$CFLAGS\"
  export RUSTFLAGS=\"-C target-cpu={r_f}{r_x}\"
  export CARGO_TARGET_DIR=\"{tgt}\"
  cd \"{rdir}\"
  cargo build --release --locked{x_f}
}}
package() {{
{bolt}  install -Dm755 \"{bin_src}\" \"$pkgdir/usr/bin/{bin}\"
{icon_inst}  install -dm755 \"$pkgdir/usr/share/applications\"
  printf '%s\n' \"[Desktop Entry]\" \"Version=1.0\" \"Type=Application\" \"Name={title_bin}\" \"Comment={sdesc}\" \"Exec={bin}\" \"Icon={icon_name}\" \"Terminal=false\" \"StartupWMClass={bin}\" \"Categories=Development;Utility;\" > \"$pkgdir/usr/share/applications/{bin}.desktop\"
}}
");
        let shm_pkg = format!("{base}/PKGBUILD");
        let _ = fs::create_dir_all(&base);
        if let Err(err) = fs::write(&shm_pkg, pkgb) { self.status_message = format!("✗ RAM PKGBUILD : {err}"); return; }
        let cmd = format!(concat!(
            "mkdir -p {base}/build {base}/pkg {base}/src {base}/log {tgt}; ",
            "cd {base}; ",
            "env BUILDDIR={base}/build PKGDEST={base}/pkg SRCDEST={base}/src LOGDEST={base}/log makepkg -f --noconfirm; ",
            "set st $status; ",
            "if test $st -eq 0; ",
            "pkexec pacman -U --noconfirm {base}/pkg/*.pkg.tar*; ",
            "set st $status; ",
            "update-desktop-database -q ~/.local/share/applications /usr/share/applications 2>/dev/null; ",
            "end; ",
            "rm -rf {base}; ",
            "test $st -eq 0",
        ), base = base, tgt = tgt);
        self.cargo_cleanup = Some(std::path::PathBuf::from(&base)); self.launch_custom_cargo(cmd);
    }
}
