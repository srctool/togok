

use crate::language::Text;
use crate::scan::Item;
use crate::state::item;
use crate::t;
use crate::util::{GB, size_ui};
use serde::Deserialize;


#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(rename_all = "kebab-case")]
enum Effect {
    Rebuild,
    Download,
    DataLoss,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(from = "Vec<Effect>")]
pub struct Impact {
    
    pub rebuild: bool,
    
    pub fetch: bool,
    
    pub data: bool,
}

impl From<Vec<Effect>> for Impact {
    fn from(list: Vec<Effect>) -> Self {
        let mut d = Self::default();
        for a in list {
            match a {
                Effect::Rebuild => d.rebuild = true,
                Effect::Download => d.fetch = true,
                Effect::DataLoss => d.data = true,
            }
        }
        d
    }
}

impl Impact {
    
    pub fn code(self) -> Vec<&'static str> {
        [(self.rebuild, "rebuild"), (self.fetch, "download"), (self.data, "data-loss")].into_iter().filter(|x| x.0).map(|x| x.1).collect()
    }
}



pub fn explain<'a>(items: impl IntoIterator<Item = &'a Item>) -> Option<(Text, bool)> {
    let (mut n, mut data, mut rebuild, mut fetch) = (0, 0, false, None);
    for i in items {
        n += 1;
        data += usize::from(i.impact.data);
        rebuild |= i.impact.rebuild;
        if i.impact.fetch {
            *fetch.get_or_insert(0) += i.size;
        }
    }
    let mut part = Vec::new();
    if data > 0 {
        part.push(if n == 1 { t!("may be the only copy") } else { t!("{0} may be the only copy", item(data)) });
    }
    if rebuild {
        part.push(t!("slower next build"));
    }
    match fetch {
        
        Some(u) if u >= GB => part.push(t!("large download, up to {0}", size_ui(u))),
        Some(_) => part.push(t!("may need internet")),
        None => {}
    }
    (!part.is_empty()).then(|| (t!("Impact: {0}", Text::merge(part, " · ")), data > 0))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(size: u64) -> Item {
        let mut i = Item::new(crate::rules::Category::Dev, "/uji".into(), crate::rules::Level::Safe, "");
        i.size = size;
        i
    }

    #[test]
    fn without_impact_no_called() {
        let (a, b) = (item(1), item(2));
        assert_eq!(explain([&a, &b]), None);
    }

    #[test]
    fn risk_called_most_front_with_count() {
        let mut a = item(1);
        a.impact = Impact { rebuild: false, fetch: false, data: true };
        let mut b = item(2);
        b.impact = Impact { rebuild: true, fetch: true, data: true };
        let (text, at_risk) = explain([&a, &b]).unwrap();
        assert_eq!(text.to_string(), "Impact: 2 items may be the only copy · slower next build · may need internet");
        assert!(at_risk);
    }

    #[test]
    fn download_big_mention_size() {
        let mut i = item(GB + 1);
        i.impact.fetch = true;
        let (text, at_risk) = explain([&i]).unwrap();
        assert_eq!(text.to_string(), "Impact: large download, up to 1.0 GB");
        assert!(!at_risk);
    }
}
