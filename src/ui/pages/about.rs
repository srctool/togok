use super::*;

const DEVELOPER: &str = "Ibnul Mutaki";

impl AppWindow {
    pub(in crate::ui) fn about(&self, p: &Palette) -> Div {
        let license = match env!("CARGO_PKG_LICENSE") {
            "" => t!("This project does not specify a license."),
            value => t!("{0}", value),
        };
        let repo = format!("https://github.com/{}", crate::update::REPO);
        let links = [(t!("User Guide"), "#readme"), (t!("Support"), "/issues"), (t!("Report an Issue"), "/issues/new")];
        div().px_3().py_2().text_sm().flex().flex_col().gap_4()
            .child(div().flex().items_center().gap_4()
                .child(components::logo(64.))
                .child(div().flex_1().min_w_0()
                    .child(div().title_page().child(crate::channel::NAME))
                    .child(div().text_color(p.dim).debug_selector(|| "about-version".into())
                        .child(t!("Version {0} · {1}", env!("CARGO_PKG_VERSION"), std::env::consts::ARCH).to_string()))
                    .child(div().note().text_color(p.dim).child(t!("Local data · ~/{0}", crate::channel::DATA_DIR).to_string()))
                    .child(div().note().text_color(p.dim).debug_selector(|| "about-developer".into())
                        .child(t!("Developer · {0}", DEVELOPER).to_string()))))
            .child(div().flex().flex_col().gap_1().p_3().rounded_lg().bg(p.card)
                .child(div().font_weight(FontWeight::SEMIBOLD).child(t!("License").to_string()))
                .child(div().text_color(p.dim).child(license.to_string())))
            .child(div().flex().flex_col().gap_1().p_3().rounded_lg().bg(p.card).debug_selector(|| "contributors".into())
                .child(div().font_weight(FontWeight::SEMIBOLD).child(t!("Contributors").to_string()))
                .child(div().text_color(p.dim).child(t!("No contributors yet.").to_string())))
            .child(div().flex().flex_col().gap_2()
                .child(div().font_weight(FontWeight::SEMIBOLD).child(t!("Help and Support").to_string()))
                .child(div().text_color(p.dim).child(t!("Search existing issues on GitHub first. Include your app and macOS versions, steps to reproduce, and what you expected. Remove private paths and credentials before posting.").to_string()))
                .child(div().flex().gap_2().children(links.into_iter().enumerate().map(|(i, (label, suffix))| {
                    let url = format!("{repo}{suffix}");
                    components::button(p, ("support", i), label, true).debug_selector(|| format!("support-{i}"))
                        .on_click(move |_, _, cx| cx.open_url(&url))
                }))))
    }
}
