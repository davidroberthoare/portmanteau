//! Pictures inside rich text: texture loading, anchors and painting.

use super::*;

pub(super) fn image_cache_key(project_id: &str, asset_id: &str) -> String {
    format!("{project_id}:{asset_id}")
}

pub(crate) fn load_rich_image_textures(
    app: &mut PortmanteauApp,
    ctx: &egui::Context,
    content: &portmanteau_core::RichDocument,
) -> HashMap<String, egui::TextureHandle> {
    let Some(root) = app.ws.path.clone() else {
        return HashMap::new();
    };
    let project_id = app.ws.project.id.clone();
    let images = content
        .paragraphs
        .iter()
        .flat_map(|paragraph| paragraph.content.iter())
        .filter_map(|item| match item {
            portmanteau_core::InlineContent::Image(image) => Some(image.clone()),
            _ => None,
        })
        .collect::<Vec<_>>();
    let mut loaded = HashMap::new();
    for image in images {
        let key = image_cache_key(&project_id, &image.asset_id);
        if let Some(texture) = app.image_textures.get(&key) {
            loaded.insert(image.asset_id, texture.clone());
            continue;
        }
        if app.image_failed.contains(&key) {
            continue;
        }
        let relative = std::path::Path::new(&image.asset_id);
        if relative.is_absolute()
            || relative.components().any(|component| {
                matches!(
                    component,
                    std::path::Component::ParentDir | std::path::Component::RootDir
                )
            })
        {
            app.image_failed.insert(key);
            continue;
        }
        let path = root.join("assets").join(relative);
        let Ok(decoded) = image::open(path) else {
            app.image_failed.insert(key);
            continue;
        };
        let rgba = decoded.to_rgba8();
        let size = [rgba.width() as usize, rgba.height() as usize];
        let color = egui::ColorImage::from_rgba_unmultiplied(size, rgba.as_raw());
        let texture = ctx.load_texture(key.clone(), color, egui::TextureOptions::LINEAR);
        app.image_textures.insert(key, texture.clone());
        loaded.insert(image.asset_id, texture);
    }
    loaded
}

/// A tiny anchor: a ring, a stem, a crossbar and two curved flukes.
pub(super) fn paint_anchor(painter: &egui::Painter, center: egui::Pos2, size: f32, color: Color32) {
    let stroke = Stroke::new(1.3, color);
    let top = center - Vec2::new(0.0, size);
    let bottom = center + Vec2::new(0.0, size);
    painter.circle_stroke(top + Vec2::new(0.0, size * 0.25), size * 0.25, stroke);
    painter.line_segment([top + Vec2::new(0.0, size * 0.5), bottom], stroke);
    painter.line_segment(
        [center - Vec2::new(size * 0.4, size * 0.4), center + Vec2::new(size * 0.4, -size * 0.4)],
        stroke,
    );
    let fluke = |sign: f32| {
        [
            bottom,
            bottom + Vec2::new(sign * size * 0.35, -size * 0.15),
            bottom + Vec2::new(sign * size * 0.6, -size * 0.5),
        ]
    };
    painter.add(egui::Shape::line(fluke(-1.0).to_vec(), stroke));
    painter.add(egui::Shape::line(fluke(1.0).to_vec(), stroke));
}

/// Height kept under a picture for its caption line, in points before zoom.
pub(super) const CAPTION_ROOM: f32 = 26.0;

/// Draws a small numbered badge over each note's marker (the editor's text
/// holds a space there) and returns each note's number and screen rectangle,
/// for clicking.
pub(crate) fn paint_note_markers(
    ui: &egui::Ui,
    galley: &egui::Galley,
    galley_pos: egui::Pos2,
    content: &portmanteau_core::RichDocument,
    zoom: f32,
) -> Vec<(usize, egui::Rect)> {
    let mut hits = Vec::new();
    for note in content.notes() {
        let at = super::links::rich_paragraph_start(content, note.paragraph) + note.offset;
        let cursor = galley.pos_from_cursor(egui::text::CCursor::new(at));
        let size = (cursor.height() * 0.7).max(10.0 * zoom);
        let label = note.number.to_string();
        let font = FontId::proportional(size * 0.62);
        let text_width = ui.painter().layout_no_wrap(label.clone(), font.clone(), ACCENT()).size().x;
        let width = (text_width + size * 0.5).max(size);
        let min = galley_pos + egui::vec2(cursor.min.x, cursor.min.y + (cursor.height() - size) * 0.5);
        let rect = egui::Rect::from_min_size(min, egui::vec2(width, size));
        ui.painter().rect_filled(rect, CornerRadius::same((size * 0.3) as u8), ACCENT_SOFT());
        ui.painter().text(rect.center(), egui::Align2::CENTER_CENTER, label, font, ACCENT());
        hits.push((note.number, rect));
    }
    hits
}

