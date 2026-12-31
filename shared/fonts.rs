use eframe::egui::*;
pub fn install(ctx: &Context) {
    let mut fonts = FontDefinitions::default();
    #[cfg(windows)]
    {
        let root = std::path::PathBuf::from(
            std::env::var_os("WINDIR").unwrap_or_else(|| "C:\\Windows".into()),
        )
        .join("Fonts");
        if let Some(bytes) = ["segoeui.ttf", "tahoma.ttf", "arial.ttf"]
            .into_iter()
            .find_map(|f| std::fs::read(root.join(f)).ok())
        {
            fonts
                .font_data
                .insert("system".into(), FontData::from_owned(bytes));
            for family in [FontFamily::Proportional, FontFamily::Monospace] {
                fonts
                    .families
                    .entry(family)
                    .or_default()
                    .insert(0, "system".into());
            }
        }
    }
    fonts.font_data.insert(
        "fluent".into(),
        FontData::from_static(include_bytes!("fluent-subset.ttf")),
    );
    fonts
        .families
        .insert(FontFamily::Name("fluent".into()), vec!["fluent".into()]);
    fonts
        .families
        .entry(FontFamily::Proportional)
        .or_default()
        .insert(0, "fluent".into());
    ctx.set_fonts(fonts);
    ctx.style_mut(|s| {
        s.text_styles
            .insert(TextStyle::Body, FontId::proportional(13.));
        s.text_styles
            .insert(TextStyle::Button, FontId::proportional(13.));
        s.spacing.button_padding = vec2(5., 3.);
        s.spacing.item_spacing = vec2(6., 3.);
    });
}

/// Lay out each symbol in its own font instead of inheriting the text baseline.
pub fn label(text: &str) -> WidgetText {
    let mut job = text::LayoutJob::default();
    let mut start = 0;
    for (index, ch) in text.char_indices() {
        if matches!(
            ch,
            '\u{e000}'..='\u{f8ff}' | '⊕' | '◫' | '↑' | '↓' | '☰' | '↕' | '˅'
        ) {
            if start < index {
                append(&mut job, &text[start..index], FontId::proportional(13.));
            }
            start = index + ch.len_utf8();
            append(
                &mut job,
                &text[index..start],
                FontId::new(16., FontFamily::Name("fluent".into())),
            );
        }
    }
    if start == 0 {
        return text.to_owned().into();
    }
    if start < text.len() {
        append(&mut job, &text[start..], FontId::proportional(13.));
    }
    job.into()
}
fn append(job: &mut text::LayoutJob, s: &str, font_id: FontId) {
    job.append(
        s,
        0.,
        TextFormat {
            font_id,
            valign: Align::Center,
            color: Color32::PLACEHOLDER,
            ..Default::default()
        },
    );
}
pub fn row(p: &Painter, r: Rect, icon: char, name: &str, color: Color32) {
    colored_row(p, r, icon, name, color, color, 14.);
}
pub fn colored_row(
    p: &Painter,
    r: Rect,
    icon: char,
    name: &str,
    color: Color32,
    text: Color32,
    size: f32,
) {
    let painter = p.with_clip_rect(r.intersect(p.clip_rect()));
    let center = r.left_center();
    centered_icon(&painter, center + vec2(10., 0.), icon, 18., color);
    painter.text(
        center + vec2(31., 0.),
        Align2::LEFT_CENTER,
        name,
        FontId::proportional(size),
        text,
    );
}

pub fn centered_icon(painter: &Painter, center: Pos2, icon: char, size: f32, color: Color32) {
    let galley = painter.layout_no_wrap(
        icon.to_string(),
        FontId::new(size, FontFamily::Name("fluent".into())),
        color,
    );
    let visual = galley.mesh_bounds;
    if visual.is_positive() {
        painter.galley(center - visual.center().to_vec2(), galley, color);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn icon_and_label_share_center_alignment() {
        let WidgetText::LayoutJob(job) = label("\u{e900}   Параметры") else {
            panic!("expected styled caption")
        };
        assert_eq!(job.sections.len(), 2);
        assert!(job
            .sections
            .iter()
            .all(|s| s.format.valign == Align::Center));
    }
}
