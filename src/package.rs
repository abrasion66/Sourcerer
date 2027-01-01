//! Generation PKGBUILD et installation makepkg.
//! La version vient de Cargo.toml, ne pas la recopier ici.
use crate::app::App;
use std::fs;

pub type BuildVariant = (String, String, String, String, String);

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
    pub fn parse_build_md(&mut self) {
        self.build_variants.clear();
        let Some(txt) = ["build.md", "BUILD.md", "Build.md"].iter().find_map(|n| fs::read_to_string(self.root_dir.join(n)).ok()) else {
            if self.root_dir.join("PKGBUILD").is_file() {
                self.build_variants.push((
                    "Build du projet".into(), "makepkg -f".into(),
                    "PKGBUILD".into(), String::new(), String::new(),
                ));
            }
            return;
        };
        let mut cur: Option<(String, Vec<String>, String, String, String)> = None;
        let push_cur = |cur: &mut Option<(String, Vec<String>, String, String, String)>,
                        out: &mut Vec<BuildVariant>| {
            if let Some((n, cmds, d, w, deps)) = cur.take() {
                if !cmds.is_empty() {
                    out.push((n, cmds.join(";\n"), d, w, deps));
                }
            }
        };
        for line in txt.lines() {
            let l = line.trim();
            if let Some(name) = l.strip_prefix("## ") {
                push_cur(&mut cur, &mut self.build_variants);
                cur = Some((name.trim().to_string(), Vec::new(),
                    String::new(), String::new(), String::new()));
            } else if let Some((_, cmds, desc, wf, deps)) = &mut cur {
                if let Some(d) = l.strip_prefix("> ") {
                    *desc = d.trim().to_string();
                } else if let Some(w) = l.strip_prefix("workflow:") {
                    *wf = w.trim().to_string();
                } else if let Some(d) = l.strip_prefix("deps:") {
                    *deps = d.trim().to_string();
                } else if !l.is_empty() && !l.starts_with("```")
                    && !l.starts_with("#") {
                    cmds.push(l.to_string());
                }
            }
        }
        push_cur(&mut cur, &mut self.build_variants);
    }
    pub fn open_makepkg_modal(&mut self) {
        self.parse_build_md();
        let exists = self.root_dir
            .join(".github/workflows/release.yml").is_file();
        let builds: Vec<String> = self.build_variants.iter()
            .filter(|(_, _, _, wf, _)| wf == "release.yml")
            .map(|(n, _, _, _, _)| n.clone()).collect();
        let label = if exists {
            if builds.is_empty() { "release.yml".to_string() }
            else { format!("release.yml — {}", builds.join(", ")) }
        } else {
            "Créer le workflow de base (release.yml)".to_string()
        };
        self.workflow_entry = Some((label, exists));
        self.close_all_modals();
        self.makepkg_modal = Some(
            self.makepkg_last.min(6 + self.build_variants.len()));
    }
    pub fn auto_builds(&self) -> Vec<BuildVariant> {
        let bin = self.project_bin_name();
        let mk = |name: &str, flags: &str, extra: &str, desc: &str, deps: &str| (name.to_string(), format!("env RUSTFLAGS='{flags}' cargo build --release --locked{extra}; mkdir -p dist; cp target/release/{bin} dist/{bin}-{name}"), desc.to_string(), "release.yml".to_string(), deps.to_string());
        vec![
            mk("generic", "-C target-cpu=x86-64", "", "Paquet générique x86-64, tourne partout", ""),
            mk("v3", "-C target-cpu=x86-64-v3", "", "x86-64-v3 AVX2, CPU récents", ""),
            mk("native", "-C target-cpu=native", "", "Optimisé pour le CPU du runner GitHub, pas le tien", ""),
            mk("super", "-C target-cpu=native", " --config profile.release.lto=true --config profile.release.codegen-units=1 --config profile.release.strip=true", "Natif + LTO + strip, build lent", ""),
            ("bolt".to_string(), format!(concat!(
                "env RUSTFLAGS='-C target-cpu=native ",
                "-C link-arg=-Wl,--emit-relocs' cargo build ",
                "--release --locked ",
                "--config profile.release.lto=true ",
                "--config profile.release.codegen-units=1; ",
                "mkdir -p dist; ",
                "llvm-bolt target/release/{bin} -o dist/{bin}-bolt ",
                "-split-functions -split-all-cold -split-eh -dyno-stats"),
                bin = bin),
                "SUPER + réordonnancement BOLT du binaire".to_string(),
                "release.yml".to_string(), "llvm-bolt".to_string()),
        ]
    }
    pub fn workflow_builds(&self) -> Vec<BuildVariant> { let mut v = self.auto_builds(); v.extend(self.build_variants.iter().cloned()); v }
        pub fn wf_lists(&self) -> (Vec<BuildVariant>, Vec<BuildVariant>) { let all = self.workflow_builds(); (all.iter().filter(|(n, _, _, _, _)| !self.wf_checked.contains(n)).cloned().collect(), all.iter().filter(|(n, _, _, _, _)| self.wf_checked.contains(n)).cloned().collect()) }
