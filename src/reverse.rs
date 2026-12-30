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
