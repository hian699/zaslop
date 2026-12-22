//! Bundled Zalo 64x64 colour emoji pack shared by egui and WinUI 3.
//!
//! egui only draws single-colour font glyphs. After the frame is laid out, [`ColorEmoji::paint`]
//! finds emoji in every text shape, hides their monochrome glyphs and paints the matching
//! colour emoji image in the same place. WinUI 3 consumes the same pack for its 9-category
//! emoji picker, extended reactions, and inline/jumbo chat emojis.

use eframe::egui;
use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::{Arc, OnceLock};

use egui::epaint::{Galley, Shape, TextShape};
use egui::{Color32, LayerId, Pos2, Rect, TextureHandle, TextureId, TextureOptions};

/// Bundled Zalo 64x64 emoji pack (`ZEMOJI01`).
const PACK: &[u8] = include_bytes!("../assets/zalo_ui/zalo_emoji.pack");
const PACK_MAGIC: &[u8] = b"ZEMOJI01";
const VS16: char = '\u{fe0f}';
/// Image side relative to the font row height; about 1.15 em for the bundled fonts.
const IMAGE_SCALE: f32 = 0.92;
const MAX_EMOJI_TEXTURES: usize = 192;

struct EmojiIndex {
    categories: Vec<Vec<u16>>,
    entries: Vec<(&'static str, &'static [u8])>,
    /// Unicode emoji lookup without U+FE0F (used for inline text runs in egui and WinUI).
    images: HashMap<&'static str, &'static [u8]>,
    /// Combined lookup including classic ASCII emoticons (e.g. `:)`, `/-heart`).
    lookup: HashMap<&'static str, &'static [u8]>,
    /// First characters of all Unicode keys, to skip plain text quickly.
    starts: HashSet<char>,
    /// Longest Unicode key, in characters (U+FE0F excluded).
    max_chars: usize,
}

fn index() -> &'static EmojiIndex {
    static INDEX: OnceLock<EmojiIndex> = OnceLock::new();
    INDEX.get_or_init(|| {
        parse_pack(PACK).unwrap_or_else(|| EmojiIndex {
            categories: Vec::new(),
            entries: Vec::new(),
            images: HashMap::new(),
            lookup: HashMap::new(),
            starts: HashSet::new(),
            max_chars: 0,
        })
    })
}

fn read_u8(bytes: &[u8], at: &mut usize) -> Option<u8> {
    let val = *bytes.get(*at)?;
    *at = at.checked_add(1)?;
    Some(val)
}

fn read_u16(bytes: &[u8], at: &mut usize) -> Option<u16> {
    let end = at.checked_add(2)?;
    let val = u16::from_le_bytes(bytes.get(*at..end)?.try_into().ok()?);
    *at = end;
    Some(val)
}

fn read_u32(bytes: &[u8], at: &mut usize) -> Option<u32> {
    let end = at.checked_add(4)?;
    let val = u32::from_le_bytes(bytes.get(*at..end)?.try_into().ok()?);
    *at = end;
    Some(val)
}