/// Draws every picture over the text. Returns the paragraph number and screen
/// rectangle of each picture that sits alone on its line, for hit-testing
/// (the right-click menu).
pub(crate) fn paint_rich_images(
    ui: &egui::Ui,
    galley: &egui::Galley,
    galley_pos: egui::Pos2,
    widget_rect: egui::Rect,
    content: &portmanteau_core::RichDocument,
    textures: &HashMap<String, egui::TextureHandle>,
    zoom: f32,
) -> Vec<(usize, egui::Rect)> {
    let mut hits = Vec::new();
    let mut char_offset = 0usize;
    for (paragraph_index, paragraph) in content.paragraphs.iter().enumerate() {
        for item in &paragraph.content {
            match item {
                portmanteau_core::InlineContent::Text(run) => {
                    char_offset += run.text.chars().count();
                }
                portmanteau_core::InlineContent::HardBreak => {
                    // A faint return arrow at the end of the line a manual break ends,
                    // so a break can be seen (and told from a soft wrap).
                    let at = galley.pos_from_cursor(egui::text::CCursor::new(char_offset));
                    ui.painter().text(
                        galley_pos + egui::vec2(at.max.x + 3.0, at.min.y),
                        egui::Align2::LEFT_TOP,
                        "\u{21B5}",
                        egui::FontId::proportional((at.height() * 0.8).max(8.0)),
                        MUTED().gamma_multiply(0.7),
                    );
                    char_offset += 1;
                }
                portmanteau_core::InlineContent::Note(_) => {
                    char_offset += 1;
                }
                portmanteau_core::InlineContent::Image(image) => {
                    let cursor = galley.pos_from_cursor(egui::text::CCursor::new(char_offset));
                    let mut center = galley_pos + cursor.center().to_vec2();
                    let standalone = paragraph.style_id == "image" || wrapped_picture(paragraph).is_some();
                    let width = image
                        .width
                        .unwrap_or(if standalone { 240.0 } else { 20.0 })
                        .max(12.0)
                        * zoom;
                    let height = image
                        .height
                        .unwrap_or(if standalone { 150.0 } else { 20.0 })
                        .max(12.0)
                        * zoom;
                    if standalone {
                        let margin = (galley_pos.x - widget_rect.left()).max(0.0);
                        center.x = match image.align {
                            portmanteau_core::PictureAlign::Left => galley_pos.x + width * 0.5,
                            portmanteau_core::PictureAlign::Center => widget_rect.center().x,
                            portmanteau_core::PictureAlign::Right => {
                                widget_rect.right() - margin - width * 0.5
                            }
                        };
                    }
                    let has_caption = standalone && !image.caption.trim().is_empty();
                    let floating = wrapped_picture(paragraph).is_some();
                    if has_caption || floating {
                        // The line is taller than the picture; sit it at the top.
                        center.y = galley_pos.y + cursor.top() + height * 0.5;
                    }
                    let rect = egui::Rect::from_center_size(center, Vec2::new(width, height));
                    if standalone {
                        hits.push((paragraph_index, rect));
                        // A small anchor in the margin shows where the picture is
                        // tied to the text; delete that spot and the picture goes.
                        let size = 7.0 * zoom;
                        let at = egui::pos2(galley_pos.x - 12.0 * zoom, rect.top() + 9.0 * zoom);
                        let spot = egui::Rect::from_center_size(at, Vec2::splat(size * 2.4));
                        let response = ui
                            .interact(spot, ui.scope_id().with(("picture_anchor", paragraph_index)), egui::Sense::hover())
                            .on_hover_text(tr("This picture is anchored to the text here. Right-click the picture for its settings."));
                        let color = if response.hovered() { ACCENT() } else { MUTED() };
                        paint_anchor(ui.painter(), at, size, color);
                    }
                    if has_caption {
                        ui.painter().text(
                            egui::pos2(rect.center().x, rect.bottom() + 4.0 * zoom),
                            egui::Align2::CENTER_TOP,
                            image.caption.trim(),
                            serif(12.0 * zoom),
                            MUTED(),
                        );
                    }
                    if let Some(texture) = textures.get(&image.asset_id) {
                        ui.painter().image(
                            texture.id(),
                            rect,
                            egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1.0, 1.0)),
                            Color32::WHITE,
                        );
                    } else {
                        ui.painter().rect_filled(
                            rect,
                            CornerRadius::same(3),
                            BORDER(),
                        );
                        let label = if image.alt_text.is_empty() {
                            tr("Image")
                        } else {
                            image.alt_text.as_str()
                        };
                        ui.painter().text(
                            rect.center(),
                            egui::Align2::CENTER_CENTER,
                            label,
                            ui_small(),
                            MUTED(),
                        );
                    }
                    char_offset += 1;
                }
            }
        }
        char_offset += 1;
    }
    hits
}
