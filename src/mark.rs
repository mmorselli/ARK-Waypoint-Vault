use anyhow::{Context, Result, bail, ensure};

#[derive(Clone, Debug)]
pub struct Mark {
    pub raw: String,
    pub map: String,
    pub name: String,
    pub tag: String,
    pub id: String,
    pub xyz: [f64; 3],
    pub color: [u8; 3],
    pub showing: bool,
    pub text: bool,
    pub character: String,
}

pub const KEY: &str = "SavedMinimapMarks";

pub fn is_mark(line: &str) -> bool {
    line.split_once('=').is_some_and(|(k, _)| {
        k.trim()
            .trim_start_matches(['+', '.'])
            .eq_ignore_ascii_case(KEY)
    })
}

// Split only at the current nesting level. UE strings may contain commas, '='
// and escaped quotes, and extra fields should survive a transfer verbatim.
fn fields(value: &str) -> Result<Vec<(&str, &str)>> {
    let inner = value
        .trim()
        .strip_prefix('(')
        .and_then(|v| v.strip_suffix(')'))
        .context("Expected a tuple")?;
    let (mut depth, mut quoted, mut escaped, mut start) = (0usize, false, false, 0);
    let mut parts = vec![];
    for (i, c) in inner
        .char_indices()
        .chain(std::iter::once((inner.len(), ',')))
    {
        if escaped {
            escaped = false;
            continue;
        }
        match c {
            '\\' if quoted => escaped = true,
            '"' => quoted = !quoted,
            _ if quoted => (),
            '(' => depth += 1,
            ')' => depth = depth.checked_sub(1).context("Unmatched parenthesis")?,
            ',' if depth == 0 => {
                let (k, v) = inner[start..i]
                    .split_once('=')
                    .context("Expected a field")?;
                ensure!(
                    !k.trim().is_empty() && !v.trim().is_empty(),
                    "Missing field or value"
                );
                parts.push((k.trim(), v.trim()));
                start = i + 1;
            }
            _ => (),
        }
    }
    ensure!(!quoted && depth == 0, "Unclosed string or tuple");
    Ok(parts)
}

fn find<'a>(fields: &[(&str, &'a str)], name: &str) -> Option<&'a str> {
    fields
        .iter()
        .find(|(k, _)| k.eq_ignore_ascii_case(name))
        .map(|(_, v)| *v)
}

fn string(value: &str) -> String {
    let Some(value) = value.strip_prefix('"').and_then(|s| s.strip_suffix('"')) else {
        return value.to_owned();
    };
    let mut chars = value.chars().peekable();
    let mut out = String::new();
    while let Some(c) = chars.next() {
        if c == '\\' && matches!(chars.peek(), Some('"' | '\\')) {
            out.push(chars.next().unwrap());
        } else {
            out.push(c);
        }
    }
    out
}

impl Mark {
    pub fn parse(line: &str) -> Result<Self> {
        ensure!(
            is_mark(line) && !line.contains(['\n', '\r', '\0']),
            "Invalid waypoint line"
        );
        let fields = fields(line.split_once('=').unwrap().1)?;
        let get = |k| find(&fields, k).map(string).unwrap_or_default();
        let map = get("MapName");
        ensure!(
            !map.trim().is_empty() && find(&fields, "Name").is_some(),
            "Missing map or name"
        );
        let loc = self::fields(find(&fields, "Location").context("Missing location")?)?;
        let mut xyz = [0.; 3];
        for (i, k) in ["X", "Y", "Z"].iter().enumerate() {
            let v: f64 = find(&loc, k).context("Missing coordinate")?.parse()?;
            if !v.is_finite() {
                bail!("Invalid coordinate")
            }
            xyz[i] = if v == 0. { 0. } else { v };
        }
        let color = find(&fields, "Color")
            .and_then(|s| self::fields(s).ok())
            .map(|rgb| {
                ["R", "G", "B"].map(|k| {
                    let v = find(&rgb, k)
                        .and_then(|s| s.parse::<f32>().ok())
                        .unwrap_or(1.)
                        .clamp(0., 1.);
                    (v.powf(1. / 2.2) * 255.).round() as u8
                })
            })
            .unwrap_or([98, 221, 255]);
        Ok(Self {
            raw: line.into(),
            name: get("Name"),
            tag: get("CustomTag"),
            id: get("ID"),
            color,
            xyz,
            map,
            showing: !get("bIsShowing").eq_ignore_ascii_case("false"),
            text: !get("bIsShowingText").eq_ignore_ascii_case("false"),
            character: get("CharacterID"),
        })
    }

    pub fn label(&self) -> &str {
        if self.name.is_empty() {
            "Unnamed waypoint"
        } else {
            &self.name
        }
    }

    // ID and CustomTag are recycled by ARK, sometimes even in a single file.
    pub fn key(&self) -> String {
        let [x, y, z] = self.xyz;
        format!(
            "{}\0{}\0{x}\0{y}\0{z}\0{}",
            self.map.to_lowercase(),
            self.name,
            self.character
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn escaped_string_nested_values_and_numeric_equality() {
        let line = r#"+SavedMinimapMarks = (Name="A, \"B\" (石)",CustomTag="Waypoint0",Location=(Z=1.0, X=-0,Y=-2.50),MapName="Island",Extra=(Depth=(Seed=3)),bIsShowing=False)"#;
        let m = Mark::parse(line).unwrap();
        assert_eq!(m.name, "A, \"B\" (石)");
        assert_eq!(m.xyz, [0., -2.5, 1.]);
        assert!(!m.showing);
        assert_eq!(
            m.key(),
            Mark::parse(
                &line
                    .replace("-2.50", "-2.5")
                    .replace("-0", "0")
                    .replace("Waypoint0", "Waypoint1")
            )
            .unwrap()
            .key()
        );
        assert_ne!(
            m.key(),
            Mark::parse(&line.replace("Island", "Center"))
                .unwrap()
                .key()
        );
        assert!(Mark::parse(&line.replace("-2.50", "NaN")).is_err());
        assert!(Mark::parse(&line.replace("Z=1.0,", "")).is_err());
    }
}