fn read_str(bytes: &'static [u8], at: &mut usize) -> Option<&'static str> {
    let len = read_u8(bytes, at)? as usize;
    let end = at.checked_add(len)?;
    let s = std::str::from_utf8(bytes.get(*at..end)?).ok()?;
    *at = end;
    Some(s)
}

fn parse_pack(pack: &'static [u8]) -> Option<EmojiIndex> {
    let rest = pack.strip_prefix(PACK_MAGIC)?;
    let mut at = 0usize;
    let cat_count = read_u8(rest, &mut at)? as usize;
    let mut categories = Vec::with_capacity(cat_count);
    for _ in 0..cat_count {
        let count = read_u16(rest, &mut at)? as usize;
        let mut items = Vec::with_capacity(count);
        for _ in 0..count {
            items.push(read_u16(rest, &mut at)?);
        }
        categories.push(items);
    }
    let entry_count = read_u32(rest, &mut at)? as usize;
    let mut raw_entries = Vec::with_capacity(entry_count);
    for _ in 0..entry_count {
        let key = read_str(rest, &mut at)?;
        let offset = read_u32(rest, &mut at)? as usize;
        let size = read_u32(rest, &mut at)? as usize;
        raw_entries.push((key, offset, size));
    }
    let alias_count = read_u32(rest, &mut at)? as usize;
    let mut raw_aliases = Vec::with_capacity(alias_count);
    for _ in 0..alias_count {
        let alias = read_str(rest, &mut at)?;
        let entry_idx = read_u16(rest, &mut at)? as usize;
        raw_aliases.push((alias, entry_idx));
    }
    let blob = rest.get(at..)?;
    let mut entries = Vec::with_capacity(entry_count);
    let mut images = HashMap::with_capacity(entry_count);
    let mut lookup = HashMap::with_capacity(alias_count.saturating_add(entry_count));
    let mut starts = HashSet::new();
    let mut max_chars = 0usize;
    for (key, offset, size) in raw_entries {
        let end = offset.checked_add(size)?;
        let png = blob.get(offset..end)?;
        entries.push((key, png));
        lookup.entry(key).or_insert(png);
        if !key.is_ascii() {
            starts.extend(key.chars().next());
            max_chars = max_chars.max(key.chars().count());
            images.entry(key).or_insert(png);
        }
    }
    for (alias, entry_idx) in raw_aliases {
        let Some(&(_, png)) = entries.get(entry_idx) else {
            continue;
        };
        lookup.entry(alias).or_insert(png);
        if !alias.is_ascii() {
            starts.extend(alias.chars().next());
            max_chars = max_chars.max(alias.chars().count());
            images.entry(alias).or_insert(png);
        }
    }
    Some(EmojiIndex {
        categories,
        entries,
        images,
        lookup,
        starts,
        max_chars,
    })
}

/// Number of bundled emoji picker categories (9).
pub fn zalo_emoji_category_count() -> usize {
    index().categories.len()
}

/// Number of emoji entries inside category `cat`.
pub fn zalo_emoji_category_len(cat: usize) -> usize {
    index().categories.get(cat).map_or(0, Vec::len)
}

/// Returns `(insert_text, png_bytes)` for category `cat` and item `item_idx`.
pub fn zalo_emoji_category_item(cat: usize, item_idx: usize) -> Option<(&'static str, &'static [u8])> {
    let idx = index();
    let entry_idx = *idx.categories.get(cat)?.get(item_idx)? as usize;
    idx.entries.get(entry_idx).copied()
}

/// Looks up the bundled 64x64 PNG bytes for a Unicode emoji or ASCII emoticon code.
pub fn zalo_emoji_png(text: &str) -> Option<&'static [u8]> {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return None;
    }
    let idx = index();
    if let Some(&png) = idx.lookup.get(trimmed) {
        return Some(png);
    }
    if trimmed.is_ascii() {
        let lower = trimmed.to_ascii_lowercase();
        return idx.lookup.get(lower.as_str()).copied();
    }
    let stripped: String = trimmed.chars().filter(|&c| c != VS16).collect();
    idx.lookup.get(stripped.as_str()).copied()
}

/// A parsed segment of inline text or colour emoji image.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InlineEmojiSegment<'a> {
    Text(&'a str),
    Emoji(&'a str, &'static [u8]),
}

fn match_unicode_emoji_at(idx: &EmojiIndex, s: &str) -> Option<(usize, &'static [u8])> {
    let mut chars = s.char_indices();
    let (_, first) = chars.next()?;
    if !idx.starts.contains(&first) {
        return None;
    }
    let mut key = String::new();
    let mut key_chars = 0usize;
    let mut best: Option<(usize, usize, &'static [u8])> = None;
    for (byte_pos, ch) in s.char_indices() {
        if ch != VS16 {
            key_chars += 1;
            if key_chars > idx.max_chars {
                break;
            }
            key.push(ch);
        }
        if let Some(&png) = idx.images.get(key.as_str()) {
            let end = byte_pos + ch.len_utf8();
            let char_len = s[..end].chars().count();
            best = Some((end, char_len, png));
        }
    }
    match best {
        Some((_, 1, _)) if text_by_default(first) => None,
        Some((end, _, png)) => Some((end, png)),
        None => None,
    }
}

/// Splits text into plain text slices and colour emoji PNGs (Unicode + standalone ASCII emoticons).
pub fn split_zalo_emoji_segments(text: &str) -> Vec<InlineEmojiSegment<'_>> {
    let idx = index();
    let mut out: Vec<InlineEmojiSegment<'_>> = Vec::new();
    let mut text_start = 0usize;
    let mut i = 0usize;
    let bytes = text.as_bytes();
    while i < bytes.len() {
        let Some(slice) = text.get(i..) else {
            break;
        };
        let Some(ch) = slice.chars().next() else {
            break;
        };
        if let Some((consumed, png)) = match_unicode_emoji_at(idx, slice) {
            if text_start < i {
                out.push(InlineEmojiSegment::Text(&text[text_start..i]));
            }
            out.push(InlineEmojiSegment::Emoji(&text[i..i + consumed], png));
            i += consumed;
            text_start = i;
            continue;
        }
        let left_ok = i == 0
            || text[..i]
                .chars()
                .next_back()
                .is_some_and(char::is_whitespace);
        if left_ok && ch.is_ascii() && !ch.is_ascii_alphanumeric() {
            let tok_len = slice
                .find(char::is_whitespace)
                .unwrap_or(slice.len());
            let token = &slice[..tok_len];
            if token.is_ascii() && token.len() <= 16 {
                let png = idx.lookup.get(token).copied().or_else(|| {
                    let lower = token.to_ascii_lowercase();
                    idx.lookup.get(lower.as_str()).copied()
                });
                if let Some(png) = png {
                    if text_start < i {
                        out.push(InlineEmojiSegment::Text(&text[text_start..i]));
                    }
                    out.push(InlineEmojiSegment::Emoji(token, png));
                    i += tok_len;
                    text_start = i;
                    continue;
                }
            }
        }
        i += ch.len_utf8();
    }
    if text_start < text.len() {
        out.push(InlineEmojiSegment::Text(&text[text_start..]));
    }
    out
}

