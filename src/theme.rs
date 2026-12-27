use egui::*;
pub const BG: Color32 = Color32::from_gray(16);
pub const PANEL: Color32 = Color32::from_gray(24);
pub const SIDE: Color32 = Color32::from_gray(10);
pub const INK: Color32 = Color32::from_gray(241);
pub const SOFT: Color32 = Color32::from_gray(171);
pub const GREEN: Color32 = Color32::from_rgb(99, 207, 166);
pub fn semibold(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("bpbold".into()))
}
pub fn heading(ui: &mut Ui, s: &str, size: f32) {
    ui.label(RichText::new(s).font(semibold(size)).color(INK));
}
pub fn card() -> Frame {
    Frame::new().fill(PANEL).corner_radius(13).inner_margin(18)
}
pub fn setup(ctx: &Context) {
    let mut f = FontDefinitions::default();
    for (name, data) in [
        (
            "Inter",
            include_bytes!("../assets/Inter_400Regular.ttf").as_slice(),
        ),
        (
            "InterBold",
            include_bytes!("../assets/Inter_600SemiBold.ttf").as_slice(),
        ),
        (
            "Italic",
            include_bytes!("../assets/Inter_400Regular_Italic.ttf").as_slice(),
        ),
    ] {
        f.font_data
            .insert(name.into(), FontData::from_static(data).into());
    }
    let reg = f.families.get_mut(&FontFamily::Proportional).unwrap();
    reg.insert(0, "Inter".into());
    let mut bold = reg.clone();
    let mut italic = reg.clone();
    italic.insert(0, "Italic".into());
    f.families.insert(FontFamily::Name("italic".into()), italic);
    bold.insert(0, "InterBold".into());
    f.families.insert(FontFamily::Name("bpbold".into()), bold);
    ctx.set_fonts(f);
    let mut v = Visuals::dark();
    v.panel_fill = BG;
    v.window_fill = PANEL;
    v.extreme_bg_color = Color32::from_gray(32);
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, Color32::from_gray(44));
    v.widgets.noninteractive.fg_stroke.color = Color32::from_gray(214);
    v.widgets.inactive.fg_stroke.color = Color32::from_gray(208);
    v.widgets.inactive.weak_bg_fill = Color32::from_gray(36);
    v.widgets.inactive.bg_fill = Color32::from_gray(55);
    v.widgets.hovered.weak_bg_fill = Color32::from_gray(48);
    v.widgets.active.weak_bg_fill = Color32::from_gray(60);
    v.selection.bg_fill = Color32::from_gray(57);
    v.selection.stroke = Stroke::new(1.0_f32, INK);
    v.hyperlink_color = GREEN;
    v.slider_trailing_fill = true;
    for w in [
        &mut v.widgets.inactive,
        &mut v.widgets.hovered,
        &mut v.widgets.active,
        &mut v.widgets.open,
    ] {
        w.corner_radius = 7.into();
        w.bg_stroke = Stroke::NONE;
        w.expansion = 0.;
    }
    ctx.set_visuals(v);
    ctx.style_mut(|s| {
        s.spacing.item_spacing = vec2(8., 7.);
        s.spacing.button_padding = vec2(11., 6.);
        s.spacing.interact_size.y = 26.;
        for t in [TextStyle::Body, TextStyle::Button] {
            s.text_styles.insert(t, FontId::proportional(14.));
        }
        s.text_styles.insert(TextStyle::Heading, semibold(18.));
    });
}
