//! Render latex into splines.

use crate::{
    scene::{
        Color, EntityId, Fill, Font, Glyph, GroupRef, Label, Scene, Spline, Stroke, Transformable,
        component::text::letter,
    },
    timeline::{Path, PathBuilder},
};
use glam::{Mat2, Vec2};
use ratex_layout::{LayoutOptions, layout, to_display_list};
use ratex_parser::parse;
use ratex_types::{Color as TexColor, DisplayItem, PathCommand};

impl Scene {
    /// Parse latex into a group. Supports custom label notation: `{{<label>:<latex>}}`
    pub fn latex(&mut self, tex: &str) -> GroupRef<'_> {
        let mut group = self.group();

        let mut tags = Vec::new();
        let tex = extract_tags(tex, &mut tags);

        // Parse our latex or return an empty group.
        let nodes = match parse(&tex) {
            Ok(nodes) => nodes,
            Err(e) => {
                log::error!("Failed to parse latex: {e}");
                let id = group.id();
                return GroupRef::new(self, id);
            }
        };

        // Layout the resulting nodes.
        let options = LayoutOptions::default();
        let layout = layout(&nodes, &options);
        let display_list = to_display_list(&layout);

        // Compute the width and height of the text.
        let width = display_list.width as f32;
        let height = display_list.height as f32 + display_list.depth as f32;
        let half_width = width / 2.0;
        let half_height = height / 2.0;

        // Track the item tags so we can group them.
        let mut item_tags = Vec::new();

        // Convert the nodes into entities.
        for item in display_list.items.into_iter() {
            match item {
                DisplayItem::GlyphPath {
                    x,
                    y,
                    scale,
                    font,
                    char_code,
                    color,
                } => {
                    let x = x as f32 - half_width;
                    let y = half_height - y as f32;

                    let (color, tag) = style(color, &tags);
                    item_tags.push(tag);

                    if let Some(character) = char::from_u32(char_code) {
                        let font = Font::try_from(font).unwrap_or_default();
                        group.create_once(|s| {
                            let letter = letter(s, character, font);
                            s.create()
                                .attach(Fill::new(color))
                                .attach(letter)
                                .attach(Label::Char(character))
                                .scale(scale as f32)
                                .translate(Vec2::new(x as f32, y))
                        });
                    }
                }
                DisplayItem::Line {
                    x,
                    y,
                    width,
                    thickness,
                    color,
                    dashed: _dashed,
                } => {
                    let x = x as f32 - half_width;
                    let y = half_height - y as f32;

                    let (color, tag) = style(color, &tags);
                    item_tags.push(tag);

                    let thickness = thickness as f32;
                    let start = Vec2::new(x, y);
                    let end = Vec2::new(x + width as f32, y);
                    let line = Path::line(start, end);
                    group.create_once(|s| {
                        s.spline(line)
                            .attach(Label::Line)
                            .stroke_weight(thickness)
                            .stroke(color)
                    });
                }
                DisplayItem::Rect {
                    x,
                    y,
                    width,
                    height,
                    color,
                } => {
                    // Translate our x and y position into world space.
                    let x = x as f32 - half_width;
                    let y = half_height - y as f32;

                    // Compute the center coordinate (given bottom left)
                    let half_width = width as f32 / 2.0;
                    let half_height = height as f32 / 2.0;
                    let x = x + half_width;
                    let y = y + half_height;

                    let (color, tag) = style(color, &tags);
                    item_tags.push(tag);

                    // Scale our square and apply the transformation.
                    group.create_once(|s| {
                        s.square()
                            .attach(Label::Rect)
                            .attach(Stroke::color(color))
                            .matrix(Mat2::from_cols(Vec2::X * half_width, Vec2::Y * half_height))
                            .translate(Vec2::new(x, y))
                    });
                }
                DisplayItem::Path {
                    x,
                    y,
                    commands,
                    fill: _fill,
                    color,
                } => {
                    // Path commands are relative to the item origin, so they only
                    // need the y-axis flipped. The origin itself is placed below.
                    let map = |px: f64, py: f64| Vec2::new(px as f32, -py as f32);
                    let mut builder = None;
                    let flush = |builder: Option<PathBuilder>, contours: &mut Vec<Spline>| {
                        if let Some(builder) = builder {
                            contours.push(Spline {
                                spline_path: builder.build().into(),
                                start_alpha: 0.0.into(),
                                end_alpha: 1.0.into(),
                                close: false.into(),
                            });
                        }
                    };

                    let (color, tag) = style(color, &tags);
                    item_tags.push(tag);

                    let mut contours = Vec::new();
                    for command in commands.into_iter() {
                        match command {
                            PathCommand::MoveTo { x, y } => {
                                flush(builder.take(), &mut contours);
                                builder = Some(Path::bezier(map(x, y)));
                            }
                            PathCommand::LineTo { x, y } => {
                                if let Some(builder) = builder.as_mut() {
                                    builder.line_to(map(x, y));
                                }
                            }
                            PathCommand::QuadTo { x1, y1, x, y } => {
                                if let Some(builder) = builder.as_mut() {
                                    builder.quad_to(map(x1, y1), map(x, y));
                                }
                            }
                            PathCommand::CubicTo {
                                x1,
                                y1,
                                x2,
                                y2,
                                x,
                                y,
                            } => {
                                if let Some(builder) = builder.as_mut() {
                                    builder.cubic_to(map(x1, y1), map(x2, y2), map(x, y));
                                }
                            }
                            PathCommand::Close => flush(builder.take(), &mut contours),
                        }
                    }

                    // Flush the last open contour.
                    flush(builder.take(), &mut contours);

                    group.create_once(|s| {
                        s.create()
                            .attach(Glyph { contours })
                            .attach(Label::Path)
                            .attach(Fill::new(color))
                            .translate(Vec2::new(x as f32 - half_width, half_height - y as f32))
                    });
                }
            }
        }