/// Returns colour emoji PNGs when `text` consists strictly of 1..=5 emojis/emoticons.
pub fn extract_jumbo_zalo_emojis(text: &str) -> Option<Vec<&'static [u8]>> {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return None;
    }
    let segments = split_zalo_emoji_segments(trimmed);
    let mut emojis = Vec::new();
    for seg in segments {
        match seg {
            InlineEmojiSegment::Text(t) if t.chars().all(char::is_whitespace) => {}
            InlineEmojiSegment::Text(_) => return None,
            InlineEmojiSegment::Emoji(_, png) => {
                emojis.push(png);
                if emojis.len() > 5 {
                    return None;
                }
            }
        }
    }
    (!emojis.is_empty()).then_some(emojis)
}

/// An emoji sequence in a run of characters.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct EmojiSpan {
    start: usize,
    len: usize,
    key: &'static str,
}

/// Characters that read as text unless U+FE0F asks for emoji: Latin-1 (©, ®) and
/// U+2000..U+25FF (punctuation, arrows, maths, geometric shapes, including egui's `◻`).
fn text_by_default(c: char) -> bool {
    (c as u32) < 0x2000 || (0x2000..=0x25FF).contains(&(c as u32))
}

/// Find emoji sequences in `chars`, longest match first. U+FE0F is ignored when matching and
/// consumed as part of the sequence it follows.
fn find_emoji(index: &EmojiIndex, chars: &[char]) -> Vec<EmojiSpan> {
    let mut spans = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        if !index.starts.contains(&chars[i]) {
            i += 1;
            continue;
        }
        let mut key = String::new();
        let mut key_chars = 0;
        let mut best: Option<EmojiSpan> = None;
        for (j, &c) in chars.iter().enumerate().skip(i) {
            if c != VS16 {
                key_chars += 1;
                if key_chars > index.max_chars {
                    break;
                }
                key.push(c);
            }
            if let Some((&k, _)) = index.images.get_key_value(key.as_str()) {
                best = Some(EmojiSpan {
                    start: i,
                    len: j + 1 - i,
                    key: k,
                });
            }
        }
        match best {
            Some(span) if span.len == 1 && text_by_default(chars[i]) => i += 1,
            Some(span) => {
                spans.push(span);
                i += span.len;
            }
            None => i += 1,
        }
    }
    spans
}

/// One emoji to paint: where, and which glyphs of the galley to hide.
struct Placement {
    row: usize,
    glyphs: std::ops::Range<usize>,
    key: &'static str,
}

struct TextHit {
    layer: LayerId,
    shape: usize,
    clip: Rect,
    placements: Vec<Placement>,
}

fn galley_placements(index: &EmojiIndex, galley: &Galley) -> Vec<Placement> {
    let text = galley.job.text.as_str();
    if !text.chars().any(|c| index.starts.contains(&c)) {
        return Vec::new();
    }
    let mut out = Vec::new();
    for (row_idx, row) in galley.rows.iter().enumerate() {
        let chars: Vec<char> = row.glyphs.iter().map(|g| g.chr).collect();
        for span in find_emoji(index, &chars) {
            out.push(Placement {
                row: row_idx,
                glyphs: span.start..span.start + span.len,
                key: span.key,
            });
        }
    }
    out
}

/// Collapse the quads of `glyphs` so the monochrome glyphs draw nothing.
fn hide_glyphs(galley: &mut Galley, row: usize, glyphs: std::ops::Range<usize>) {
    let Some(row) = galley.rows.get_mut(row) else {
        return;
    };
    let mut vertex = row.visuals.glyph_vertex_range.start;
    for (i, glyph) in row.glyphs.iter().enumerate() {
        if glyph.uv_rect.is_nothing() {
            continue;
        }
        if glyphs.contains(&i) {
            if let Some(quad) = row.visuals.mesh.vertices.get_mut(vertex..vertex + 4) {
                let anchor = quad[0].pos;
                for v in quad {
                    v.pos = anchor;
                }
            }
        }
        vertex += 4;
    }
}

