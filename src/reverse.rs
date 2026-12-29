#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CmdKind { ReversibleEdit, Other }

pub fn classify(detail: &str) -> CmdKind {
    if build_reverse_cmd(detail).is_some() { CmdKind::ReversibleEdit } else { CmdKind::Other }
}

pub fn extract_cmd(detail: &str) -> String {
    let nl = std::str::from_utf8(&[10]).unwrap_or("");
    let sep = format!("{nl}{nl}Sortie :");
    for tag in ["Corrigée :", "Commande :"] {
        if let Some((_, rest)) = detail.split_once(tag) {
            let cmd = rest.split_once(&sep).map(|(c, _)| c).unwrap_or(rest).trim();
            if !cmd.is_empty() { return cmd.to_string(); }
        }
    }
    String::new()
}

pub fn build_reverse_cmd(detail: &str) -> Option<String> {
    let cmd = extract_cmd(detail);
    if cmd.is_empty() { return None; }
    if cmd.contains("python3 -c") && cmd.contains(".replace(") {
        let idx = cmd.find(".replace(")?;
        let args_str = &cmd[idx + 9..];
        let (mut args, mut cur, mut depth, mut q, mut esc) = (Vec::new(), String::new(), 0usize, None::<char>, false);
        for ch in args_str.chars() {
            if esc { cur.push(ch); esc = false; continue; }
            if ch == char::from(92) { cur.push(ch); esc = true; continue; }
            if let Some(qc) = q { cur.push(ch); if ch == qc { q = None; } continue; }
            if ch == char::from(34) || ch == char::from(39) { q = Some(ch); cur.push(ch); continue; }
            if matches!(ch, '(' | '[' | '{') { depth += 1; cur.push(ch); continue; }
            if matches!(ch, ')' | ']' | '}') { if depth == 0 { args.push(cur.trim().to_string()); break; } depth -= 1; cur.push(ch); continue; }
            if ch == ',' && depth == 0 { args.push(cur.trim().to_string()); cur.clear(); continue; }
            cur.push(ch);
        }
        if args.len() >= 2 {
            let mut sw = args.clone(); sw.swap(0, 1);
            let (o1, o2, nw) = (format!(".replace({})", args.join(", ")), format!(".replace({})", args.join(",")), format!(".replace({})", sw.join(", ")));
            if cmd.contains(&o1) { return Some(cmd.replacen(&o1, &nw, 1)); }
            if cmd.contains(&o2) { return Some(cmd.replacen(&o2, &nw, 1)); }
        }
    }
    if cmd.contains("sed ") && cmd.contains("s/") {
        let rest = &cmd[cmd.find("s/")? + 2..];
        let p: Vec<&str> = rest.splitn(3, '/').collect();
        if p.len() >= 3 { return Some(cmd.replacen(&format!("s/{}/{}/", p[0], p[1]), &format!("s/{}/{}/", p[1], p[0]), 1)); }
    }
    if let Some((_, rhs)) = cmd.split_once(" > ") {
        let t = rhs.split_whitespace().next()?;
        if !t.is_empty() && !cmd.contains(" >> ") { return Some(format!("rm -f {t}")); }
    }
    match cmd.split_whitespace().collect::<Vec<_>>().as_slice() {
        ["mv", s, d] | ["mv", "-f", s, d] => Some(format!("mv {d} {s}")),
        ["cp", _, d] | ["cp", "-r", _, d] => Some(format!("rm -rf {d}")),
        ["ln", "-s", _, l] | ["ln", "-sf", _, l] => Some(format!("rm -f {l}")),
        ["mkdir", d] | ["mkdir", "-p", d] => Some(format!("rmdir {d}")),
        ["touch", f] => Some(format!("rm -f {f}")),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::{build_reverse_cmd, classify, CmdKind};

    #[test]
    fn test_reverse_python_replace_and_shell() {
        let log_py = r#"Titre :
Test

Commande :
python3 -c 't = open("a.rs").read().replace("old", "new")'

Sortie :"#;
        assert_eq!(classify(log_py), CmdKind::ReversibleEdit);
        let inv = build_reverse_cmd(log_py).unwrap();
        assert!(inv.contains(r#".replace("new", "old")"#));

        let log_mv = "Titre :
Move

Commande :
mv a.rs b.rs

Sortie :";
        assert_eq!(build_reverse_cmd(log_mv).unwrap(), "mv b.rs a.rs");
    }
}
