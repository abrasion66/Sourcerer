//! Reparation automatique des commandes et erreurs cargo.
//! Piege : ne jamais modifier une commande de lecture, les tests
//! en bas du fichier verrouillent les cas connus, les completer.
pub fn extract_cmd(detail: &str) -> String {
    let sep = "\n\nSortie :";
    for tag in ["Corrigée :", "Commande :"] {
        if let Some((_, rest)) = detail.split_once(tag) {
            let cmd = rest.split_once(sep).map(|(c, _)| c).unwrap_or(rest).trim();
            if !cmd.is_empty() { return cmd.to_string(); }
        }
    }
    String::new()
}

pub fn fix_command(cmd: &str) -> Result<(String, Vec<String>), String> {
    let mut out = cmd.to_string();
    let mut notes: Vec<String> = Vec::new();
        if out.contains("<<") && out.contains("python3") {
        let lines: Vec<&str> = out.lines().collect();
        if let Some(hi) = lines.iter().position(|l| l.contains("python3") && l.contains("<<")) {
            let delim = lines[hi].rsplit("<<").next().unwrap_or("").trim().trim_matches(|c| c == '\'' || c == '"').to_string();
            if !delim.is_empty() {
                if let Some(ei) = lines.iter().skip(hi + 1).position(|l| l.trim() == delim) {
                    let body = lines[hi + 1..hi + 1 + ei].join(&char::from(10).to_string());
                    let esc = body.replace(char::from(92), "\\\\").replace('\'', "'\\''");
                    let mut parts = vec![format!("python3 -c '{esc}'")];
                    parts.extend(lines[hi + 1 + ei + 1..].iter().map(|s| s.to_string()));
                    out = parts.join(&char::from(10).to_string());
                    notes.push("Conversion heredoc Python -> python3 -c".into());
                }
            }
        }
    }
    if out.contains("python3 -c '") && (out.contains("os.") || out.contains("sys.")) && !out.contains("import os") {
        out = out.replacen("python3 -c '", "python3 -c 'import os, sys; ", 1);
        notes.push("Ajout automatique de import os, sys".into());
    }
    if out.contains("python3 -c") && out.contains("\"\"\"") && out.contains(r#"\""#) {
        let mut res = String::with_capacity(out.len() + 16);
        for (i, seg) in out.split("\"\"\"").enumerate() {
            if i > 0 { res.push_str("\"\"\""); }
            if i % 2 == 1 { res.push_str(&seg.replace(r#"\""#, r#"\\\""#)); } else { res.push_str(seg); }
        }
        if res != out { out = res; notes.push("Échappement guillemets dans docstring Python".into()); }
    }
    if out.contains("python3 -c") && out.contains("\\u{") { out = out.replace("\\u{", "\\x"); notes.push("Échappement unicode Python (\\u{...})".into()); }
    for var in ["p", "path", "f", "file", "pc", "pm", "pk", "pe", "pa"] {
        let pat = format!("open({var}, \"w\").write(open({var}).read()");
        if out.contains(&pat) {
            let rep = format!("_t = open({var}).read(); open({var}, \"w\").write(_t");
            out = out.replace(&pat, &rep);
            notes.push(format!("Protection lecture avant écriture ({var})"));
        }
    }
    let q = char::from(34);
    let bad_nl = format!("replace(char::from(10), {q}\n{q})");
    if out.contains(&bad_nl) {
        let good_nl = format!("replace(char::from(10), {q}\\n{q})");
        out = out.replace(&bad_nl, &good_nl);
        notes.push("Échappement saut de ligne TSV (\n)".into());
    }
    if let Some(idx) = out.find("python3 -c '") {
        let start = idx + "python3 -c '".len();
        let end_rel = out[start..].match_indices('\'').map(|(i, _)| i).rfind(|&i| { let rest = &out[start + i + 1..]; rest.is_empty() || rest.starts_with(" #") || rest.starts_with(char::from(10)) || rest.starts_with(" &&") || rest.starts_with(" ;") }).or_else(|| out[start..].rfind('\''));
        let Some(end_rel) = end_rel else {
            return Err("Bloc python3 tronqué (guillemet fermant manquant)".into());
        };
        let body = &out[start..start + end_rel];
        let (mut fixed, chars, mut i) = (String::with_capacity(body.len() + 16), body.chars().collect::<Vec<_>>(), 0);
        while i < chars.len() {
            if chars[i] == char::from(92) && i + 1 < chars.len() { fixed.push(chars[i]); fixed.push(chars[i + 1]); i += 2; continue; }
            if chars[i] == '\'' && i + 3 < chars.len() && chars[i + 1] == char::from(92) && chars[i + 2] == '\'' && chars[i + 3] == '\'' { fixed.extend(&chars[i..i + 4]); i += 4; continue; }
            if chars[i] == '\'' { fixed.push('\''); fixed.push(char::from(92)); fixed.push('\''); }
            fixed.push(chars[i]); i += 1;
        }
        if fixed != body {
            out = format!("{}{}{}", &out[..start], fixed, &out[start + end_rel..]);
            notes.push("Échappement apostrophes internes dans python3 -c".into());
        }
    }
    for (a, b) in [("assert t.count(old)==1, t.count(old)", "assert t.count(old)==1 or (t.count(old)==0 and t.count(new)>=1), t.count(old)"),
        ("assert t.count(a)==1, (a,t.count(a))", "assert t.count(a)==1 or (t.count(a)==0 and t.count(b)>=1), (a,t.count(a))"),
        ("t=t.replace(old,helper+old)", "t=t if helper in t else t.replace(old,helper+old)"),
        ("t = t.replace(old, helper + old)", "t = t if helper in t else t.replace(old, helper + old)")] {
        if out.contains(a) && (a.contains("helper") || out.contains("new=") || out.contains("new =") || out.contains("(a, b) in") || out.contains("for a, b")) { out = out.replace(a, b); notes.push("Patch idempotent : déjà appliqué toléré".into()); }
    }
    Ok((out, notes))
}

fn sh_sq(s: &str) -> String { format!("'{}'", s.replace('\'', "'\\''")) }
fn py_dq(s: &str) -> String { s.replace(char::from(92), "\\\\").replace(char::from(34), "\\\"").replace(char::from(39), "\\x27") }

pub fn repair_failed_cmd(detail: &str, project_bin: &str) -> Option<(String, String)> {
    let cmd = extract_cmd(detail);
    if cmd.is_empty() { return None; }
    if detail.contains("Text file busy") {
        return Some((format!("pkill -9 -x {}; {cmd}", sh_sq(project_bin)), "Arrêt processus verrouillant le binaire".into()));
    }
    if detail.contains("FileNotFoundError") || detail.contains("No such file or directory") {
        for tok in cmd.split(|c: char| !c.is_alphanumeric() && !matches!(c, '/' | '.' | '_' | '-')) {
            if let Some((dir, _)) = tok.rsplit_once('/') {
                if !dir.is_empty() && !dir.starts_with("http") {
                    return Some((format!("mkdir -p {}; {cmd}", sh_sq(dir)), format!("Création dossier parent manquant ({dir})")));
                }
            }
        }
    }
    if let Ok((fixed, notes)) = fix_command(&cmd) {
        if fixed != cmd {
            return Some((fixed, notes.join(" | ")));
        }
    }
    None
}

pub fn repair_cargo_error(output: &str, orig_cmd: &str) -> Option<(String, String)> {
    let (mut cur_file, mut cur_line, mut cur_col, mut in_imp, q) = (None::<String>, None::<usize>, None::<usize>, false, char::from(34));
    for line in output.lines() {
        let tr = line.trim();
        if let Some(rest) = tr.strip_prefix("--> ") {
            let mut parts = rest.split(':');
            cur_file = parts.next().map(|s| s.trim().into());
            cur_line = parts.next().and_then(|s| s.trim().parse().ok());
            cur_col = parts.next().and_then(|s| s.trim().parse().ok());
            in_imp = false;
        } else if tr.starts_with("help: consider importing") {
            in_imp = true;
        } else if in_imp {
            if let Some((_, imp)) = tr.split_once("+ ") {
                let ic = imp.trim().trim_end_matches(';');
                if ic.starts_with("use ") {
                    if let Some(ref f) = cur_file {
                        let fs = py_dq(f); let cmd = format!("python3 -c 'p = {q}{fs}{q}; t = open(p).read(); u = {q}{ic};{q}; open(p, {q}w{q}).write(u + chr(10) + t if u not in t else t)' && {orig_cmd}");
                        return Some((cmd, format!("Ajout de `{ic};` dans {f}")));
                    }
                }
            }
            if tr.is_empty() || tr.starts_with("error") { in_imp = false; }
        } else if tr.starts_with("help: consider annotating") && tr.contains("#[derive(") {
            if let (Some(ref f), Some(ln), Some(d_start)) = (&cur_file, cur_line, tr.find("#[derive(")) {
                let drv = tr[d_start..].trim().trim_end_matches('.');
                let idx = ln.saturating_sub(1);
                let fs = py_dq(f); let cmd = format!("python3 -c 'p = {q}{fs}{q}; ls = open(p).read().splitlines(); i = {idx}; ls.insert(i, {q}{drv}{q}); open(p, {q}w{q}).write(chr(10).join(ls) + chr(10))' && {orig_cmd}");
                return Some((cmd, format!("Ajout de {drv} dans {f}:{ln}")));
            }
        } else if tr.contains("consider changing this to be mutable") || tr.contains("consider making this binding mutable") {
            if let (Some(ref f), Some(ln), Some(col)) = (&cur_file, cur_line, cur_col) {
                let (li, ci) = (ln.saturating_sub(1), col.saturating_sub(1));
                let fs = py_dq(f); let cmd = format!("python3 -c 'p = {q}{fs}{q}; ls = open(p).read().splitlines(); l = ls[{li}]; ls[{li}] = l[:{ci}] + {q}mut {q} + l[{ci}:]; open(p, {q}w{q}).write(chr(10).join(ls) + chr(10))' && {orig_cmd}");
                return Some((cmd, format!("Ajout de `mut` dans {f}:{ln}:{col}")));
            }
        }
    }
    if output.contains("duplicated attribute") {
        if let Some(f) = output.lines().find_map(|l| l.trim().strip_prefix("--> ")).and_then(|r| r.split(':').next()) {
            let fs = py_dq(f.trim());
            let cmd = format!("python3 -c 'p = {q}{fs}{q}; ls = open(p).read().splitlines(); out = []; [out.append(l) for l in ls if not (l.strip() == {q}#[test]{q} and out and out[-1].strip() == {q}#[test]{q})]; open(p, {q}w{q}).write(chr(10).join(out) + chr(10))' && {orig_cmd}");
            return Some((cmd, format!("Déduplication attribut #[test] dans {f}")));
        }
    }
    if output.contains("failed to parse lock file") || output.contains("corrupt") {
        return Some((format!("cargo clean && {orig_cmd}"), "Nettoyage du cache target/ corrompu".into()));
    }
    if output.contains("unused import") || output.contains("unused variable") || output.contains("never used") || output.contains("help: remove") {
        return Some((format!("cargo fix --allow-dirty --allow-staged && {orig_cmd}"), "Nettoyage automatique via cargo fix".into()));
    }
    if output.contains("Cargo.lock") && (output.contains("needs to be updated") || output.contains("locked")) {
        return Some((format!("cargo update && {orig_cmd}"), "Mise à jour de Cargo.lock".into()));
    }
    None
}

#[cfg(test)]
mod tests {
    use super::fix_command;

    #[test]
    fn test_bash_unchanged() {
        for cmd in ["export FOO=bar", "echo $(date)", "FOO=bar cargo check"] {
            let (c, n) = fix_command(cmd).unwrap();
            assert_eq!(c, cmd); assert!(n.is_empty());
        }
    }

    #[test]
    fn test_apostrophe_bash() {
        let (c, n) = fix_command("python3 -c 'print('x')'").unwrap();
        assert!(c.contains("'\\''") && !n.is_empty());
    }

    #[test]
    fn test_read_before_write_guard() {
        let cmd = r#"python3 -c 'p = "a.rs"; open(p, "w").write(open(p).read())'"#;
        let (fixed, notes) = fix_command(cmd).unwrap();
        assert!(fixed.contains("_t = open(p).read()"));
        assert!(!notes.is_empty());
    }

    #[test]
    fn test_cargo_auto_import() {
        let sample = r#"error[E0433]: failed to resolve
 --> src/foo.rs:10:5
help: consider importing this struct
 1 + use std::path::PathBuf;"#;
        let (cmd, reason) = super::repair_cargo_error(sample, "cargo check").unwrap();
        assert!(cmd.contains("src/foo.rs") && cmd.contains("use std::path::PathBuf;"));
        assert!(reason.contains("src/foo.rs"));
    }

    #[test]
    fn test_cargo_auto_derive() {
        let sample = r#"error[E0277]: `Foo` doesn't implement `Debug`
 --> src/bar.rs:12:1
help: consider annotating `Foo` with `#[derive(Debug)]`"#;
        let (cmd, reason) = super::repair_cargo_error(sample, "cargo check").unwrap();
        assert!(cmd.contains("src/bar.rs") && cmd.contains("#[derive(Debug)]"));
        assert!(reason.contains("src/bar.rs:12"));
    }

    #[test]
    fn test_extra_autofixes() {
        let (s, sn) = super::fix_command("python3 -c 'x = 1<<2; print(x)'").unwrap();
        assert!(s.contains("1<<2") && sn.is_empty());
        let (l, ln) = super::fix_command("foo=bar cargo check").unwrap();
        assert!(!l.starts_with("env ") && ln.is_empty());
        let (g, gn) = super::fix_command("cargo check").unwrap();
        assert_eq!(g, "cargo check"); assert!(gn.is_empty());
        let (h, hn) = super::fix_command("python3 <<'PY'
print('x')
PY").unwrap();
        assert!(h.starts_with("python3 -c '") && h.contains("print('\\''x'\\'')") && !hn.is_empty());
        let (e, en) = super::fix_command("FOO=bar cargo check").unwrap();
        assert_eq!(e, "FOO=bar cargo check"); assert!(en.is_empty());
        let (c, n) = super::fix_command(r#"python3 -c 'os.makedirs("a/b")'"#).unwrap();
        assert!(c.contains("import os, sys;") && !n.is_empty());
        let sample = r#"error[E0596]: cannot borrow `x` as mutable
 --> src/lib.rs:5:9
help: consider changing this to be mutable"#;
        let (cmd, reason) = super::repair_cargo_error(sample, "cargo check").unwrap();
        assert!(cmd.contains("src/lib.rs") && reason.contains("5:9"));
    }
    #[test]
    fn test_unicode_and_cargo_repairs() {
        let (c, n) = super::fix_command("python3 -c 's = \"\\u{1b}[0m\"'").unwrap();
        assert!(c.contains("\\x1b}") && !n.is_empty());
        let (c_lock, _) = super::repair_cargo_error("error: Cargo.lock needs to be updated", "cargo check").unwrap();
        assert_eq!(c_lock, "cargo update && cargo check");
        let (c_clean, _) = super::repair_cargo_error("failed to parse lock file", "cargo build").unwrap();
        assert_eq!(c_clean, "cargo clean && cargo build");
    }
    #[test]
    fn test_python_docstring_escaped_quote() {
        let cmd = r#"python3 -c 's = """let x = \"hi\";"""'"#;
        let (fixed, notes) = super::fix_command(cmd).unwrap();
        assert!(fixed.contains(r#"\\\"hi\\\""#) && !notes.is_empty());
    }
    #[test]
    fn test_apostrophe_after_python_block() {
        let cmd = "python3 -c 'x = 1' # l'utilisateur";
        assert_eq!(fix_command(cmd).unwrap().0, cmd);
    }
    #[test]
    fn test_escaped_quote_left_alone() {
        let cmd = format!("python3 -c 'x = {q}a{b}{q}b{q}'", q = char::from(34), b = char::from(92));
        assert_eq!(fix_command(&cmd).unwrap().0, cmd);
    }
    #[test]
    fn test_quad_quote_not_treated_as_docstring() {
        let cmd = "python3 -c 'x = [(\"\", \"a\")]'";
        let (fixed, notes) = fix_command(cmd).unwrap();
        assert_eq!(fixed, cmd);
        assert!(notes.is_empty());
    }
    #[test]
    fn test_idempotent_patch_assert() {
        let cmd = r#"python3 -c 'old="a"; new="b"; assert t.count(old)==1, t.count(old); t=t.replace(old,new)'"#;
        let (fixed, notes) = fix_command(cmd).unwrap();
        assert!(fixed.contains("t.count(new)>=1") && !notes.is_empty());
        let cmd2 = "python3 -c 'x=1'";
        assert_eq!(fix_command(cmd2).unwrap().0, cmd2);
        let cmd3 = r#"python3 -c 'old="a"; assert t.count(old)==1 or (t.count(old)==0 and t.count(new)>=1), t.count(old)'"#;
        let (fixed3, notes3) = fix_command(cmd3).unwrap();
        assert_eq!(fixed3, cmd3); assert!(notes3.is_empty());
    }
    #[test]
    fn test_duplicated_attribute_repair() {
        let sample = "warning: duplicated attribute\n   --> src/autofix.rs:268:5";
        let (cmd, reason) = super::repair_cargo_error(sample, "cargo test").unwrap();
        assert!(cmd.contains("src/autofix.rs") && cmd.contains("#[test]") && reason.contains("Déduplication"));
    }
    #[test]
    fn test_shell_path_escaping() {
        assert_eq!(super::sh_sq("my app"), "'my app'");
        let sample = "error[E0433]: failed to resolve
 --> src/my'file.rs:1:1
help: consider importing this struct
 1 + use std::fs;";
        let (cmd, _) = super::repair_cargo_error(sample, "cargo check").unwrap();
        assert!(cmd.contains("src/my") && cmd.contains("file.rs") && !cmd.contains("src/my'file.rs"));
    }
}
