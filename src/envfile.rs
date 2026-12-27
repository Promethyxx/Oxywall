/// The `NAME=value` pairs of a `.env` file, without comments and surrounding quotes.
pub fn parse(content: &str) -> impl Iterator<Item = (&str, &str)> {
    content
        .trim_start_matches('\u{feff}')
        .lines()
        .filter_map(assignment)
        .map(|(name, value)| {
            let value = value.trim().trim_matches('"').trim_matches('\'').trim();
            (name, value)
        })
}

fn assignment(line: &str) -> Option<(&str, &str)> {
    let line = line.trim();
    if line.starts_with('#') {
        return None;
    }
    let (name, value) = line.split_once('=')?;
    Some((name.trim(), value))
}

/// `existing` with the given variables updated or appended, every other line left as it is.
pub fn merge(existing: &str, values: &[(&str, &str)]) -> String {
    let mut written = vec![false; values.len()];
    let mut out = String::new();
    for line in existing.trim_start_matches('\u{feff}').lines() {
        let index = assignment(line)
            .and_then(|(name, _)| values.iter().position(|(wanted, _)| *wanted == name));
        match index.and_then(|i| Some((i, values.get(i)?))) {
            Some((i, (name, value))) => {
                if let Some(done) = written.get_mut(i) {
                    *done = true;
                }
                out.push_str(&format!("{name}={value}\n"));
            }
            None => {
                out.push_str(line);
                out.push('\n');
            }
        }
    }
    for ((name, value), done) in values.iter().zip(written) {
        if !done {
            out.push_str(&format!("{name}={value}\n"));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quotes_and_comments_are_removed() {
        let pairs: Vec<_> = parse("# A=1\n B = \"2\" \nnothing\nC='3'").collect();
        assert_eq!(pairs, vec![("B", "2"), ("C", "3")]);
    }

    #[test]
    fn merging_keeps_the_other_lines() {
        let merged = merge("# keys\nOTHER=1\nA=old\n", &[("A", "new"), ("B", "")]);
        assert_eq!(merged, "# keys\nOTHER=1\nA=new\nB=\n");
    }
}