fn image_rect(galley: &Galley, origin: Pos2, placement: &Placement) -> Option<Rect> {
    let row = galley.rows.get(placement.row)?;
    let glyphs = row.glyphs.get(placement.glyphs.clone())?;
    let first = glyphs.first()?;
    let span = glyphs
        .iter()
        .map(|g| g.logical_rect())
        .reduce(|a, b| a.union(b))?;
    let side = first.font_height * IMAGE_SCALE;
    Some(Rect::from_center_size(span.center(), egui::vec2(side, side)).translate(origin.to_vec2()))
}

#[derive(Default)]
pub(super) struct ColorEmoji {
    /// `None` marks an image that failed to decode, so it is not retried every frame.
    textures: HashMap<&'static str, Option<TextureHandle>>,
    texture_order: VecDeque<&'static str>,
}

impl ColorEmoji {
    /// Replace monochrome emoji glyphs painted so far this frame with colour images.
    /// Call once, after all UI for the frame has been added.
    pub(super) fn paint(&mut self, ctx: &egui::Context) {
        let index = index();
        if index.images.is_empty() {
            return;
        }
        let mut layers: Vec<LayerId> = ctx.memory(|m| m.layer_ids().collect());
        if !layers.contains(&LayerId::background()) {
            layers.push(LayerId::background());
        }

        let hits = ctx.graphics_mut(|g| {
            let mut hits = Vec::new();
            for &layer in &layers {
                let Some(list) = g.get(layer) else { continue };
                for (shape, clipped) in list.all_entries().enumerate() {
                    let Shape::Text(text) = &clipped.shape else {
                        continue;
                    };
                    if text.angle != 0.0 {
                        continue;
                    }
                    let placements = galley_placements(index, &text.galley);
                    if !placements.is_empty() {
                        hits.push(TextHit {
                            layer,
                            shape,
                            clip: clipped.clip_rect,
                            placements,
                        });
                    }
                }
            }
            hits
        });
        if hits.is_empty() {
            return;
        }

        let mut ids: HashMap<&'static str, TextureId> = HashMap::new();
        for placement in hits.iter().flat_map(|h| &h.placements) {
            if let Some(id) = self.texture(ctx, index, placement.key) {
                ids.insert(placement.key, id);
            }
        }

        ctx.graphics_mut(|g| {
            for hit in hits {
                let Some(list) = g.get_mut(hit.layer) else {
                    continue;
                };
                let mut images = Vec::new();
                list.mutate_shape(egui::layers::ShapeIdx(hit.shape), |clipped| {
                    let Shape::Text(text) = &mut clipped.shape else {
                        return;
                    };
                    paint_hit(text, &hit.placements, &ids, &mut images);
                });
                list.extend(hit.clip, images);
            }
        });
    }

    fn texture(
        &mut self,
        ctx: &egui::Context,
        index: &EmojiIndex,
        key: &'static str,
    ) -> Option<TextureId> {
        if self.textures.contains_key(key) {
            self.texture_order.retain(|&k| k != key);
            self.texture_order.push_back(key);
            return self
                .textures
                .get(key)
                .and_then(Option::as_ref)
                .map(TextureHandle::id);
        }
        let loaded = (|| {
            let png = index.images.get(key)?;
            let rgba = image::load_from_memory(png).ok()?.into_rgba8();
            let (w, h) = rgba.dimensions();
            let img = egui::ColorImage::from_rgba_unmultiplied(
                [w as usize, h as usize],
                rgba.as_raw(),
            );
            let options =
                TextureOptions::LINEAR.with_mipmap_mode(Some(egui::TextureFilter::Linear));
            Some(ctx.load_texture(format!("zalo_emoji_{key}"), img, options))
        })();
        self.textures.insert(key, loaded);
        self.texture_order.push_back(key);
        while self.textures.len() > MAX_EMOJI_TEXTURES {
            let Some(oldest) = self.texture_order.pop_front() else {
                break;
            };
            self.textures.remove(oldest);
        }
        self.textures
            .get(key)
            .and_then(Option::as_ref)
            .map(TextureHandle::id)
    }
}

fn paint_hit(
    text: &mut TextShape,
    placements: &[Placement],
    ids: &HashMap<&'static str, TextureId>,
    images: &mut Vec<Shape>,
) {
    let tint = Color32::WHITE.gamma_multiply(text.opacity_factor);
    let mut galley: Galley = (*text.galley).clone();
    for placement in placements {
        let (Some(&id), Some(rect)) = (
            ids.get(placement.key),
            image_rect(&galley, text.pos, placement),
        ) else {
            continue;
        };
        hide_glyphs(&mut galley, placement.row, placement.glyphs.clone());
        images.push(Shape::image(
            id,
            rect,
            Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
            tint,
        ));
    }
    text.galley = Arc::new(galley);
}
