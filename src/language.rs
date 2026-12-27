

use std::borrow::Cow;
use std::fmt;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Text {
    content: Cow<'static, str>,
    args: Vec<Text>,
}

impl Text {
    
    pub fn key(content: impl Into<Cow<'static, str>>, args: Vec<Text>) -> Self {
        Self { content: content.into(), args }
    }

    pub fn merge(list: Vec<Text>, separator: &str) -> Self {
        let pattern: Vec<_> = (0..list.len()).map(|n| format!("{{{n}}}")).collect();
        Self { content: pattern.join(separator).into(), args: list }
    }
}

impl fmt::Display for Text {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut leftover: &str = &self.content;
        if self.args.is_empty() {
            return f.write_str(leftover); 
        }
        while let Some(a) = leftover.find('{') {
            f.write_str(&leftover[..a])?;
            let end = leftover[a..].find('}').map(|z| a + z);
            match end.and_then(|z| leftover[a + 1..z].parse::<usize>().ok()).and_then(|n| self.args.get(n)) {
                Some(t) => {
                    write!(f, "{t}")?;
                    leftover = &leftover[end.unwrap_or(a) + 1..];
                }
                None => {
                    f.write_str("{")?;
                    leftover = &leftover[a + 1..];
                }
            }
        }
        f.write_str(leftover)
    }
}

macro_rules! raw {
    ($($t:ty),*) => { $(impl From<$t> for Text {
        fn from(x: $t) -> Self { Self { content: x.to_string().into(), args: vec![] } }
    })* };
}
raw!(String, &String, &str, usize, i64);


#[macro_export]
macro_rules! t {
    ($k:literal $(, $a:expr)* $(,)?) => { $crate::language::Text::key($k, vec![$($crate::language::Text::from($a)),*]) };
}
