//! Minimal S-expression parser for KiCad files.

#[derive(Debug, Clone)]
pub enum Sx {
    Atom(String),
    List(Vec<Sx>),
}

impl Sx {
    pub fn items(&self) -> &[Sx] {
        match self {
            Sx::List(v) => v,
            Sx::Atom(_) => &[],
        }
    }

    pub fn atom(&self) -> Option<&str> {
        match self {
            Sx::Atom(s) => Some(s),
            _ => None,
        }
    }

    /// The first atom of a list (its "keyword").
    pub fn name(&self) -> Option<&str> {
        self.items().first().and_then(|s| s.atom())
    }

    pub fn is(&self, name: &str) -> bool {
        self.name() == Some(name)
    }

    pub fn child(&self, name: &str) -> Option<&Sx> {
        self.items().iter().skip(1).find(|c| c.is(name))
    }

    pub fn children<'a>(&'a self, name: &'a str) -> impl Iterator<Item = &'a Sx> + 'a {
        self.items().iter().skip(1).filter(move |c| c.is(name))
    }

    /// Positional argument after the keyword (0 = first argument).
    pub fn arg(&self, i: usize) -> Option<&str> {
        self.items().get(i + 1).and_then(|s| s.atom())
    }

    pub fn f(&self, i: usize) -> Option<f64> {
        self.arg(i).and_then(|s| s.parse::<f64>().ok())
    }

    /// Whether a bare atom (like `hide`) appears among the arguments.
    pub fn has_atom(&self, a: &str) -> bool {
        self.items().iter().skip(1).any(|c| c.atom() == Some(a))
    }

    /// Value of a child like `(width 0.2)`.
    pub fn child_f(&self, name: &str) -> Option<f64> {
        self.child(name).and_then(|c| c.f(0))
    }

    pub fn child_str(&self, name: &str) -> Option<&str> {
        self.child(name).and_then(|c| c.arg(0))
    }

    /// `(name x y)` as a pair.
    pub fn child_xy(&self, name: &str) -> Option<(f64, f64)> {
        let c = self.child(name)?;
        Some((c.f(0)?, c.f(1)?))
    }
}

pub fn parse(src: &str) -> Result<Sx, String> {
    let bytes = src.as_bytes();
    let mut i = 0usize;
    let mut stack: Vec<Vec<Sx>> = Vec::new();
    let mut root: Option<Sx> = None;
    while i < bytes.len() {
        let c = bytes[i];
        match c {
            b'(' => {
                stack.push(Vec::new());
                i += 1;
            }
            b')' => {
                let list = stack.pop().ok_or("parentesi chiusa in eccesso")?;
                let node = Sx::List(list);
                if let Some(top) = stack.last_mut() {
                    top.push(node);
                } else if root.is_none() {
                    root = Some(node);
                }
                i += 1;
            }
            b'"' => {
                i += 1;
                let mut s = Vec::new();
                while i < bytes.len() && bytes[i] != b'"' {
                    if bytes[i] == b'\\' && i + 1 < bytes.len() {
                        i += 1;
                        let e = bytes[i];
                        s.push(match e {
                            b'n' => b'\n',
                            b't' => b'\t',
                            other => other,
                        });
                    } else {
                        s.push(bytes[i]);
                    }
                    i += 1;
                }
                i += 1;
                let text = String::from_utf8_lossy(&s).into_owned();
                if let Some(top) = stack.last_mut() {
                    top.push(Sx::Atom(text));
                }
            }
            c if c.is_ascii_whitespace() => i += 1,
            _ => {
                let start = i;
                while i < bytes.len() {
                    let c = bytes[i];
                    if c == b'(' || c == b')' || c.is_ascii_whitespace() || c == b'"' {
                        break;
                    }
                    i += 1;
                }
                let text = String::from_utf8_lossy(&bytes[start..i]).into_owned();
                if let Some(top) = stack.last_mut() {
                    top.push(Sx::Atom(text));
                }
            }
        }
    }
    if let Some(r) = root {
        return Ok(r);
    }
    // Unterminated file: close what is open.
    while let Some(list) = stack.pop() {
        let node = Sx::List(list);
        if let Some(top) = stack.last_mut() {
            top.push(node);
        } else {
            return Ok(node);
        }
    }
    Err("file vuoto".into())
}