pub fn workflow_yaml(&self) -> String {
        let all = self.workflow_builds(); let sel: Vec<_> = all.iter().filter(|(n, _, _, _, _)| self.wf_checked.contains(n)).cloned().collect();
        let mut deps: Vec<String> = Vec::new();
        for (_, _, _, _, d) in &sel { for w in d.split_whitespace() { if !deps.iter().any(|x| x == w) { deps.push(w.to_string()); } } }
        if sel.is_empty() { if let Some(d) = self.build_variants.iter().map(|(_, _, _, _, d)| d.clone()).find(|d| !d.is_empty()) { deps = d.split_whitespace().map(|w| w.to_string()).collect(); } }
        let mut steps = String::new();
        if sel.is_empty() { steps.push_str("      - name: Build release artifacts
        run: |
          chmod +x ./release
          su - builder -c 'cd $GITHUB_WORKSPACE && ./release'
"); }
        for (n, cmd, _, _, _) in &sel { steps.push_str(&format!("      - name: Build {n}
        run: |
")); for part in cmd.split(|c: char| c == char::from(59) || c == char::from(10)).map(str::trim).filter(|part| !part.is_empty()) { steps.push_str(&format!("          {}
", part.trim())); } }

        let bin = self.project_bin_name();
        if self.wf_formats.contains("zip") && !deps.iter().any(|x| x == "zip") { deps.push("zip".to_string()); }
        let mut pack = String::new();
        for (n, _, _, _, _) in &sel {
            let suffix = n.as_str();
            let file = format!("{bin}-{suffix}");
            if self.wf_formats.contains("zip") { pack.push_str(&format!(concat!("      - name: Package {n} zip
",
                "        run: |
",
                "          mkdir -p dist/pkg-{suffix}
",
                "          cp dist/{file} dist/pkg-{suffix}/{bin}
",
                "          cp README.md dist/pkg-{suffix}/ 2>/dev/null || true
",
                "          cd dist/pkg-{suffix} && 7z a -tzip ../{file}.zip . && cd ../..
",
                "          rm -rf dist/pkg-{suffix}
",
                ""), n = n, suffix = suffix,
                file = file, bin = bin)); }
            if self.wf_formats.contains("tar") { pack.push_str(&format!(concat!("      - name: Package {n} tar
",
                "        run: |
",
                "          mkdir -p dist/pkg-{suffix}
",
                "          cp dist/{file} dist/pkg-{suffix}/{bin}
",
                "          cp README.md dist/pkg-{suffix}/ 2>/dev/null || true
",
                "          tar --zstd -cf dist/{file}.tar.zst -C dist/pkg-{suffix} .
",
                "          rm -rf dist/pkg-{suffix}
",
                ""), n = n, suffix = suffix,
                file = file, bin = bin)); }
            if self.wf_formats.contains("arch") { let pkgname = if sel.len() == 1 { bin.clone() } else { file.clone() }; pack.push_str(&format!(concat!("      - name: Package {n} arch
",
                "        run: |
",
                "          VERSION=$(echo \"$GITHUB_REF_NAME\" | sed 's/^v//')
",
                "          case \"$VERSION\" in *[!0-9.]*) VERSION=0.0.0;; esac
",
                "          printf '%s\\n' \"pkgname={pkgname}\" \"pkgver=$VERSION\" \"pkgrel=1\" \"pkgdesc={bin}\" \"arch=('x86_64')\" \"license=('unknown')\" \"options=('!strip')\" 'package() {{ install -Dm755 \"$startdir/dist/{file}\" \"$pkgdir/usr/bin/{bin}\"; }}' > PKGBUILD
",
                "          chown builder:builder PKGBUILD
",
                "          su - builder -c \"cd $GITHUB_WORKSPACE && makepkg -f --noconfirm\"
",
                "          cp -f *.pkg.tar.* dist/
",
                ""), n = n, pkgname = pkgname,
                bin = bin, file = file)); }
        }
        steps.push_str(&pack);
        let fmts: Vec<&str> = ["zip", "tar", "arch"].into_iter().filter(|f| self.wf_formats.contains(*f)).collect();
        let names: Vec<&str> = sel.iter().map(|(n, _, _, _, _)| n.as_str()).collect();
        let yml = format!("name: Release
# sourcerer-variants: {}
# sourcerer-formats: {}

on:
  release:
    types: [published]
  workflow_dispatch:

permissions:
  contents: write

jobs:
  build:
    runs-on: ubuntu-latest
    container:
      image: archlinux:latest
    steps:
      - name: Install build dependencies
        run: pacman -Syu --noconfirm --needed base-devel git rust {}
      - uses: actions/checkout@v4
      - name: Prepare builder
        run: |
          useradd -m builder
          chown -R builder:builder $GITHUB_WORKSPACE
{}      - name: Collect artifacts
        run: |
          mkdir -p dist
          cp -f *.pkg.tar.* dist/ 2>/dev/null || true
      - uses: actions/upload-artifact@v4
        with:
          name: release-artifacts
          path: dist/*
          if-no-files-found: error
  release:
    needs: build
    if: startsWith(github.ref, 'refs/tags/')
    runs-on: ubuntu-latest
    steps:
      - uses: actions/download-artifact@v4
        with:
          name: release-artifacts
          path: dist
      - uses: softprops/action-gh-release@v2
        with:
          generate_release_notes: true
          files: dist/*
", names.join(","), fmts.join(","), deps.join(" "), steps);
        yml
    }
    pub fn apply_workflow(&mut self) { self.parse_build_md(); let yml = self.workflow_yaml(); let dir = self.root_dir.join(".github/workflows"); let _ = fs::create_dir_all(&dir);
        match fs::write(dir.join("release.yml"), yml) {
            Ok(()) => {
            self.refresh_wf_configured();
            self.status_message = format!("Workflow appliqué : {} variante(s)", self.wf_checked.len());
            let _ = std::process::Command::new("git").arg("-C").arg(&self.root_dir).args(["add", ".github/workflows/release.yml"]).status();
            let committed = std::process::Command::new("git").arg("-C").arg(&self.root_dir).args(["commit", "-m", "workflow: update release.yml", "--", ".github/workflows/release.yml"]).status().map(|s| s.success()).unwrap_or(false);
            if committed {
            self.status_message = format!("✓ Workflow commité localement : {} variante(s), Push pour envoyer", self.wf_checked.len());
            } else {
            self.status_message = "⚠ Workflow appliqué, aucun commit créé".into();
            } self.rebuild_tree();
            } Err(e) => self.status_message = format!("Erreur workflow : {e}") }
    }
    pub fn run_workflow(&mut self) {
        if self.root_dir.join(".github/workflows/release.yml")
            .is_file() {
            self.status_message = "Workflow GitHub : release.yml".into();
            self.launch_custom_cargo(
                "gh workflow run release.yml".into());
        } else {
            self.status_message =
                "Aucun release.yml : Entrée pour le créer".into();
        }
    }
    pub fn save_workflow_if_changed(&mut self) {
        let content = fs::read_to_string(self.root_dir.join(".github/workflows/release.yml")).unwrap_or_default();
        let marker: Option<std::collections::HashSet<String>> = content.lines().find_map(|l| l.trim().strip_prefix("# sourcerer-variants:")).map(|v| v.split(',').map(|x| x.trim().to_string()).filter(|x| !x.is_empty()).collect());
        let fmt_marker: Option<std::collections::HashSet<String>> = content.lines().find_map(|l| l.trim().strip_prefix("# sourcerer-formats:")).map(|v| v.split(',').map(|x| x.trim().to_string()).filter(|x| !x.is_empty()).collect());
        let changed = (match &marker {
        Some(m) => *m != self.wf_checked, None => !self.wf_checked.is_empty() }) || (match &fmt_marker {
        Some(m) => *m != self.wf_formats, None => !self.wf_formats.is_empty() });
        if changed {
        self.apply_workflow();
        } }
    pub fn run_makepkg_install(&mut self, profile: usize) {
        self.makepkg_last = profile;
        self.save_cfg();
        if profile == 6 + self.build_variants.len() {
            match &self.workflow_entry {
                Some((_, true)) => self.run_workflow(),
                _ => {
                    if self.wf_checked.is_empty() {
                        self.wf_checked = self.build_variants.iter()
                            .filter(|(_, _, _, wf, _)| wf == "release.yml")
                            .map(|(n, _, _, _, _)| n.clone())
                            .collect();
                    }
                    self.apply_workflow();
                }
            }
            return;
        }
        if profile >= 6 { if let Some((name, cmd, _, _, _)) = self.build_variants.get(profile - 6).cloned() { self.status_message = format!("Build du projet : {name}"); self.launch_custom_cargo(cmd); } return; }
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
        let esc = |s: &str| s.replace(char::from(92), "\\\\").replace('$', "\\$").replace(char::from(96), "\\`").replace('"', r#"\""#);
        let rdir = esc(&self.root_dir.display().to_string());
        let sdesc = format!("{} [{lbl}]", esc(&desc));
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
        let dep_line = |key: &str| { let v = self.package_list(key); if v.is_empty() { String::new() } else { format!("{}=({})\n", key, v.iter().map(|d| format!("'{}'", d)).collect::<Vec<_>>().join(" ")) } };
        let depends_line = dep_line("depends") + &dep_line("optdepends");
        let pkgb = format!("pkgname={bin}
pkgver={ver}
pkgrel=1
pkgdesc=\"{sdesc}\"
arch=('x86_64' 'aarch64')
license=('MIT')
makedepends=('cargo')
{depends_line}build() {{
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
  printf '%s\\n' \"[Desktop Entry]\" \"Version=1.0\" \"Type=Application\" \"Name={title_bin}\" \"Comment={sdesc}\" \"Exec={bin}\" \"Icon={icon_name}\" \"Terminal=false\" \"StartupWMClass={bin}\" \"Categories=Development;Utility;\" > \"$pkgdir/usr/share/applications/{bin}.desktop\"
}}
");
        let shm_pkg = format!("{base}/PKGBUILD");
        let _ = fs::create_dir_all(&base);
        if let Err(err) = fs::write(&shm_pkg, pkgb) { self.status_message = format!("✗ RAM PKGBUILD : {err}"); return; }
        let cmd = format!(concat!(
            "rm -rf {base}/pkg; mkdir -p {base}/build {base}/pkg {base}/src {base}/log {tgt}; ",
            "cd {base}; ",
            "env BUILDDIR={base}/build PKGDEST={base}/pkg SRCDEST={base}/src LOGDEST={base}/log makepkg -f --noconfirm; ",
            "st=$?; ",
            "if test $st -eq 0; then ",
            "pkexec pacman -U --noconfirm {base}/pkg/*.pkg.tar*; ",
            "st=$?; ",
            "update-desktop-database -q ~/.local/share/applications /usr/share/applications 2>/dev/null; ",
            "fi; ",
            "rm -rf {base}; ",
            "test $st -eq 0",
        ), base = base, tgt = tgt);
        self.cargo_cleanup = Some(std::path::PathBuf::from(&base)); self.launch_custom_cargo(cmd);
    }
}