        // Now we need to aggregate based on the tags.
        let id = group.id();
        if !tags.is_empty() {
            self.group_tags(id, item_tags)
        }
        GroupRef::new(self, id)
    }

    // Aggregates a group into common entities based on a list of labels.
    pub fn group_tags(&mut self, id: EntityId, item_tags: Vec<Option<String>>) {
        // Start by removing the children.
        let children = self.hierarchy.children(id);
        children.iter().for_each(|c| self.hierarchy.graft(*c));

        // Then iterate over the children and the respective tags.
        let mut current: Option<(String, EntityId)> = None;
        for (child, tag) in children.into_iter().zip(item_tags) {
            // If we have no tag, then we just add back.
            let Some(tag) = tag else {
                self.hierarchy.add_child(id, child);
                continue;
            };

            // If we have a tag, then add to the appropriate subgroup
            match &current {
                Some((t, subgroup)) if *t == tag => self.hierarchy.add_child(*subgroup, child),
                _ => {
                    let subgroup = self.create().attach(Label::Name(tag.clone())).id();
                    self.hierarchy.add_child(id, subgroup);
                    self.hierarchy.add_child(subgroup, child);
                    current = Some((tag, subgroup));
                }
            }
        }
    }
}

// ----- LaTeX Utilities -----

/// Extracts custom nelo tags into latex colors.
///
/// Allowed Format:
/// content
/// {{name: content}}
///
/// Output
/// \text_color{#01xxxx}{content}
fn extract_tags(tex: &str, tags: &mut Vec<String>) -> String {
    let mut out = String::new();
    let mut rest = tex;

    while let Some(open) = rest.find("{{") {
        // Copy everything up to the braces.
        out.push_str(&rest[..open]);
        let after = &rest[open + 2..];

        // We may have a tag. If we don't, push these two opening braces.
        let name_len = after
            .find(|c: char| !(c.is_alphanumeric() || c == '_'))
            .unwrap_or(after.len());
        let name = &after[..name_len];
        let after_name = &after[name_len..];
        let Some(content) = after_name.strip_prefix(':').filter(|_| !name.is_empty()) else {
            out.push_str("{{");
            rest = after;
            continue;
        };

        // If we do, we need to find the closing braces. Skip escaped characters.
        let mut depth = 0;
        let mut escaped = false;
        let mut end = None;
        for (i, c) in content.char_indices() {
            match c {
                _ if escaped => escaped = false,
                '\\' => escaped = true,
                '{' => depth += 1,
                '}' if depth > 0 => depth -= 1,
                '}' if content[i + 1..].starts_with('}') => {
                    end = Some(i);
                    break;
                }
                _ => (),
            }
        }

        // If we don't have an end we in trouble.
        let Some(end) = end else {
            log::warn!("Unclosed latex tag: {name}");
            out.push_str("{{");
            rest = after;
            continue;
        };

        // Add the appropriate content and process nested tags.
        let index = tags.len();
        tags.push(name.into());
        let inner = extract_tags(&content[..end], tags);
        out.push_str(r"\textcolor{#01");
        out.push_str(&format!("{:04x}", index));
        out.push_str("}{");
        out.push_str(inner.trim()); // Pad inner with extra "{}" on each side for latex parsing
        out.push_str("}");

        rest = &content[end + 2..];
    }

    out.push_str(rest);
    out
}

// Map a color to a label if needed.
fn style(color: TexColor, tags: &Vec<String>) -> (Color, Option<String>) {
    let byte = |x: f32| (x * 255.0) as usize;
    let r = byte(color.r);
    if r == 1 {
        let index = byte(color.g) << 8 | byte(color.b);
        if let Some(tag) = tags.get(index) {
            return (Color::srgb(0.0, 1.0, 0.0), Some(tag.clone()));
        }
    }

    // Also map black to white.
    if color.r == 0.0 && color.g == 0.0 && color.b == 0.0 {
        (Color::WHITE.with_alpha(color.a), None)
    } else {
        (Color::srgba(color.r, color.g, color.b, color.a), None)
    }
}
