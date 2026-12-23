use super::popup_menu::{native_menu, native_menu_items, PopupEntry};
use super::*;
use crate::chat::{ChatMessage, Thread};
use crate::winui::util::{avatar_color_for, format_duration, initial_for, truncate_chars};
use std::rc::Rc;

const RAIL_WIDTH: f64 = 64.0;
const CAPTION_BUTTONS_WIDTH: f64 = 138.0;

pub(super) fn label(text: &str, size: f64, brush: Brush, weight: FontWeight) -> TextBlock {
    TextBlock::new()
        .text(text)
        .font_size(size)
        .font_weight(weight)
        .foreground(brush)
}

pub(super) fn zalo_subtle_resources(palette: &Palette) -> ResourceOverrides {
    let pressed = if palette.is_dark {
        Color::argb(36, 255, 255, 255)
    } else {
        Color::rgb(225, 229, 235)
    };
    ResourceOverrides::new()
        .set("ButtonBackground", Color::transparent())
        .set("ButtonBackgroundPointerOver", palette.hover_bg)
        .set("ButtonBackgroundPressed", pressed)
        .set("ButtonBorderBrush", Color::transparent())
        .set("ButtonBorderBrushPointerOver", Color::transparent())
        .set("ButtonBorderBrushPressed", Color::transparent())
        .set("SubtleFillColorSecondary", palette.hover_bg)
        .set("SubtleFillColorTertiary", pressed)
        .set("ControlCornerRadius", CornerRadius::uniform(6.0))
}

pub(super) fn zalo_rail_resources(palette: &Palette) -> ResourceOverrides {
    ResourceOverrides::new()
        .set("ButtonBackground", Color::transparent())
        .set("ButtonBackgroundPointerOver", palette.nav_rail_hover)
        .set("ButtonBackgroundPressed", palette.nav_rail_selected)
        .set("ButtonBorderBrush", Color::transparent())
        .set("ButtonBorderBrushPointerOver", Color::transparent())
        .set("ButtonBorderBrushPressed", Color::transparent())
        .set("ButtonBorderThemeThickness", Thickness::uniform(0.0))
        .set("SubtleFillColorSecondary", palette.nav_rail_hover)
        .set("SubtleFillColorTertiary", palette.nav_rail_selected)
        .set("ControlCornerRadius", CornerRadius::uniform(8.0))
}

pub(super) fn zalo_primary_button(text: &str, palette: &Palette) -> Button {
    Button::new()
        .style(ButtonStyle::Accent)
        .padding(Thickness::new(14.0, 7.0, 14.0, 7.0))
        .resource_overrides(
            ResourceOverrides::new()
                .set("AccentButtonBackground", palette.accent)
                .set("AccentButtonBackgroundPointerOver", palette.accent_hover)
                .set("AccentButtonBackgroundPressed", palette.accent_pressed)
                .set("AccentButtonForeground", palette.text_on_accent)
                .set("AccentButtonForegroundPointerOver", palette.text_on_accent)
                .set("AccentButtonForegroundPressed", palette.text_on_accent)
                .set("ControlCornerRadius", CornerRadius::uniform(6.0)),
        )
        .content(
            TextBlock::new()
                .text(text)
                .font_size(13.0)
                .font_weight(FontWeight::SEMI_BOLD)
                .foreground(Brush::Solid(palette.text_on_accent)),
        )
}

pub(super) fn zalo_neutral_button(text: &str, palette: &Palette) -> Button {
    Button::new()
        .style(ButtonStyle::Default)
        .padding(Thickness::new(14.0, 7.0, 14.0, 7.0))
        .resource_overrides(
            ResourceOverrides::new()
                .set("ButtonBackground", palette.btn_neutral_bg)
                .set("ButtonBackgroundPointerOver", palette.btn_neutral_hover)
                .set("ButtonBackgroundPressed", palette.hover_bg)
                .set("ButtonBorderBrush", Color::transparent())
                .set("ButtonBorderBrushPointerOver", Color::transparent())
                .set("ButtonBorderBrushPressed", Color::transparent())
                .set("ButtonForeground", palette.text_primary)
                .set("ControlCornerRadius", CornerRadius::uniform(6.0)),
        )
        .content(
            TextBlock::new()
                .text(text)
                .font_size(13.0)
                .font_weight(FontWeight::MEDIUM)
                .foreground(palette.primary()),
        )
}

pub(super) fn zalo_danger_button(text: &str, palette: &Palette, tonal: bool) -> Button {
    let (bg, bg_hover, bg_pressed, fg) = if tonal {
        let pressed = if palette.is_dark {
            Color::rgb(140, 20, 20)
        } else {
            Color::rgb(242, 184, 184)
        };
        (
            palette.danger_tonal_bg,
            palette.danger_tonal_hover,
            pressed,
            palette.danger,
        )
    } else {
        let pressed = if palette.is_dark {
            Color::rgb(160, 18, 18)
        } else {
            Color::rgb(130, 16, 16)
        };
        (
            palette.danger,
            palette.danger_hover,
            pressed,
            palette.text_on_accent,
        )
    };
    Button::new()
        .style(ButtonStyle::Default)
        .padding(Thickness::new(14.0, 7.0, 14.0, 7.0))
        .resource_overrides(
            ResourceOverrides::new()
                .set("ButtonBackground", bg)
                .set("ButtonBackgroundPointerOver", bg_hover)
                .set("ButtonBackgroundPressed", bg_pressed)
                .set("ButtonBorderBrush", Color::transparent())
                .set("ButtonBorderBrushPointerOver", Color::transparent())
                .set("ButtonBorderBrushPressed", Color::transparent())
                .set("ButtonForeground", fg)
                .set("ControlCornerRadius", CornerRadius::uniform(6.0)),
        )
        .content(
            TextBlock::new()
                .text(text)
                .font_size(13.0)
                .font_weight(FontWeight::SEMI_BOLD)
                .foreground(Brush::Solid(fg)),
        )
}

pub(super) fn zalo_icon_button(
    icon: assets::ZaloIcon,
    size: f64,
    color: Color,
    palette: &Palette,
) -> Button {
    Button::new()
        .style(ButtonStyle::Subtle)
        .resource_overrides(zalo_subtle_resources(palette))
        .padding(Thickness::uniform(6.0))
        .content(assets::zalo_icon(icon, color, size))
}

pub(super) fn zalo_rail_icon_button(
    icon: assets::ZaloIcon,
    size: f64,
    color: Color,
    palette: &Palette,
) -> Button {
    Button::new()
        .style(ButtonStyle::Subtle)
        .resource_overrides(zalo_rail_resources(palette))
        .padding(Thickness::uniform(6.0))
        .content(assets::zalo_icon(icon, color, size))
}

pub(super) fn workspace_header(title: &str, right: Option<View>, palette: &Palette) -> View {
    let mut cols = vec![GridLength::STAR];
    let mut children: Vec<View> =
        vec![label(title, 17.0, palette.primary(), FontWeight::SEMI_BOLD)
            .vertical_alignment(VerticalAlignment::Center)
            .into()];
    if let Some(action) = right {
        cols.push(GridLength::Auto);
        children.push(
            Border::new()
                .grid_column(1)
                .vertical_alignment(VerticalAlignment::Center)
                .content(action)
                .into(),
        );
    }
    Border::new()
        .height(64.0)
        .background(palette.header())
        .border_brush(palette.border_brush())
        .border_thickness(Thickness::new(0.0, 0.0, 0.0, 1.0))
        .padding(Thickness::new(20.0, 0.0, 16.0, 0.0))
        .content(Grid::new().columns(cols).children(children))
        .into()
}

fn transparent_button_resources() -> ResourceOverrides {
    ResourceOverrides::new()
        .set("ButtonBackground", Color::transparent())
        .set("ButtonBackgroundPointerOver", Color::transparent())
        .set("ButtonBackgroundPressed", Color::transparent())
        .set("ButtonBorderBrush", Color::transparent())
        .set("ButtonBorderBrushPointerOver", Color::transparent())
        .set("ButtonBorderBrushPressed", Color::transparent())
        .set("SubtleFillColorSecondary", Color::transparent())
        .set("SubtleFillColorTertiary", Color::transparent())
        .set("SubtleFillColorSecondaryBrush", Color::transparent())
        .set("SubtleFillColorTertiaryBrush", Color::transparent())
        .set("SubtleFillColorTransparentBrush", Color::transparent())
        .set("ControlFillColorTransparentBrush", Color::transparent())
}

fn flat_textbox_resources() -> ResourceOverrides {
    transparent_button_resources()
        .set("TextControlBackground", Color::transparent())
        .set("TextControlBackgroundPointerOver", Color::transparent())
        .set("TextControlBackgroundFocused", Color::transparent())
        .set("TextControlBackgroundDisabled", Color::transparent())
        .set("TextControlBorderBrush", Color::transparent())
        .set("TextControlBorderBrushPointerOver", Color::transparent())
        .set("TextControlBorderBrushFocused", Color::transparent())
        .set("TextControlBorderBrushDisabled", Color::transparent())
        .set("TextControlElevationBorderBrush", Color::transparent())
        .set(
            "TextControlElevationBorderFocusedBrush",
            Color::transparent(),
        )
        .set("ControlFillColorSecondaryBrush", Color::transparent())
        .set("ControlFillColorInputActiveBrush", Color::transparent())
        .set("ControlStrokeColorDefaultBrush", Color::transparent())
        .set("TextControlBorderThemeThickness", Thickness::uniform(0.0))
        .set(
            "TextControlBorderThemeThicknessFocused",
            Thickness::uniform(0.0),
        )
        .set("FocusVisualPrimaryThickness", Thickness::uniform(0.0))
        .set("FocusVisualSecondaryThickness", Thickness::uniform(0.0))
}

pub(super) fn workspace_scroll(children: Vec<View>, spacing: f64, col_width: f64) -> View {
    ScrollViewer::new()
        .vertical_scroll_bar_visibility(ScrollBarVisibility::Auto)
        .horizontal_scroll_bar_visibility(ScrollBarVisibility::Disabled)
        .content(
            Border::new()
                .padding(Thickness::uniform(20.0))
                .horizontal_alignment(HorizontalAlignment::Stretch)
                .content(
                    Grid::new()
                        .columns([GridLength::Pixel(col_width), GridLength::STAR])
                        .horizontal_alignment(HorizontalAlignment::Stretch)
                        .children((
                            StackPanel::new()
                                .grid_column(0)
                                .spacing(spacing)
                                .horizontal_alignment(HorizontalAlignment::Stretch)
                                .children(children),
                        )),
                ),
        )
        .into()
}

fn centered_stack(children: Vec<View>) -> StackPanel {
    StackPanel::new()
        .spacing(12.0)
        .horizontal_alignment(HorizontalAlignment::Center)
        .vertical_alignment(VerticalAlignment::Center)
        .children(children)
}

pub(super) fn thread_action_entries(
    pinned: bool,
    muted: bool,
    include_older: bool,
) -> Vec<PopupEntry> {
    let mut entries = vec![
        PopupEntry::item(
            "pin",
            if pinned {
                "Bỏ ghim hội thoại"
            } else {
                "Ghim hội thoại"
            },
            Some(if pinned {
                assets::ZaloIcon::Unpin
            } else {
                assets::ZaloIcon::Pin
            }),
        ),
        PopupEntry::item(
            "mute",
            if muted {
                "Bật thông báo"
            } else {
                "Tắt thông báo"
            },
            Some(if muted {
                assets::ZaloIcon::NotifOn
            } else {
                assets::ZaloIcon::NotifOff
            }),
        ),
        PopupEntry::item(
            "unread",
            "Đánh dấu chưa đọc",
            Some(assets::ZaloIcon::UnreadMark),
        ),
    ];
    if include_older {
        entries.push(PopupEntry::item(
            "older",
            "Tải thêm tin cũ",
            Some(assets::ZaloIcon::Sync),
        ));
    }
    entries.push(PopupEntry::separator());
    entries.push(PopupEntry::destructive(
        "hide",
        "Ẩn hội thoại",
        Some(assets::ZaloIcon::EyeOff),
    ));
    entries
}

pub(super) fn thread_row_action_entries(
    row: &SidebarRowData,
) -> Vec<PopupEntry> {
    let mut entries = thread_action_entries(row.pinned, row.muted, false);
    if row.split_priority_enabled {
        entries.insert(
            entries.len().saturating_sub(2),
            PopupEntry::item(
                "archive_toggle",
                if row.is_archived {
                    "Chuyển về Ưu tiên"
                } else {
                    "Chuyển sang Khác"
                },
                Some(assets::ZaloIcon::BoardNote),
            ),
        );
    }
    if !row.label_options.is_empty() {
        let mut label_items: Vec<PopupEntry> = row
            .label_options
            .iter()
            .map(|(lid, name)| {
                let text = if row.current_label_id == Some(*lid) {
                    format!("✓ {name}")
                } else {
                    name.clone()
                };
                PopupEntry::item(format!("label:{lid}"), text, None)
            })
            .collect();
        if row.current_label_id.is_some() {
            label_items.push(PopupEntry::separator());
            label_items.push(PopupEntry::item(
                "label:clear",
                "Bỏ phân loại",
                Some(assets::ZaloIcon::Close),
            ));
        }
        let insert_at = entries.len().saturating_sub(2);
        entries.insert(
            insert_at,
            PopupEntry::submenu(
                "label_menu",
                "Phân loại",
                Some(assets::ZaloIcon::TagFilled),
                label_items,
            ),
        );
    }
    if !row.folder_options.is_empty() {
        let folder_items: Vec<PopupEntry> = row
            .folder_options
            .iter()
            .map(|(name, contains)| {
                let text = if *contains {
                    format!("✓ {name}")
                } else {
                    name.clone()
                };
                PopupEntry::item(format!("folder:{name}"), text, None)
            })
            .collect();
        let insert_at = entries.len().saturating_sub(2);
        entries.insert(
            insert_at,
            PopupEntry::submenu(
                "folder_menu",
                "Thư mục",
                Some(assets::ZaloIcon::FolderLine),
                folder_items,
            ),
        );
    }
    entries.push(PopupEntry::destructive(
        "delete_thread",
        "Xóa hội thoại",
        Some(assets::ZaloIcon::Trash),
    ));
    if row.is_group {
        entries.push(PopupEntry::destructive(
            "leave_group",
            "Rời nhóm",
            Some(assets::ZaloIcon::Logout),
        ));
    }
    entries
}

fn card(children: Vec<View>, palette: &Palette, width: f64) -> Border {
    Border::new()
        .width(width)
        .background(palette.header())
        .border_brush(palette.border_brush())
        .border_thickness(1.0)
        .corner_radius(12.0)
        .padding(Thickness::uniform(24.0))
        .content(StackPanel::new().spacing(12.0).children(children))
}

fn empty_state_with_view(graphic: View, title: &str, subtitle: &str, palette: &Palette) -> View {
    StackPanel::new()
        .spacing(8.0)
        .horizontal_alignment(HorizontalAlignment::Center)
        .vertical_alignment(VerticalAlignment::Center)
        .children((
            graphic,
            label(title, 16.0, palette.primary(), FontWeight::SEMI_BOLD)
                .text_alignment(TextAlignment::Center),
            label(subtitle, 12.5, palette.secondary(), FontWeight::NORMAL)
                .text_alignment(TextAlignment::Center)
                .text_wrapping(TextWrapping::Wrap)
                .max_width(360.0),
        ))
        .into()
}

fn render_avatar_image(
    img: Option<&EncodedImage>,
    name: &str,
    size: f64,
    _palette: &Palette,
) -> Border {
    if let Some(img) = img {
        return Border::new()
            .width(size)
            .height(size)
            .content(
                Image::new()
                    .source_data(img.clone())
                    .width(size)
                    .height(size)
                    .stretch(Stretch::Uniform)
                    .horizontal_alignment(HorizontalAlignment::Center)
                    .vertical_alignment(VerticalAlignment::Center),
            );
    }
    Border::new()
        .width(size)
        .height(size)
        .corner_radius(size / 2.0)
        .background(Brush::Solid(avatar_color_for(name)))
        .content(
            TextBlock::new()
                .text(initial_for(name))
                .font_size(size * 0.42)
                .font_weight(FontWeight::SEMI_BOLD)
                .foreground(Brush::Solid(Color::rgb(255, 255, 255)))
                .horizontal_alignment(HorizontalAlignment::Center)
                .text_alignment(TextAlignment::Center)
                .vertical_alignment(VerticalAlignment::Center),
        )
}

#[derive(Clone, Copy)]
pub(super) struct ThreadAvatarStyle {
    pub(super) is_cloud: bool,
    pub(super) is_group: bool,
    pub(super) is_system_zalo: bool,
    pub(super) is_oa: bool,
}

pub(super) fn render_thread_avatar_view(
    img: Option<&EncodedImage>,
    name: &str,
    size: f64,
    style: ThreadAvatarStyle,
    palette: &Palette,
) -> View {
    let base: Border = if style.is_cloud {
        assets::cloud_avatar(size, palette)
    } else if img.is_some() {
        render_avatar_image(img, name, size, palette)
    } else if style.is_system_zalo {
        assets::zalo_system_avatar(size)
    } else if style.is_group {
        assets::group_default_avatar(size)
    } else {
        render_avatar_image(None, name, size, palette)
    };
    if style.is_oa {
        let badge_size = (size * 0.36).clamp(14.0, 18.0);
        Grid::new()
            .width(size)
            .height(size)
            .children((
                base,
                Border::new()
                    .horizontal_alignment(HorizontalAlignment::Right)
                    .vertical_alignment(VerticalAlignment::Bottom)
                    .is_hit_test_visible(false)
                    .content(assets::verified_badge(badge_size)),
            ))
            .into()
    } else {
        base.into()
    }
}

pub(super) fn render_sidebar_row(
    row: &SidebarRowData,
    palette: Palette,
    row_resources: &ResourceOverrides,
    sender: &LocalSender<Message>,
) -> View {
    let mut right_meta: Vec<View> = Vec::new();
    if row.pinned {
        right_meta.push(assets::zalo_icon(
            assets::ZaloIcon::Pin,
            palette.text_secondary,
            14.0,
        ));
    }
    let mut show_dot = row.marked_unread && row.unread_badge.is_none();
    if let Some(badge_text) = row.unread_badge.as_deref() {
        if badge_text.is_empty() {
            show_dot = true;
        } else {
            right_meta.push(
                Border::new()
                    .background(if row.muted {
                        palette.badge_muted
                    } else {
                        palette.badge
                    })
                    .corner_radius(10.0)
                    .min_width(20.0)
                    .height(20.0)
                    .padding(Thickness::new(5.0, 0.0, 5.0, 0.0))
                    .content(
                        TextBlock::new()
                            .text(badge_text)
                            .font_size(11.5)
                            .font_weight(FontWeight::BOLD)
                            .foreground(Brush::Solid(Color::rgb(255, 255, 255)))
                            .horizontal_alignment(HorizontalAlignment::Center)
                            .vertical_alignment(VerticalAlignment::Center),
                    )
                    .into(),
            );
        }
    }
    if show_dot {
        right_meta.push(
            Border::new()
                .background(if row.muted {
                    palette.badge_muted
                } else {
                    palette.badge
                })
                .corner_radius(4.5)
                .width(9.0)
                .height(9.0)
                .into(),
        );
    }

    let has_unread = row.unread_badge.is_some() || row.marked_unread;
    let name_weight = if has_unread {
        FontWeight::BOLD
    } else {
        FontWeight::SEMI_BOLD
    };
    let preview_brush = if has_unread {
        palette.primary()
    } else {
        palette.secondary()
    };
    let preview_weight = if has_unread {
        FontWeight::MEDIUM
    } else {
        FontWeight::NORMAL
    };
    let mut top_right_items: Vec<View> = Vec::new();
    if row.muted {
        top_right_items.push(
            Border::new()
                .vertical_alignment(VerticalAlignment::Center)
                .content(assets::muted_icon(palette.text_secondary, 15.0))
                .into(),
        );
    }
    top_right_items.push(
        label(
            &row.time_text,
            12.5,
            if has_unread {
                palette.primary()
            } else {
                palette.secondary()
            },
            if has_unread {
                FontWeight::SEMI_BOLD
            } else {
                FontWeight::NORMAL
            },
        )
        .vertical_alignment(VerticalAlignment::Center)
        .into(),
    );
    let mut preview_cols = Vec::new();
    let mut preview_children: Vec<View> = Vec::new();
    if let Some(color) = row.label_color {
        let col = preview_cols.len() as i32;
        preview_cols.push(GridLength::Auto);
        let tag_box = Border::new()
            .grid_column(col)
            .vertical_alignment(VerticalAlignment::Center)
            .content(assets::label_tag_icon(color, 13.0));
        let tag_view: View = if let Some(ref lbl_name) = row.label_name {
            tag_box.tooltip(format!("Phân loại: {lbl_name}"))
        } else {
            tag_box.into()
        };
        preview_children.push(tag_view);
    }
    if !row.preview_prefix.is_empty() {
        let col = preview_cols.len() as i32;
        preview_cols.push(GridLength::Auto);
        preview_children.push(
            label(&row.preview_prefix, 14.0, preview_brush, preview_weight)
                .grid_column(col)
                .max_lines(1)
                .vertical_alignment(VerticalAlignment::Center)
                .into(),
        );
    }
    if let Some(icon) = assets::sidebar_preview_icon(row.preview_kind, palette.text_secondary, 16.0)
    {
        let col = preview_cols.len() as i32;
        preview_cols.push(GridLength::Auto);
        preview_children.push(
            Border::new()
                .grid_column(col)
                .vertical_alignment(VerticalAlignment::Center)
                .content(icon)
                .into(),
        );
    }
    let text_col = preview_cols.len() as i32;
    preview_cols.push(GridLength::STAR);
    let preview_text_brush = if row.is_typing {
        Brush::Solid(palette.link)
    } else {
        preview_brush
    };
    let preview_text_weight = if row.is_typing {
        FontWeight::MEDIUM
    } else {
        preview_weight
    };
    preview_children.push(
        label(&row.preview, 14.0, preview_text_brush, preview_text_weight)
            .grid_column(text_col)
            .text_trimming(TextTrimming::CharacterEllipsis)
            .max_lines(1)
            .vertical_alignment(VerticalAlignment::Center)
            .into(),
    );
    let preview_row = Grid::new()
        .grid_column(0)
        .columns(preview_cols)
        .column_spacing(4.0)
        .children(preview_children);
    let text_block = StackPanel::new()
        .grid_column(1)
        .spacing(4.0)
        .vertical_alignment(VerticalAlignment::Center)
        .children((
            Grid::new()
                .columns([GridLength::STAR, GridLength::Auto])
                .column_spacing(6.0)
                .children((
                    label(&row.display_name, 15.5, palette.primary(), name_weight)
                        .grid_column(0)
                        .text_trimming(TextTrimming::CharacterEllipsis)
                        .max_lines(1),
                    StackPanel::new()
                        .grid_column(1)
                        .orientation(Orientation::Horizontal)
                        .spacing(4.0)
                        .vertical_alignment(VerticalAlignment::Center)
                        .children(top_right_items),
                )),
            Grid::new()
                .columns([GridLength::STAR, GridLength::Auto])
                .column_spacing(6.0)
                .children((
                    preview_row,
                    StackPanel::new()
                        .grid_column(1)
                        .orientation(Orientation::Horizontal)
                        .spacing(4.0)
                        .vertical_alignment(VerticalAlignment::Center)
                        .children(right_meta),
                )),
        ));

    let row_menu_id = row.id.clone();
    let context_entries = thread_row_action_entries(row);
    let row_menu = Menu::new(
        native_menu_items(&context_entries),
        sender.callback(move |key: Key| {
            Message::SidebarRowMenu(
                row_menu_id.clone(),
                key.as_str().unwrap_or_default().to_owned(),
            )
        }),
    );

    let select_button = Button::new()
        .style(ButtonStyle::Subtle)
        .resource_overrides(row_resources.clone())
        .padding(Thickness::new(14.0, 10.0, 14.0, 10.0))
        .min_height(76.0)
        .horizontal_alignment(HorizontalAlignment::Stretch)
        .horizontal_content_alignment(HorizontalAlignment::Stretch)
        .automation_name(&row.display_name)
        .on_click(sender.message(Message::SelectThread(row.id.clone())))
        .content(
            Grid::new()
                .columns([GridLength::Auto, GridLength::STAR])
                .column_spacing(12.0)
                .children((
                    Border::new()
                        .grid_column(0)
                        .vertical_alignment(VerticalAlignment::Center)
                        .content(render_thread_avatar_view(
                            row.avatar.as_ref(),
                            &row.display_name,
                            50.0,
                            ThreadAvatarStyle {
                                is_cloud: row.is_cloud,
                                is_group: row.is_group,
                                is_system_zalo: row.is_system_zalo,
                                is_oa: row.is_oa,
                            },
                            &palette,
                        )),
                    text_block,
                )),
        );

    Border::new()
        .horizontal_alignment(HorizontalAlignment::Stretch)
        .pointer_cursor(InputSystemCursorShape::Hand)
        .allow_focus_on_interaction(false)
        .background(if row.selected {
            palette.selected
        } else {
            Color::transparent()
        })
        .content(select_button)
        .menu(row_menu)
}

fn wrap_official_bubble_card(card: Border, bubble_bg: Brush, palette: &Palette) -> Border {
    if palette.is_dark {
        let outer_rim = Border::new()
            .background(bubble_bg)
            .corner_radius(CornerRadius::uniform(6.5))
            .padding(Thickness::uniform(1.0))
            .content(card);
        Border::new()
            .corner_radius(CornerRadius::uniform(6.5))
            .border_brush(Brush::Solid(palette.bubble_outer_shadow))
            .border_thickness(Thickness::new(0.0, 0.0, 0.0, 1.5))
            .padding(Thickness::uniform(0.0))
            .content(outer_rim)
    } else {
        Border::new()
            .corner_radius(CornerRadius::uniform(7.0))
            .border_brush(Brush::Solid(palette.bubble_outer_shadow))
            .border_thickness(Thickness::new(0.0, 0.0, 0.0, 1.0))
            .padding(Thickness::uniform(0.0))
            .content(card)
    }
}

impl WinUiApp {
    fn scaled_font(&self, base: f64) -> f64 {
        let scale = f64::from(self.settings.font_scale.max(0.8).min(1.4));
        base * scale
    }

    pub(super) fn render_banner_toast(
        &self,
        palette: &Palette,
        context: &mut ViewContext<Self>,
    ) -> Option<View> {
        let banner = self.banner.as_ref()?;
        let accent = match banner.kind {
            BannerKind::Info => palette.link,
            BannerKind::Success => Color::rgb(34, 197, 94),
            BannerKind::Warning => Color::rgb(245, 158, 11),
            BannerKind::Error => palette.danger,
        };
        let bg = if palette.is_dark {
            Color::argb(242, 34, 40, 48)
        } else {
            Color::argb(248, 255, 255, 255)
        };
        let border = Color::argb(120, accent.r, accent.g, accent.b);
        Some(
            Border::new()
                .max_width(380.0)
                .background(Brush::Solid(bg))
                .border_brush(Brush::Solid(border))
                .border_thickness(1.0)
                .corner_radius(10.0)
                .padding(Thickness::new(12.0, 8.0, 6.0, 8.0))
                .content(
                    Grid::new()
                        .columns([GridLength::Auto, GridLength::STAR, GridLength::Auto])
                        .column_spacing(8.0)
                        .children((
                            Border::new()
                                .grid_column(0)
                                .width(8.0)
                                .height(8.0)
                                .corner_radius(4.0)
                                .background(Brush::Solid(accent))
                                .vertical_alignment(VerticalAlignment::Center),
                            label(&banner.text, 12.5, palette.primary(), FontWeight::MEDIUM)
                                .grid_column(1)
                                .text_wrapping(TextWrapping::Wrap)
                                .max_lines(3)
                                .vertical_alignment(VerticalAlignment::Center),
                            zalo_icon_button(
                                assets::ZaloIcon::Close,
                                11.0,
                                palette.text_secondary,
                                palette,
                            )
                            .grid_column(2)
                            .width(22.0)
                            .height(22.0)
                            .padding(0.0)
                            .min_width(0.0)
                            .min_height(0.0)
                            .vertical_alignment(VerticalAlignment::Center)
                            .automation_name("Đóng thông báo")
                            .on_click(context.message(Message::DismissBanner))
                            .tooltip("Đóng"),
                        )),
                )
                .into(),
        )
    }

    fn render_offline_bar(
        &self,
        palette: &Palette,
        context: &mut ViewContext<Self>,
    ) -> Option<View> {
        if !self.worker_disconnected && self.connection_warning.is_none() {
            return None;
        }
        let bg = if palette.is_dark {
            Color::rgb(68, 42, 16)
        } else {
            Color::rgb(255, 243, 214)
        };
        let message = if self.worker_disconnected {
            "Mất kết nối với tiến trình nền. Vui lòng khởi động lại ứng dụng."
        } else {
            self.connection_warning
                .as_deref()
                .unwrap_or("Mất kết nối mạng. Đang thử kết nối lại...")
        };
        let action: View = if !self.worker_disconnected {
            zalo_neutral_button("Thử lại", palette)
                .grid_column(2)
                .padding(Thickness::new(10.0, 3.0, 10.0, 3.0))
                .vertical_alignment(VerticalAlignment::Center)
                .on_click(context.message(Message::RefreshThreads))
                .into()
        } else {
            Border::new().grid_column(2).into()
        };
        Some(
            Border::new()
                .background(Brush::Solid(bg))
                .border_brush(palette.border_brush())
                .border_thickness(Thickness::new(0.0, 0.0, 0.0, 1.0))
                .padding(Thickness::new(14.0, 6.0, 10.0, 6.0))
                .content(
                    Grid::new()
                        .columns([GridLength::Auto, GridLength::STAR, GridLength::Auto])
                        .column_spacing(8.0)
                        .children((
                            Border::new()
                                .grid_column(0)
                                .vertical_alignment(VerticalAlignment::Center)
                                .content(assets::network_warning_icon(16.0)),
                            label(message, 12.5, palette.primary(), FontWeight::MEDIUM)
                                .grid_column(1)
                                .text_wrapping(TextWrapping::Wrap)
                                .max_lines(2)
                                .vertical_alignment(VerticalAlignment::Center),
                            action,
                        )),
                )
                .into(),
        )
    }

    pub(super) fn resolve_reactor_name(&self, thread: &Thread, uid: &str) -> String {
        if uid == "0" || (!self.user_uin.is_empty() && uid == self.user_uin) {
            return "Bạn".to_owned();
        }
        if let Some(friend) = self.threads.iter().find(|t| {
            !t.is_group && t.id == uid && crate::gui::winui_bridge::is_displayable_sender(&t.name)
        }) {
            return friend.name.trim().to_owned();
        }
        if let Some(member) = thread
            .presentation
            .members
            .iter()
            .find(|m| m.id == uid && crate::gui::winui_bridge::is_displayable_sender(&m.name))
        {
            return member.name.trim().to_owned();
        }
        "Người dùng Zalo".to_owned()
    }

    pub(super) fn render_avatar(
        &self,
        key: Option<&str>,
        name: &str,
        size: f64,
        palette: &Palette,
    ) -> Border {
        render_avatar_image(
            key.and_then(|key| self.images.get(key)),
            name,
            size,
            palette,
        )
    }

    pub(super) fn render_lock_screen(
        &self,
        palette: &Palette,
        context: &mut ViewContext<Self>,
    ) -> View {
        let mut items: Vec<View> = Vec::new();
        if !self.user_name.trim().is_empty() {
            let own_avatar = self.user_avatar_key();
            items.push(
                Border::new()
                    .horizontal_alignment(HorizontalAlignment::Center)
                    .content(self.render_avatar(
                        own_avatar.as_deref(),
                        &self.user_name,
                        56.0,
                        palette,
                    ))
                    .into(),
            );
            items.push(
                label(
                    self.user_name.trim(),
                    15.0,
                    palette.primary(),
                    FontWeight::SEMI_BOLD,
                )
                .text_alignment(TextAlignment::Center)
                .into(),
            );
        } else {
            items.push(
                Border::new()
                    .horizontal_alignment(HorizontalAlignment::Center)
                    .content(assets::lock_shield_illustration(56.0))
                    .into(),
            );
        }
        items.push(
            label(
                "Ứng dụng đã bị khóa",
                22.0,
                palette.primary(),
                FontWeight::BOLD,
            )
            .text_alignment(TextAlignment::Center)
            .into(),
        );
        if self.lock_corrupted {
            items.push(
                label(
                    "Tệp cấu hình khóa ứng dụng bị lỗi. Đặt lại khóa sẽ đăng xuất khỏi mọi tài khoản.",
                    13.0,
                    palette.danger_brush(),
                    FontWeight::NORMAL,
                )
                .text_wrapping(TextWrapping::Wrap)
                .text_alignment(TextAlignment::Center)
                .into(),
            );
        } else {
            items.push(
                label(
                    "Nhập mã khóa ứng dụng để tiếp tục.",
                    13.0,
                    palette.secondary(),
                    FontWeight::NORMAL,
                )
                .text_alignment(TextAlignment::Center)
                .into(),
            );
            let unlock_box =
                PasswordBox::new()
                    .password(&self.lock_input)
                    .is_enabled(!self.lock_reset_pending)
                    .placeholder_text("Mã khóa")
                    .password_reveal_mode(PasswordRevealMode::Hidden)
                    .horizontal_alignment(HorizontalAlignment::Stretch)
                    .on_password_changed(context.callback(|value: Rc<str>| {
                        Message::UnlockPasscodeChanged(value.to_string())
                    }));
            let sender = context.sender();
            let unlock_border = Border::new()
                .on_preview_key_down(RoutedCallback::new(move |info: KeyEventInfo| {
                    if info.key == VirtualKey::ENTER {
                        let _ = sender.send(Message::TryUnlock);
                        return true;
                    }
                    false
                }))
                .content(unlock_box);
            items.push(unlock_border.into());
            items.push(
                zalo_primary_button("Mở khóa", palette)
                    .is_enabled(!self.lock_input.is_empty() && !self.lock_reset_pending)
                    .horizontal_alignment(HorizontalAlignment::Stretch)
                    .on_click(context.message(Message::TryUnlock))
                    .into(),
            );
        }
        items.push(
            Button::new()
                .style(ButtonStyle::Subtle)
                .resource_overrides(zalo_subtle_resources(palette))
                .horizontal_alignment(HorizontalAlignment::Center)
                .is_enabled(!self.lock_reset_pending)
                .on_click(context.message(Message::ConfirmLockReset))
                .content(label(
                    if self.lock_reset_pending {
                        "Đang đặt lại khóa…"
                    } else if self.lock_corrupted {
                        "Đặt lại khóa ứng dụng"
                    } else {
                        "Quên mã khóa?"
                    },
                    12.5,
                    Brush::Solid(palette.link),
                    FontWeight::MEDIUM,
                ))
                .content_dialog(ContentDialog::new()
                    .title("Đặt lại khóa ứng dụng")
                    .content("Thao tác này sẽ xóa thông tin đăng nhập đã lưu và đăng xuất khỏi mọi tài khoản trên thiết bị. Bạn có muốn tiếp tục?")
                    .primary_button_text("Đặt lại và đăng xuất")
                    .close_button_text("Hủy")
                    .default_button(ContentDialogButton::Close)
                    .is_open(self.lock_reset_open)
                    .on_closed(context.callback(Message::LockResetClosed)))
                .into(),
        );
        if !self.lock_message.is_empty() {
            items.push(
                label(
                    &self.lock_message,
                    12.5,
                    palette.danger_brush(),
                    FontWeight::NORMAL,
                )
                .text_wrapping(TextWrapping::Wrap)
                .text_alignment(TextAlignment::Center)
                .into(),
            );
        }
        Border::new()
            .background(palette.bg())
            .horizontal_alignment(HorizontalAlignment::Stretch)
            .vertical_alignment(VerticalAlignment::Stretch)
            .content(
                ScrollViewer::new()
                    .vertical_scroll_bar_visibility(ScrollBarVisibility::Auto)
                    .horizontal_scroll_bar_visibility(ScrollBarVisibility::Disabled)
                    .content(
                        Border::new()
                            .padding(Thickness::uniform(16.0))
                            .min_height((self.window_height - 64.0).max(0.0))
                            .horizontal_alignment(HorizontalAlignment::Stretch)
                            .content(centered_stack(vec![card(items, palette, 400.0).into()])),
                    ),
            )
            .into()
    }

    pub(super) fn render_login_screen(
        &self,
        palette: &Palette,
        context: &mut ViewContext<Self>,
    ) -> View {
        let mut items: Vec<View> = Vec::new();
        items.push(
            StackPanel::new()
                .spacing(6.0)
                .horizontal_alignment(HorizontalAlignment::Center)
                .children((
                    Border::new()
                        .horizontal_alignment(HorizontalAlignment::Center)
                        .content(assets::zalo_wordmark(162.0, 51.0)),
                    label(
                        "Đăng nhập tài khoản Zalo để kết nối với ứng dụng Zaslop",
                        13.5,
                        palette.secondary(),
                        FontWeight::NORMAL,
                    )
                    .text_alignment(TextAlignment::Center)
                    .text_wrapping(TextWrapping::Wrap)
                    .max_width(360.0),
                ))
                .into(),
        );

        let qr_selected = self.login_tab == LoginTab::Qr;
        let login_tab_btn = |text: &str, tab: LoginTab, active: bool, col: i32| -> View {
            Button::new()
                .grid_column(col)
                .style(ButtonStyle::Subtle)
                .resource_overrides(transparent_button_resources())
                .padding(0.0)
                .min_width(0.0)
                .horizontal_alignment(HorizontalAlignment::Stretch)
                .horizontal_content_alignment(HorizontalAlignment::Stretch)
                .on_click(context.message(Message::LoginTab(tab)))
                .content(
                    Border::new()
                        .border_brush(if active {
                            palette.accent_brush()
                        } else {
                            Color::transparent().into()
                        })
                        .border_thickness(Thickness::new(0.0, 0.0, 0.0, 2.0))
                        .padding(Thickness::new(8.0, 12.0, 8.0, 11.0))
                        .content(
                            label(
                                text,
                                13.5,
                                if active {
                                    palette.primary()
                                } else {
                                    palette.secondary()
                                },
                                if active {
                                    FontWeight::SEMI_BOLD
                                } else {
                                    FontWeight::MEDIUM
                                },
                            )
                            .text_alignment(TextAlignment::Center)
                            .horizontal_alignment(HorizontalAlignment::Center),
                        ),
                )
                .into()
        };
        let card_tabs = Border::new()
            .border_brush(palette.border_subtle_brush())
            .border_thickness(Thickness::new(0.0, 0.0, 0.0, 1.0))
            .content(
                Grid::new()
                    .columns([GridLength::STAR, GridLength::STAR])
                    .children((
                        login_tab_btn("Đăng nhập với mã QR", LoginTab::Qr, qr_selected, 0),
                        login_tab_btn("Với số điện thoại", LoginTab::Password, !qr_selected, 1),
                    )),
            );

        let card_body: View = if qr_selected {
            let mut qr_items: Vec<View> = Vec::new();
            match self.qr_state {
                QrState::Loading => {
                    qr_items.push(
                        Border::new()
                            .width(224.0)
                            .height(224.0)
                            .background(Brush::Solid(Color::rgb(255, 255, 255)))
                            .border_brush(palette.border_subtle_brush())
                            .border_thickness(1.0)
                            .corner_radius(10.0)
                            .horizontal_alignment(HorizontalAlignment::Center)
                            .content(
                                ProgressRing::new()
                                    .width(44.0)
                                    .height(44.0)
                                    .is_indeterminate(true)
                                    .is_active(true)
                                    .horizontal_alignment(HorizontalAlignment::Center)
                                    .vertical_alignment(VerticalAlignment::Center),
                            )
                            .into(),
                    );
                    qr_items.push(
                        label(
                            "Đang tạo mã QR đăng nhập…",
                            13.0,
                            palette.secondary(),
                            FontWeight::NORMAL,
                        )
                        .text_alignment(TextAlignment::Center)
                        .into(),
                    );
                }
                QrState::Ready | QrState::Scanned => {
                    let qr_content: View = if let Some(png) = self.qr_png.clone() {
                        let mut image = Image::new()
                            .source_data(png)
                            .width(200.0)
                            .height(200.0)
                            .stretch(Stretch::Uniform);
                        if self.qr_state == QrState::Scanned {
                            image = image.opacity(0.22);
                        }
                        if self.qr_state == QrState::Scanned {
                            Grid::new()
                                .children((
                                    image,
                                    Border::new()
                                        .horizontal_alignment(HorizontalAlignment::Center)
                                        .vertical_alignment(VerticalAlignment::Center)
                                        .content(assets::check_rounded_icon(46.0)),
                                ))
                                .into()
                        } else {
                            image.into()
                        }
                    } else {
                        ProgressRing::new()
                            .width(44.0)
                            .height(44.0)
                            .is_indeterminate(true)
                            .is_active(true)
                            .horizontal_alignment(HorizontalAlignment::Center)
                            .vertical_alignment(VerticalAlignment::Center)
                            .into()
                    };
                    qr_items.push(
                        Border::new()
                            .background(Brush::Solid(Color::rgb(255, 255, 255)))
                            .border_brush(palette.border_subtle_brush())
                            .border_thickness(1.0)
                            .corner_radius(10.0)
                            .padding(Thickness::uniform(12.0))
                            .horizontal_alignment(HorizontalAlignment::Center)
                            .content(qr_content)
                            .into(),
                    );
                    if self.qr_state == QrState::Scanned {
                        qr_items.push(
                            label(
                                &self.qr_status,
                                13.0,
                                Brush::Solid(palette.link),
                                FontWeight::SEMI_BOLD,
                            )
                            .text_wrapping(TextWrapping::Wrap)
                            .text_alignment(TextAlignment::Center)
                            .into(),
                        );
                    } else {
                        let remaining = self
                            .qr_expires_at
                            .map(|at| at.saturating_duration_since(Instant::now()).as_secs())
                            .unwrap_or(self.qr_timeout_secs);
                        qr_items.push(
                            label(
                                "Sử dụng ứng dụng Zalo trên điện thoại để quét mã",
                                13.0,
                                palette.primary(),
                                FontWeight::MEDIUM,
                            )
                            .text_wrapping(TextWrapping::Wrap)
                            .text_alignment(TextAlignment::Center)
                            .into(),
                        );
                        qr_items.push(
                            label(
                                &format!("Mã QR hết hạn sau khoảng {remaining} giây"),
                                11.5,
                                palette.secondary(),
                                FontWeight::NORMAL,
                            )
                            .text_alignment(TextAlignment::Center)
                            .into(),
                        );
                    }
                    qr_items.push(
                        zalo_neutral_button("Tạo mã QR mới", palette)
                            .horizontal_alignment(HorizontalAlignment::Center)
                            .on_click(context.message(Message::RequestQr))
                            .into(),
                    );
                }
                QrState::Failed => {
                    qr_items.push(
                        Border::new()
                            .horizontal_alignment(HorizontalAlignment::Center)
                            .content(assets::zalo_icon(
                                assets::ZaloIcon::Sync,
                                palette.danger,
                                36.0,
                            ))
                            .into(),
                    );
                    qr_items.push(
                        label(
                            &self.qr_status,
                            13.0,
                            palette.danger_brush(),
                            FontWeight::NORMAL,
                        )
                        .text_wrapping(TextWrapping::Wrap)
                        .text_alignment(TextAlignment::Center)
                        .into(),
                    );
                    qr_items.push(
                        zalo_primary_button("Tạo mã QR mới", palette)
                            .horizontal_alignment(HorizontalAlignment::Center)
                            .on_click(context.message(Message::RequestQr))
                            .into(),
                    );
                }
            }
            Border::new()
                .padding(Thickness::new(24.0, 22.0, 24.0, 22.0))
                .content(StackPanel::new().spacing(12.0).children(qr_items))
                .into()
        } else {
            let mut form: Vec<View> = Vec::new();
            let phone_box = TextBox::new()
                .header("Số điện thoại")
                .is_enabled(!self.account_switch_in_flight)
                .text(&self.phone_input)
                .placeholder_text("Nhập số điện thoại")
                .horizontal_alignment(HorizontalAlignment::Stretch)
                .on_text_changed(
                    context.callback(|value: Rc<str>| Message::PhoneChanged(value.to_string())),
                );
            let phone_sender = context.sender();
            let phone_border = Border::new()
                .on_preview_key_down(RoutedCallback::new(move |info: KeyEventInfo| {
                    if info.key == VirtualKey::ENTER {
                        let _ = phone_sender.send(Message::SubmitPassword);
                        return true;
                    }
                    false
                }))
                .content(phone_box);
            form.push(phone_border.into());

            let password_box = PasswordBox::new()
                .header("Mật khẩu")
                .is_enabled(!self.account_switch_in_flight)
                .password(&self.password_input)
                .placeholder_text("Nhập mật khẩu")
                .password_reveal_mode(PasswordRevealMode::Peek)
                .horizontal_alignment(HorizontalAlignment::Stretch)
                .on_password_changed(
                    context.callback(|value: Rc<str>| Message::PasswordChanged(value.to_string())),
                );
            let password_sender = context.sender();
            let password_border = Border::new()
                .on_preview_key_down(RoutedCallback::new(move |info: KeyEventInfo| {
                    if info.key == VirtualKey::ENTER {
                        let _ = password_sender.send(Message::SubmitPassword);
                        return true;
                    }
                    false
                }))
                .content(password_box);
            form.push(password_border.into());

            let can_submit = !self.login_in_progress
                && !self.account_switch_in_flight
                && !self.phone_input.trim().is_empty()
                && !self.password_input.is_empty();
            let mut submit_children: Vec<View> = Vec::new();
            if self.login_in_progress {
                submit_children.push(
                    ProgressRing::new()
                        .width(15.0)
                        .height(15.0)
                        .is_indeterminate(true)
                        .is_active(true)
                        .into(),
                );
            }
            submit_children.push(
                label(
                    "Đăng nhập với mật khẩu",
                    13.5,
                    Brush::Solid(palette.text_on_accent),
                    FontWeight::SEMI_BOLD,
                )
                .into(),
            );
            form.push(
                zalo_primary_button("", palette)
                    .horizontal_alignment(HorizontalAlignment::Stretch)
                    .margin(Thickness::new(0.0, 4.0, 0.0, 0.0))
                    .padding(Thickness::new(14.0, 9.0, 14.0, 9.0))
                    .is_enabled(can_submit)
                    .on_click(context.message(Message::SubmitPassword))
                    .content(
                        StackPanel::new()
                            .orientation(Orientation::Horizontal)
                            .spacing(8.0)
                            .horizontal_alignment(HorizontalAlignment::Center)
                            .children(submit_children),
                    )
                    .into(),
            );
            if !self.login_status_msg.is_empty() {
                form.push(
                    label(
                        &self.login_status_msg,
                        12.5,
                        palette.danger_brush(),
                        FontWeight::NORMAL,
                    )
                    .text_wrapping(TextWrapping::Wrap)
                    .into(),
                );
            }
            Border::new()
                .padding(Thickness::new(24.0, 20.0, 24.0, 22.0))
                .content(StackPanel::new().spacing(12.0).children(form))
                .into()
        };

        items.push(
            Border::new()
                .width(400.0)
                .background(palette.header())
                .border_brush(palette.border_brush())
                .border_thickness(1.0)
                .corner_radius(12.0)
                .content(StackPanel::new().children((card_tabs, card_body)))
                .into(),
        );
        items.push(
            label(
                if qr_selected {
                    "Mã QR được tạo trực tiếp từ máy chủ Zalo và tự động làm mới khi hết hạn."
                } else {
                    "Mật khẩu chỉ được gửi trực tiếp tới máy chủ Zalo và không được lưu trên máy."
                },
                11.5,
                palette.secondary(),
                FontWeight::NORMAL,
            )
            .text_alignment(TextAlignment::Center)
            .text_wrapping(TextWrapping::Wrap)
            .max_width(400.0)
            .into(),
        );

        if let Some(accounts) = self.render_saved_accounts(palette, context) {
            items.push(accounts);
        }
        if let Some(toast) = self.render_banner_toast(palette, context) {
            items.insert(
                0,
                Border::new()
                    .horizontal_alignment(HorizontalAlignment::Center)
                    .content(toast)
                    .into(),
            );
        } else if !self.status_msg.is_empty() {
            items.push(
                label(
                    &self.status_msg,
                    11.5,
                    palette.secondary(),
                    FontWeight::NORMAL,
                )
                .text_wrapping(TextWrapping::Wrap)
                .text_alignment(TextAlignment::Center)
                .into(),
            );
        }

        Border::new()
            .background(palette.bg())
            .horizontal_alignment(HorizontalAlignment::Stretch)
            .vertical_alignment(VerticalAlignment::Stretch)
            .content(
                ScrollViewer::new()
                    .vertical_scroll_bar_visibility(ScrollBarVisibility::Auto)
                    .horizontal_scroll_bar_visibility(ScrollBarVisibility::Disabled)
                    .content(
                        Border::new()
                            .padding(Thickness::uniform(24.0))
                            .min_height((self.window_height - 80.0).max(0.0))
                            .horizontal_alignment(HorizontalAlignment::Stretch)
                            .content(centered_stack(items)),
                    ),
            )
            .into()
    }

    fn render_saved_accounts(
        &self,
        palette: &Palette,
        context: &mut ViewContext<Self>,
    ) -> Option<View> {
        let subtle = zalo_subtle_resources(palette);
        let rows: Vec<View> = self
            .saved_accounts
            .iter()
            .filter(|account| !account.is_current)
            .map(|account| {
                let avatar_key = account
                    .avatar
                    .as_deref()
                    .and_then(crate::gui::avatar_cache_key);
                let unread_count = self
                    .background_unread
                    .get(&account.uin)
                    .copied()
                    .unwrap_or(0);
                let trailing: View = if unread_count > 0 {
                    StackPanel::new()
                        .grid_column(2)
                        .orientation(Orientation::Horizontal)
                        .spacing(6.0)
                        .vertical_alignment(VerticalAlignment::Center)
                        .children((
                            Border::new()
                                .background(Brush::Solid(palette.badge))
                                .corner_radius(9.0)
                                .padding(Thickness::new(6.0, 1.0, 6.0, 1.0))
                                .content(label(
                                    &if unread_count > 99 {
                                        "99+".to_owned()
                                    } else {
                                        unread_count.to_string()
                                    },
                                    11.0,
                                    Brush::Solid(Color::rgb(255, 255, 255)),
                                    FontWeight::SEMI_BOLD,
                                )),
                            assets::zalo_icon(
                                assets::ZaloIcon::ChevronRightLine,
                                palette.text_secondary,
                                12.0,
                            ),
                        ))
                        .into()
                } else {
                    Border::new()
                        .grid_column(2)
                        .vertical_alignment(VerticalAlignment::Center)
                        .content(assets::zalo_icon(
                            assets::ZaloIcon::ChevronRightLine,
                            palette.text_secondary,
                            12.0,
                        ))
                        .into()
                };
                Button::new()
                    .style(ButtonStyle::Subtle)
                    .resource_overrides(subtle.clone())
                    .horizontal_alignment(HorizontalAlignment::Stretch)
                    .horizontal_content_alignment(HorizontalAlignment::Stretch)
                    .padding(Thickness::new(12.0, 8.0, 12.0, 8.0))
                    .is_enabled(!self.account_switch_in_flight && !self.login_in_progress)
                    .content(
                        Grid::new()
                            .columns([GridLength::Auto, GridLength::STAR, GridLength::Auto])
                            .column_spacing(10.0)
                            .children((
                                self.render_avatar(
                                    avatar_key.as_deref(),
                                    &account.display_name,
                                    34.0,
                                    palette,
                                ),
                                StackPanel::new()
                                    .grid_column(1)
                                    .spacing(1.0)
                                    .vertical_alignment(VerticalAlignment::Center)
                                    .children((
                                        label(
                                            &account.display_name,
                                            13.5,
                                            palette.primary(),
                                            FontWeight::MEDIUM,
                                        )
                                        .max_lines(1)
                                        .text_trimming(TextTrimming::CharacterEllipsis),
                                        label(
                                            &format!("Zalo ID: {}", account.uin),
                                            11.0,
                                            palette.secondary(),
                                            FontWeight::NORMAL,
                                        )
                                        .max_lines(1)
                                        .text_trimming(TextTrimming::CharacterEllipsis),
                                    )),
                                trailing,
                            )),
                    )
                    .on_click(context.message(Message::SwitchAccount(account.uin.clone())))
                    .into()
            })
            .collect();
        if rows.is_empty() {
            return None;
        }
        let list = ScrollViewer::new()
            .max_height(180.0)
            .horizontal_scroll_bar_visibility(ScrollBarVisibility::Disabled)
            .vertical_scroll_bar_visibility(ScrollBarVisibility::Auto)
            .content(StackPanel::new().spacing(2.0).children(rows));
        Some(if self.is_logged_in {
            settings_section("Chuyển tài khoản", vec![list.into()], palette)
        } else {
            card(
                vec![
                    label(
                        "Tài khoản đã lưu",
                        13.5,
                        palette.primary(),
                        FontWeight::SEMI_BOLD,
                    )
                    .into(),
                    list.into(),
                ],
                palette,
                400.0,
            )
            .into()
        })
    }

    pub(super) fn render_account_switch(&self, palette: &Palette) -> View {
        Border::new()
            .background(palette.bg())
            .content(centered_stack(vec![
                Border::new()
                    .horizontal_alignment(HorizontalAlignment::Center)
                    .content(assets::user_switch_illustration(palette, 56.0))
                    .into(),
                ProgressRing::new()
                    .width(32.0)
                    .height(32.0)
                    .is_active(true)
                    .horizontal_alignment(HorizontalAlignment::Center)
                    .into(),
                label(
                    "Đang mở tài khoản đã lưu…",
                    14.0,
                    palette.primary(),
                    FontWeight::NORMAL,
                )
                .into(),
            ]))
            .into()
    }

    pub(super) fn render_title_bar(
        &self,
        palette: &Palette,
        context: &mut ViewContext<Self>,
    ) -> Border {
        let show_rail = self.is_logged_in && !self.app_locked && !self.account_switch_in_flight;
        let title = if show_rail && !self.user_name.trim().is_empty() {
            format!("Zaslop - {}", self.user_name.trim())
        } else {
            "Zaslop".to_owned()
        };
        let bar = TitleBar::new().height(32.0);
        let mut right_items: Vec<View> = Vec::new();
        if show_rail && self.app_lock_config.enabled {
            right_items.push(
                zalo_icon_button(
                    assets::ZaloIcon::Lock,
                    13.0,
                    palette.text_secondary,
                    palette,
                )
                .width(28.0)
                .height(26.0)
                .padding(0.0)
                .horizontal_alignment(HorizontalAlignment::Right)
                .vertical_alignment(VerticalAlignment::Center)
                .margin(Thickness::new(0.0, 0.0, CAPTION_BUTTONS_WIDTH + 6.0, 0.0))
                .automation_name("Khóa ứng dụng")
                .on_click(context.message(Message::LockSettings(lock::LockSettingsAction::LockNow)))
                .tooltip("Khóa ứng dụng (Ctrl+L)"),
            );
        }
        let content: View = if show_rail {
            let mut right_children =
                vec![
                    label(&title, 13.0, palette.primary(), FontWeight::SEMI_BOLD)
                        .vertical_alignment(VerticalAlignment::Center)
                        .text_trimming(TextTrimming::CharacterEllipsis)
                        .max_lines(1)
                        .is_hit_test_visible(false)
                        .margin(Thickness::new(14.0, 0.0, CAPTION_BUTTONS_WIDTH + 38.0, 0.0))
                        .into(),
                ];
            right_children.extend(right_items);
            Grid::new()
                .columns([GridLength::Pixel(RAIL_WIDTH), GridLength::STAR])
                .children((
                    Border::new()
                        .grid_column(0)
                        .background(palette.nav_rail_bg)
                        .content(
                            Border::new()
                                .horizontal_alignment(HorizontalAlignment::Center)
                                .vertical_alignment(VerticalAlignment::Center)
                                .is_hit_test_visible(false)
                                .content(assets::zalo_logo_mark(20.0)),
                        ),
                    Border::new()
                        .grid_column(1)
                        .background(palette.chrome_bg)
                        .border_brush(palette.border_subtle_brush())
                        .border_thickness(Thickness::new(0.0, 0.0, 0.0, 1.0))
                        .content(Grid::new().children(right_children)),
                ))
                .into()
        } else {
            let header_title = Grid::new()
                .columns([GridLength::Auto, GridLength::STAR])
                .column_spacing(8.0)
                .vertical_alignment(VerticalAlignment::Center)
                .margin(Thickness::new(12.0, 0.0, CAPTION_BUTTONS_WIDTH, 0.0))
                .is_hit_test_visible(false)
                .children((
                    assets::zalo_logo_mark(18.0),
                    label(&title, 13.0, palette.primary(), FontWeight::SEMI_BOLD)
                        .grid_column(1)
                        .vertical_alignment(VerticalAlignment::Center)
                        .text_trimming(TextTrimming::CharacterEllipsis)
                        .max_lines(1),
                ));
            Border::new()
                .background(palette.chrome_bg)
                .border_brush(palette.border_subtle_brush())
                .border_thickness(Thickness::new(0.0, 0.0, 0.0, 1.0))
                .content(header_title)
                .into()
        };
        Border::new().content(Grid::new().children((content, bar)))
    }

    fn render_navigation_rail(&self, palette: &Palette, context: &mut ViewContext<Self>) -> Border {
        use social::Workspace;

        let total_unread: usize = self
            .threads
            .iter()
            .filter(|t| {
                !t.presentation.hidden
                    && !self.settings.hidden_threads.contains(&t.id)
                    && !(t.presentation.muted || t.unread.muted)
            })
            .map(|t| t.unread.count())
            .sum();
        let cloud_thread_id = self
            .threads
            .iter()
            .find(|t| crate::chat::is_cloud_thread(t, &self.user_uin))
            .map(|t| t.id.clone());

        let nav = |context: &mut ViewContext<Self>,
                   workspace,
                   line_icon,
                   filled_icon,
                   icon_size,
                   name: &'static str,
                   badge_count: usize| {
            let active = self.social.workspace == workspace;
            let icon = if active { filled_icon } else { line_icon };
            let color = if active {
                palette.nav_rail_icon_active
            } else {
                palette.nav_rail_icon
            };
            let btn = zalo_rail_icon_button(icon, icon_size, color, palette)
                .width(44.0)
                .height(44.0)
                .horizontal_alignment(HorizontalAlignment::Center)
                .automation_name(name)
                .on_click(context.message(Message::WorkspaceSelected(workspace)))
                .tooltip(name);
            let inner: View = if badge_count > 0 {
                let badge_text = if badge_count > 99 {
                    "99+".to_string()
                } else {
                    badge_count.to_string()
                };
                Grid::new()
                    .width(44.0)
                    .height(44.0)
                    .horizontal_alignment(HorizontalAlignment::Center)
                    .children((
                        btn,
                        Border::new()
                            .background(palette.badge)
                            .border_brush(palette.nav_rail_bg)
                            .border_thickness(1.5)
                            .corner_radius(10.0)
                            .min_width(18.0)
                            .height(18.0)
                            .padding(Thickness::new(4.0, 0.0, 4.0, 0.0))
                            .margin(Thickness::new(0.0, 2.0, 2.0, 0.0))
                            .horizontal_alignment(HorizontalAlignment::Right)
                            .vertical_alignment(VerticalAlignment::Top)
                            .is_hit_test_visible(false)
                            .content(
                                TextBlock::new()
                                    .text(badge_text)
                                    .font_size(10.5)
                                    .font_weight(FontWeight::BOLD)
                                    .foreground(Brush::Solid(Color::rgb(255, 255, 255)))
                                    .horizontal_alignment(HorizontalAlignment::Center)
                                    .vertical_alignment(VerticalAlignment::Center),
                            ),
                    ))
                    .into()
            } else {
                btn.into()
            };
            Border::new()
                .width(44.0)
                .height(44.0)
                .horizontal_alignment(HorizontalAlignment::Center)
                .background(if active {
                    palette.nav_rail_selected
                } else {
                    Color::transparent()
                })
                .corner_radius(8.0)
                .content(inner)
        };
        let own_avatar_key = self.user_avatar_key();
        let avatar_display_name = if self.user_name.trim().is_empty() {
            "Tài khoản Zalo"
        } else {
            self.user_name.trim()
        };
        let avatar_menu_subtle = zalo_subtle_resources(palette);
        let avatar_menu_btn =
            |text: &str, key: &'static str, ctx: &mut ViewContext<Self>| -> View {
                Button::new()
                    .style(ButtonStyle::Subtle)
                    .resource_overrides(avatar_menu_subtle.clone())
                    .horizontal_alignment(HorizontalAlignment::Stretch)
                    .horizontal_content_alignment(HorizontalAlignment::Left)
                    .padding(Thickness::new(16.0, 0.0, 16.0, 0.0))
                    .height(38.0)
                    .automation_name(text)
                    .on_click(ctx.message(Message::AccountMenu(key.into())))
                    .content(
                        label(text, 13.5, palette.primary(), FontWeight::NORMAL)
                            .vertical_alignment(VerticalAlignment::Center),
                    )
                    .into()
            };
        let avatar_menu_flyout = Flyout::rich(
            Border::new()
                .pointer_cursor(InputSystemCursorShape::Hand)
                .allow_focus_on_interaction(false)
                .content(
                    StackPanel::new()
                        .width(236.0)
                        .margin(Thickness::new(0.0, 4.0, 0.0, 4.0))
                        .children((
                            Border::new()
                                .padding(Thickness::new(16.0, 10.0, 16.0, 10.0))
                                .content(
                                    label(
                                        avatar_display_name,
                                        16.0,
                                        palette.primary(),
                                        FontWeight::BOLD,
                                    )
                                    .max_lines(1)
                                    .text_trimming(TextTrimming::CharacterEllipsis),
                                ),
                            Border::new()
                                .height(1.0)
                                .margin(Thickness::new(0.0, 2.0, 0.0, 4.0))
                                .background(palette.border_subtle_brush()),
                            avatar_menu_btn("Hồ sơ của bạn", "account", context),
                            avatar_menu_btn("Cài đặt", "settings", context),
                            Border::new()
                                .height(1.0)
                                .margin(Thickness::new(0.0, 4.0, 0.0, 4.0))
                                .background(palette.border_subtle_brush()),
                            avatar_menu_btn("Đăng xuất", "logout", context),
                        )),
                ),
        )
        .placement(FlyoutPlacement::RightEdgeAlignedTop);
        let profile = Button::new()
            .style(ButtonStyle::Subtle)
            .resource_overrides(zalo_rail_resources(palette))
            .width(48.0)
            .height(48.0)
            .min_width(0.0)
            .min_height(0.0)
            .padding(0.0)
            .horizontal_alignment(HorizontalAlignment::Center)
            .automation_name("Tài khoản")
            .content(
                Grid::new().width(46.0).height(46.0).children((
                    self.render_avatar(own_avatar_key.as_deref(), &self.user_name, 42.0, palette)
                        .horizontal_alignment(HorizontalAlignment::Center)
                        .vertical_alignment(VerticalAlignment::Center),
                    Border::new()
                        .width(44.0)
                        .height(44.0)
                        .corner_radius(22.0)
                        .border_brush(if palette.is_dark {
                            palette.border
                        } else {
                            Color::argb(200, 255, 255, 255)
                        })
                        .border_thickness(1.5)
                        .horizontal_alignment(HorizontalAlignment::Center)
                        .vertical_alignment(VerticalAlignment::Center)
                        .is_hit_test_visible(false),
                    Border::new()
                        .width(12.0)
                        .height(12.0)
                        .corner_radius(6.0)
                        .background(palette.success)
                        .border_brush(palette.nav_rail_bg)
                        .border_thickness(2.0)
                        .horizontal_alignment(HorizontalAlignment::Right)
                        .vertical_alignment(VerticalAlignment::Bottom)
                        .is_hit_test_visible(false),
                )),
            )
            .margin(Thickness::new(0.0, 0.0, 0.0, 4.0))
            .flyout_with(avatar_menu_flyout)
            .tooltip("Tài khoản");
        let lang = crate::gui::UiLang::from_setting(&self.settings.language);
        let is_en = self.settings.language.eq_ignore_ascii_case("english");
        let account_entries = [
            PopupEntry::item(
                "account",
                lang.pick("Thông tin tài khoản", "Account information"),
                Some(assets::ZaloIcon::User),
            ),
            PopupEntry::item(
                "settings",
                lang.pick("Cài đặt", "Settings"),
                Some(assets::ZaloIcon::Settings),
            ),
            PopupEntry::separator(),
            PopupEntry::submenu(
                "data",
                lang.pick("Dữ liệu", "Data"),
                Some(assets::ZaloIcon::Storage),
                vec![
                    PopupEntry::item(
                        "data_sync",
                        "Đồng bộ tin nhắn…",
                        Some(assets::ZaloIcon::Sync),
                    ),
                    PopupEntry::item(
                        "data_refresh",
                        "Đồng bộ lại hội thoại",
                        Some(assets::ZaloIcon::Sync),
                    ),
                    PopupEntry::item(
                        "data_downloads",
                        "Mở thư mục tải xuống",
                        Some(assets::ZaloIcon::Download),
                    ),
                    PopupEntry::item(
                        "data_choose",
                        "Chọn thư mục tải xuống",
                        Some(assets::ZaloIcon::Attach),
                    ),
                    PopupEntry::separator(),
                    PopupEntry::destructive(
                        "data_wipe",
                        "Xóa dữ liệu cục bộ",
                        Some(assets::ZaloIcon::Trash),
                    ),
                ],
            ),
            PopupEntry::submenu(
                "lang",
                lang.pick("Ngôn ngữ", "Language"),
                Some(assets::ZaloIcon::Language),
                vec![
                    PopupEntry::item(
                        "lang_vi",
                        "Tiếng Việt",
                        (!is_en).then_some(assets::ZaloIcon::Check),
                    ),
                    PopupEntry::item(
                        "lang_en",
                        "English",
                        is_en.then_some(assets::ZaloIcon::Check),
                    ),
                ],
            ),
            PopupEntry::submenu(
                "support",
                lang.pick("Hỗ trợ", "Help"),
                Some(assets::ZaloIcon::Help),
                vec![
                    PopupEntry::item(
                        "support_updates",
                        "Kiểm tra cập nhật",
                        Some(assets::ZaloIcon::Sync),
                    ),
                    PopupEntry::item(
                        "support_about",
                        "Giới thiệu Zaslop",
                        Some(assets::ZaloIcon::Info),
                    ),
                ],
            ),
            PopupEntry::separator(),
            PopupEntry::destructive(
                "logout",
                lang.pick("Đăng xuất", "Log out"),
                Some(assets::ZaloIcon::Logout),
            ),
            PopupEntry::item(
                "quit",
                lang.pick("Thoát", "Quit"),
                Some(assets::ZaloIcon::Close),
            ),
        ];
        let settings = zalo_rail_icon_button(
            if self.settings_open {
                assets::ZaloIcon::NavSettingsFilled
            } else {
                assets::ZaloIcon::NavSettingsLine
            },
            26.0,
            if self.settings_open {
                palette.nav_rail_icon_active
            } else {
                palette.nav_rail_icon
            },
            palette,
        )
        .width(44.0)
        .height(44.0)
        .horizontal_alignment(HorizontalAlignment::Center)
        .automation_name("Cài đặt")
        .element_ref(&self.settings_gear_ref)
        .menu(native_menu(
            &account_entries,
            context,
            Rc::new(Message::AccountMenu),
        ))
        .tooltip("Cài đặt");
        let mut bottom_items: Vec<KeyedView> = Vec::new();
        if let Some(cloud_id) = cloud_thread_id {
            let cloud_active = self.social.workspace == Workspace::Chat
                && self.selected_thread_id.as_deref() == Some(cloud_id.as_str());
            let cloud_icon = if cloud_active {
                assets::ZaloIcon::CloudFilled
            } else {
                assets::ZaloIcon::CloudLine
            };
            let cloud_color = if cloud_active {
                palette.nav_rail_icon_active
            } else {
                palette.nav_rail_icon
            };
            bottom_items.push(keyed(
                "cloud",
                Border::new()
                    .width(44.0)
                    .height(44.0)
                    .horizontal_alignment(HorizontalAlignment::Center)
                    .background(if cloud_active {
                        palette.nav_rail_selected
                    } else {
                        Color::transparent()
                    })
                    .corner_radius(8.0)
                    .content(
                        zalo_rail_icon_button(cloud_icon, 24.0, cloud_color, palette)
                            .width(44.0)
                            .height(44.0)
                            .automation_name(MY_DOCUMENTS)
                            .on_click(context.message(Message::SelectThread(cloud_id)))
                            .tooltip(MY_DOCUMENTS),
                    ),
            ));
        }
        bottom_items.push(keyed("sync", {
            let phone_busy = sync::is_phone_sync_running();
            let group_busy = sync::is_group_sync_running();
            let (has_err, has_warn) =
                crate::gui::sync_report_has_issue(self.sync.phone_last_report.as_ref());
            let sync_color = if phone_busy || group_busy {
                if palette.is_dark {
                    palette.link
                } else {
                    Color::rgb(255, 255, 255)
                }
            } else if has_err {
                Color::rgb(255, 160, 160)
            } else if has_warn {
                Color::rgb(255, 224, 120)
            } else {
                palette.nav_rail_icon
            };
            let live_snap = crate::sync_state::SyncSessionRegistry::global()
                .active_sync_id()
                .and_then(|sid| crate::sync_state::SyncSessionRegistry::global().snapshot(&sid));
            let sync_tip = crate::gui::sync_sidebar_tooltip(
                phone_busy,
                group_busy,
                self.sync.phone_progress,
                &self.sync.phone_status,
                live_snap.as_ref(),
                self.sync.phone_last_report.as_ref(),
            );
            let active = self.settings_open && self.settings_category == 3;
            Border::new()
                .width(44.0)
                .height(44.0)
                .horizontal_alignment(HorizontalAlignment::Center)
                .background(if active {
                    palette.nav_rail_selected
                } else {
                    Color::transparent()
                })
                .corner_radius(8.0)
                .content(
                    zalo_rail_icon_button(assets::ZaloIcon::Sync, 22.0, sync_color, palette)
                        .width(44.0)
                        .height(44.0)
                        .automation_name("Đồng bộ tin nhắn")
                        .on_click(context.message(Message::Sync(sync::Action::OpenSettings)))
                        .tooltip(sync_tip.as_str()),
                )
        }));
        if self.dev_mode {
            bottom_items.push(keyed("devtools", {
                let active = self.social.workspace == social::Workspace::DevTools;
                let color = if active {
                    palette.nav_rail_icon_active
                } else {
                    palette.nav_rail_icon
                };
                Border::new()
                    .width(44.0)
                    .height(44.0)
                    .horizontal_alignment(HorizontalAlignment::Center)
                    .background(if active {
                        palette.nav_rail_selected
                    } else {
                        Color::transparent()
                    })
                    .corner_radius(8.0)
                    .content(
                        zalo_rail_icon_button(assets::ZaloIcon::Tools, 21.0, color, palette)
                            .width(44.0)
                            .height(44.0)
                            .automation_name(lang.pick("Công cụ nhà phát triển", "DevTools"))
                            .on_click(
                                context.message(Message::WorkspaceSelected(
                                    social::Workspace::DevTools,
                                )),
                            )
                            .tooltip(lang.pick("Công cụ nhà phát triển", "DevTools")),
                    )
            }));
        }
        bottom_items.push(keyed("settings", settings));

        Border::new()
            .background(palette.nav_rail_bg)
            .padding(Thickness::new(6.0, 8.0, 6.0, 8.0))
            .pointer_cursor(InputSystemCursorShape::Hand)
            .allow_focus_on_interaction(false)
            .content(
                Grid::new()
                    .rows([GridLength::Auto, GridLength::STAR, GridLength::Auto])
                    .children((
                        StackPanel::new().spacing(4.0).keyed_children([
                            keyed(format!("avatar-{}", self.account_popup_revision), profile),
                            keyed(
                                "nav-chat",
                                nav(
                                    context,
                                    Workspace::Chat,
                                    assets::ZaloIcon::TabChatLine,
                                    assets::ZaloIcon::TabChatFilled,
                                    27.0,
                                    lang.pick("Tin nhắn", "Messages"),
                                    total_unread,
                                ),
                            ),
                            keyed(
                                "nav-contacts",
                                nav(
                                    context,
                                    Workspace::Contacts,
                                    assets::ZaloIcon::TabContactsLine,
                                    assets::ZaloIcon::TabContactsFilled,
                                    27.0,
                                    lang.pick("Danh bạ", "Contacts"),
                                    0,
                                ),
                            ),
                            keyed(
                                "nav-timeline",
                                nav(
                                    context,
                                    Workspace::Timeline,
                                    assets::ZaloIcon::Clock,
                                    assets::ZaloIcon::ClockFilled,
                                    26.0,
                                    lang.pick("Nhật ký", "Timeline"),
                                    0,
                                ),
                            ),
                            keyed(
                                "nav-tools",
                                nav(
                                    context,
                                    Workspace::ChatTools,
                                    assets::ZaloIcon::NavTodoLine,
                                    assets::ZaloIcon::TodoFilled,
                                    26.0,
                                    lang.pick("Đã lưu & Hẹn giờ", "Saved & Scheduled"),
                                    0,
                                ),
                            ),
                            keyed(
                                "nav-search",
                                nav(
                                    context,
                                    Workspace::Search,
                                    assets::ZaloIcon::Search,
                                    assets::ZaloIcon::Search,
                                    25.0,
                                    lang.pick("Tìm tin nhắn", "Search messages"),
                                    0,
                                ),
                            ),
                        ]),
                        StackPanel::new().grid_row(2).spacing(4.0).children((
                            Border::new()
                                .height(1.0)
                                .margin(Thickness::new(8.0, 0.0, 8.0, 2.0))
                                .background(palette.nav_rail_divider),
                            StackPanel::new().spacing(4.0).keyed_children(bottom_items),
                        )),
                    )),
            )
    }

    pub(super) fn render_workspace(
        &self,
        palette: &Palette,
        context: &mut ViewContext<Self>,
    ) -> View {
        let offline_slot = if let Some(offline_bar) = self.render_offline_bar(palette, context) {
            Border::new().grid_row(0).content(offline_bar)
        } else {
            Border::new().grid_row(0)
        };
        let sidebar_width = self.effective_sidebar_width();
        let dragging = self.sidebar_resize_drag.is_some();
        let highlight = dragging || self.sidebar_resize_hovered;
        let inner_bar = Border::new()
            .width(2.0)
            .horizontal_alignment(HorizontalAlignment::Center)
            .vertical_alignment(VerticalAlignment::Stretch)
            .background(if dragging {
                Brush::Solid(palette.accent)
            } else if highlight {
                Brush::Solid(palette.link)
            } else {
                Brush::Solid(Color::transparent())
            })
            .opacity(if dragging {
                1.0
            } else if highlight {
                0.65
            } else {
                0.0
            })
            .opacity_transition(Duration::from_millis(120))
            .is_hit_test_visible(false);
        let sidebar_resizer = Border::new()
            .grid_column(1)
            .width(7.0)
            .margin(Thickness::new(0.0, 0.0, -3.0, 0.0))
            .horizontal_alignment(HorizontalAlignment::Right)
            .vertical_alignment(VerticalAlignment::Stretch)
            .background(Color::transparent())
            .pointer_cursor(InputSystemCursorShape::SizeWestEast)
            .capture_pointer_on_press(true)
            .allow_focus_on_interaction(false)
            .automation_name("Thay đổi độ rộng danh sách hội thoại")
            .on_pointer_entered(
                context.callback(|_: PointerEventInfo| Message::SidebarResizeHover(true)),
            )
            .on_pointer_exited(
                context.callback(|_: PointerEventInfo| Message::SidebarResizeHover(false)),
            )
            .on_pointer_pressed(context.callback(Message::SidebarResizeStart))
            .on_pointer_moved(context.callback(Message::SidebarResizeMove))
            .on_pointer_released(
                context.callback(|_: PointerEventInfo| Message::SidebarResizeEnd),
            )
            .on_pointer_capture_lost(context.message(Message::SidebarResizeEnd))
            .on_pointer_canceled(context.message(Message::SidebarResizeEnd))
            .on_double_tapped(context.message(Message::SidebarResizeReset))
            .content(inner_bar)
            .tooltip("Kéo để đổi độ rộng • Nhấp đúp để đặt lại");
        let body: View = Grid::new()
            .grid_row(1)
            .columns([
                GridLength::Pixel(RAIL_WIDTH),
                GridLength::Pixel(sidebar_width),
                GridLength::STAR,
            ])
            .keyed_children([
                keyed("rail", self.render_navigation_rail(palette, context)),
                keyed(
                    "sidebar",
                    self.render_sidebar(palette, context).grid_column(1),
                ),
                keyed(
                    format!("main-{:?}", self.social.workspace),
                    Border::new()
                        .grid_column(2)
                        .horizontal_alignment(HorizontalAlignment::Stretch)
                        .vertical_alignment(VerticalAlignment::Stretch)
                        .content(match self.social.workspace {
                            social::Workspace::Chat => self.render_chat_area(palette, context),
                            social::Workspace::Contacts => self.render_contacts(palette, context),
                            social::Workspace::Timeline => self.render_timeline(palette, context),
                            social::Workspace::ChatTools => self.render_chat_tools(palette, context),
                            social::Workspace::Search => {
                                self.render_message_search(palette, context)
                            }
                            social::Workspace::DevTools => self.render_devtools(palette, context),
                        }),
                ),
                keyed("sidebar-resizer", sidebar_resizer),
            ])
            .into();
        let workspace = Grid::new()
            .rows([GridLength::Auto, GridLength::STAR])
            .background(palette.bg())
            .horizontal_alignment(HorizontalAlignment::Stretch)
            .vertical_alignment(VerticalAlignment::Stretch)
            .children((offline_slot, body));
        let toast_slot = if let Some(toast) = self.render_banner_toast(palette, context) {
            Border::new()
                .horizontal_alignment(HorizontalAlignment::Center)
                .vertical_alignment(VerticalAlignment::Bottom)
                .margin(Thickness::new(RAIL_WIDTH + sidebar_width, 0.0, 0.0, 74.0))
                .content(toast)
        } else {
            Border::new().is_hit_test_visible(false)
        };
        Grid::new()
            .horizontal_alignment(HorizontalAlignment::Stretch)
            .vertical_alignment(VerticalAlignment::Stretch)
            .children((workspace, toast_slot))
            .into()
    }

    fn render_sidebar(&self, palette: &Palette, context: &mut ViewContext<Self>) -> Border {
        let search_right_pad = if self.search_query.is_empty() {
            8.0
        } else {
            28.0
        };
        let mut search_overlays: Vec<View> =
            vec![
                Button::new()
                    .style(ButtonStyle::Subtle)
                    .resource_overrides(flat_textbox_resources())
                    .padding(Thickness::uniform(0.0))
                    .min_width(0.0)
                    .min_height(0.0)
                    .background(Color::transparent())
                    .horizontal_alignment(HorizontalAlignment::Stretch)
                    .horizontal_content_alignment(HorizontalAlignment::Stretch)
                    .vertical_content_alignment(VerticalAlignment::Center)
                    .content(
                        TextBox::new()
                            .text(&self.search_query)
                            .automation_name("Tìm kiếm hội thoại")
                            .placeholder_text("Tìm kiếm")
                            .background(Color::transparent())
                            .border_brush(Color::transparent())
                            .border_thickness(0.0)
                            .corner_radius(0.0)
                            .padding(Thickness::new(34.0, 5.0, search_right_pad, 5.0))
                            .vertical_alignment(VerticalAlignment::Center)
                            .on_text_changed(context.callback(|value: Rc<str>| {
                                Message::SearchChanged(value.to_string())
                            })),
                    )
                    .into(),
                Border::new()
                    .margin(Thickness::new(10.0, 0.0, 0.0, 0.0))
                    .horizontal_alignment(HorizontalAlignment::Left)
                    .vertical_alignment(VerticalAlignment::Center)
                    .is_hit_test_visible(false)
                    .content(assets::zalo_icon(
                        assets::ZaloIcon::Search,
                        palette.text_secondary,
                        16.0,
                    ))
                    .into(),
            ];
        if !self.search_query.is_empty() {
            search_overlays.push(
                Border::new()
                    .margin(Thickness::new(0.0, 0.0, 4.0, 0.0))
                    .horizontal_alignment(HorizontalAlignment::Right)
                    .vertical_alignment(VerticalAlignment::Center)
                    .pointer_cursor(InputSystemCursorShape::Hand)
                    .allow_focus_on_interaction(false)
                    .content(
                        zalo_icon_button(
                            assets::ZaloIcon::Close,
                            12.5,
                            palette.text_secondary,
                            palette,
                        )
                        .width(24.0)
                        .height(24.0)
                        .padding(0.0)
                        .automation_name("Xóa từ khóa tìm kiếm")
                        .on_click(context.message(Message::SearchChanged(String::new())))
                        .tooltip("Xóa từ khóa"),
                    )
                    .into(),
            );
        }
        let search_box = Grid::new()
            .columns([GridLength::STAR, GridLength::Auto, GridLength::Auto])
            .column_spacing(4.0)
            .children((
                Border::new()
                    .background(palette.input_bg)
                    .corner_radius(6.0)
                    .min_height(36.0)
                    .content(Grid::new().children(search_overlays)),
                Border::new()
                    .grid_column(1)
                    .pointer_cursor(InputSystemCursorShape::Hand)
                    .allow_focus_on_interaction(false)
                    .content(
                        zalo_icon_button(
                            assets::ZaloIcon::AddUser,
                            21.0,
                            palette.text_primary,
                            palette,
                        )
                        .width(36.0)
                        .height(36.0)
                        .padding(0.0)
                        .automation_name("Tìm người qua số điện thoại")
                        .on_click(
                            context
                                .message(Message::WorkspaceSelected(social::Workspace::Contacts)),
                        )
                        .tooltip("Thêm bạn qua số điện thoại"),
                    ),
                Border::new()
                    .grid_column(2)
                    .pointer_cursor(InputSystemCursorShape::Hand)
                    .allow_focus_on_interaction(false)
                    .content(
                        zalo_icon_button(
                            assets::ZaloIcon::Sync,
                            20.0,
                            palette.text_primary,
                            palette,
                        )
                        .width(36.0)
                        .height(36.0)
                        .padding(0.0)
                        .automation_name("Làm mới hội thoại")
                        .on_click(context.message(Message::RefreshThreads))
                        .tooltip("Làm mới hội thoại"),
                    ),
            ));
        let compact_sidebar = self.effective_sidebar_width() < 296.0;
        let tab_h_pad = if compact_sidebar { 2.0 } else { 4.0 };
        let filter_button = |text: &str, filter: ThreadFilter, active: bool| -> Button {
            Button::new()
                .style(ButtonStyle::Subtle)
                .resource_overrides(transparent_button_resources())
                .automation_name(text)
                .padding(0.0)
                .min_width(0.0)
                .on_click(context.message(Message::FilterChanged(filter)))
                .content(
                    Border::new()
                        .border_brush(if active {
                            Brush::Solid(palette.link)
                        } else {
                            Color::transparent().into()
                        })
                        .border_thickness(Thickness::new(0.0, 0.0, 0.0, 2.0))
                        .padding(Thickness::new(tab_h_pad, 6.0, tab_h_pad, 8.0))
                        .content(label(
                            text,
                            14.0,
                            if active {
                                Brush::Solid(palette.link)
                            } else {
                                palette.secondary()
                            },
                            if active {
                                FontWeight::SEMI_BOLD
                            } else {
                                FontWeight::MEDIUM
                            },
                        )),
                )
        };
        let lang = crate::gui::UiLang::from_setting(&self.settings.language);
        let filter_left_tabs = if self.settings.split_priority_inbox {
            StackPanel::new()
                .orientation(Orientation::Horizontal)
                .spacing(if compact_sidebar { 6.0 } else { 10.0 })
                .children((
                    filter_button(
                        lang.pick("Ưu tiên", "Priority"),
                        ThreadFilter::All,
                        self.thread_filter == ThreadFilter::All
                            && self.selected_label_ids.is_empty(),
                    ),
                    filter_button(
                        lang.pick("Khác", "Other"),
                        ThreadFilter::Other,
                        self.thread_filter == ThreadFilter::Other,
                    ),
                ))
        } else {
            StackPanel::new()
                .orientation(Orientation::Horizontal)
                .spacing(if compact_sidebar { 6.0 } else { 12.0 })
                .children((
                    filter_button(
                        lang.pick("Tất cả", "All"),
                        ThreadFilter::All,
                        self.thread_filter == ThreadFilter::All
                            && self.selected_label_ids.is_empty(),
                    ),
                    filter_button(
                        lang.pick("Chưa đọc", "Unread"),
                        ThreadFilter::Unread,
                        self.thread_filter == ThreadFilter::Unread,
                    ),
                ))
        };
        let label_filter_active = !self.selected_label_ids.is_empty()
            || matches!(
                self.thread_filter,
                ThreadFilter::Personal | ThreadFilter::Group | ThreadFilter::Strangers
            );
        let label_trigger_text: String = if self.selected_label_ids.len() == 1 {
            self.selected_label_ids
                .iter()
                .next()
                .and_then(|id| self.conversation_labels.iter().find(|lbl| lbl.id == *id))
                .map(|lbl| lbl.text.clone())
                .unwrap_or_else(|| lang.pick("Phân loại", "Labels").to_string())
        } else if self.selected_label_ids.len() > 1 {
            format!(
                "{} {}",
                self.selected_label_ids.len(),
                lang.pick("phân loại", "labels")
            )
        } else {
            match self.thread_filter {
                ThreadFilter::Personal => lang.pick("Cá nhân", "Personal").to_string(),
                ThreadFilter::Group => lang.pick("Nhóm", "Groups").to_string(),
                ThreadFilter::Strangers => lang.pick("Người lạ", "Strangers").to_string(),
                _ => lang.pick("Phân loại", "Labels").to_string(),
            }
        };
        let trigger_fg = if label_filter_active {
            Brush::Solid(palette.accent_tonal_text)
        } else {
            palette.secondary()
        };
        let trigger_fg_color = if label_filter_active {
            palette.accent_tonal_text
        } else {
            palette.text_secondary
        };
        let flyout_row_res = zalo_subtle_resources(palette);
        let radio_row = |text: &str, filter: ThreadFilter, active: bool, ctx: &mut ViewContext<Self>| -> View {
            Button::new()
                .style(ButtonStyle::Subtle)
                .resource_overrides(flyout_row_res.clone())
                .horizontal_alignment(HorizontalAlignment::Stretch)
                .horizontal_content_alignment(HorizontalAlignment::Stretch)
                .padding(Thickness::new(12.0, 7.0, 12.0, 7.0))
                .on_click(ctx.message(Message::FilterChanged(filter)))
                .content(
                    StackPanel::new()
                        .orientation(Orientation::Horizontal)
                        .spacing(10.0)
                        .vertical_alignment(VerticalAlignment::Center)
                        .children((
                            Border::new()
                                .width(16.0)
                                .height(16.0)
                                .corner_radius(8.0)
                                .border_brush(if active {
                                    Brush::Solid(palette.accent)
                                } else {
                                    palette.border_brush()
                                })
                                .border_thickness(if active { 5.0 } else { 1.5 })
                                .vertical_alignment(VerticalAlignment::Center),
                            label(
                                text,
                                13.5,
                                palette.primary(),
                                if active {
                                    FontWeight::SEMI_BOLD
                                } else {
                                    FontWeight::NORMAL
                                },
                            )
                            .vertical_alignment(VerticalAlignment::Center),
                        )),
                )
                .into()
        };
        let mut status_items: Vec<View> = vec![
            Border::new()
                .padding(Thickness::new(12.0, 6.0, 12.0, 4.0))
                .content(label(
                    "Theo trạng thái",
                    12.0,
                    palette.secondary(),
                    FontWeight::SEMI_BOLD,
                ))
                .into(),
            radio_row(
                "Tất cả",
                ThreadFilter::All,
                self.thread_filter == ThreadFilter::All,
                context,
            ),
            radio_row(
                "Chưa đọc",
                ThreadFilter::Unread,
                self.thread_filter == ThreadFilter::Unread,
                context,
            ),
            radio_row(
                "Cá nhân",
                ThreadFilter::Personal,
                self.thread_filter == ThreadFilter::Personal,
                context,
            ),
            radio_row(
                "Nhóm",
                ThreadFilter::Group,
                self.thread_filter == ThreadFilter::Group,
                context,
            ),
            radio_row(
                "Người lạ",
                ThreadFilter::Strangers,
                self.thread_filter == ThreadFilter::Strangers,
                context,
            ),
        ];
        status_items.push(
            Border::new()
                .height(1.0)
                .margin(Thickness::new(0.0, 6.0, 0.0, 6.0))
                .background(palette.border_subtle_brush())
                .into(),
        );
        status_items.push(
            Border::new()
                .padding(Thickness::new(12.0, 2.0, 12.0, 4.0))
                .content(label(
                    "Theo thẻ phân loại",
                    12.0,
                    palette.secondary(),
                    FontWeight::SEMI_BOLD,
                ))
                .into(),
        );
        if self.conversation_labels.is_empty() {
            status_items.push(
                Border::new()
                    .padding(Thickness::new(12.0, 8.0, 12.0, 8.0))
                    .content(label(
                        "Chưa có thẻ phân loại",
                        13.0,
                        palette.secondary(),
                        FontWeight::NORMAL,
                    ))
                    .into(),
            );
        } else {
            let label_rows: Vec<View> = self
                .conversation_labels
                .iter()
                .map(|lbl| {
                    let checked = self.selected_label_ids.contains(&lbl.id);
                    let (r, g, b) = crate::chat::normalize_zalo_label_color_rgb(&lbl.color);
                    let tag_color = Color::rgb(r, g, b);
                    let count = self
                        .threads
                        .iter()
                        .filter(|t| {
                            !self.settings.hidden_threads.contains(&t.id)
                                && !t.presentation.hidden
                                && lbl.contains_thread(&t.id, t.is_group)
                        })
                        .count();
                    let checkbox = Border::new()
                        .width(16.0)
                        .height(16.0)
                        .corner_radius(4.0)
                        .background(if checked {
                            Brush::Solid(palette.accent)
                        } else {
                            Color::transparent().into()
                        })
                        .border_brush(if checked {
                            Brush::Solid(palette.accent)
                        } else {
                            palette.border_brush()
                        })
                        .border_thickness(1.5)
                        .vertical_alignment(VerticalAlignment::Center)
                        .content(if checked {
                            assets::zalo_icon(
                                assets::ZaloIcon::Check,
                                palette.text_on_accent,
                                11.0,
                            )
                        } else {
                            Border::new().into()
                        });
                    Button::new()
                        .style(ButtonStyle::Subtle)
                        .resource_overrides(flyout_row_res.clone())
                        .horizontal_alignment(HorizontalAlignment::Stretch)
                        .horizontal_content_alignment(HorizontalAlignment::Stretch)
                        .padding(Thickness::new(12.0, 7.0, 12.0, 7.0))
                        .on_click(context.message(Message::ToggleLabelFilter(lbl.id)))
                        .content(
                            Grid::new()
                                .columns([
                                    GridLength::Auto,
                                    GridLength::Auto,
                                    GridLength::STAR,
                                    GridLength::Auto,
                                ])
                                .column_spacing(8.0)
                                .children((
                                    checkbox.grid_column(0),
                                    Border::new()
                                        .grid_column(1)
                                        .vertical_alignment(VerticalAlignment::Center)
                                        .content(assets::label_tag_icon(tag_color, 15.0)),
                                    label(
                                        &lbl.text,
                                        13.5,
                                        palette.primary(),
                                        if checked {
                                            FontWeight::SEMI_BOLD
                                        } else {
                                            FontWeight::NORMAL
                                        },
                                    )
                                    .grid_column(2)
                                    .max_lines(1)
                                    .text_trimming(TextTrimming::CharacterEllipsis)
                                    .vertical_alignment(VerticalAlignment::Center),
                                    label(
                                        &count.to_string(),
                                        12.0,
                                        palette.secondary(),
                                        FontWeight::NORMAL,
                                    )
                                    .grid_column(3)
                                    .vertical_alignment(VerticalAlignment::Center),
                                )),
                        )
                        .into()
                })
                .collect();
            status_items.push(
                ScrollViewer::new()
                    .max_height(260.0)
                    .vertical_scroll_bar_visibility(ScrollBarVisibility::Auto)
                    .horizontal_scroll_bar_visibility(ScrollBarVisibility::Disabled)
                    .content(StackPanel::new().spacing(1.0).children(label_rows))
                    .into(),
            );
        }
        status_items.push(
            Border::new()
                .height(1.0)
                .margin(Thickness::new(0.0, 6.0, 0.0, 4.0))
                .background(palette.border_subtle_brush())
                .into(),
        );
        if label_filter_active {
            status_items.push(
                Button::new()
                    .style(ButtonStyle::Subtle)
                    .resource_overrides(flyout_row_res.clone())
                    .horizontal_alignment(HorizontalAlignment::Stretch)
                    .horizontal_content_alignment(HorizontalAlignment::Center)
                    .padding(Thickness::new(12.0, 7.0, 12.0, 7.0))
                    .on_click(context.message(Message::ClearLabelFilters))
                    .content(label(
                        "Bỏ lọc",
                        13.0,
                        Brush::Solid(palette.link),
                        FontWeight::SEMI_BOLD,
                    ))
                    .into(),
            );
        }
        status_items.push(
            Button::new()
                .style(ButtonStyle::Subtle)
                .resource_overrides(flyout_row_res.clone())
                .horizontal_alignment(HorizontalAlignment::Stretch)
                .horizontal_content_alignment(HorizontalAlignment::Center)
                .padding(Thickness::new(12.0, 7.0, 12.0, 7.0))
                .on_click(context.message(Message::RefreshConversationLabels))
                .content(
                    StackPanel::new()
                        .orientation(Orientation::Horizontal)
                        .spacing(6.0)
                        .vertical_alignment(VerticalAlignment::Center)
                        .children((
                            assets::zalo_icon(
                                assets::ZaloIcon::Sync,
                                palette.text_secondary,
                                13.0,
                            ),
                            label(
                                "Đồng bộ lại phân loại",
                                12.5,
                                palette.secondary(),
                                FontWeight::MEDIUM,
                            ),
                        )),
                )
                .into(),
        );
        let label_flyout = Flyout::rich(
            Border::new()
                .pointer_cursor(InputSystemCursorShape::Hand)
                .allow_focus_on_interaction(false)
                .content(
                    StackPanel::new()
                        .width(248.0)
                        .margin(Thickness::new(0.0, 4.0, 0.0, 4.0))
                        .children(status_items),
                ),
        )
        .placement(FlyoutPlacement::BottomEdgeAlignedRight);
        let label_trigger = Button::new()
            .style(ButtonStyle::Subtle)
            .resource_overrides(transparent_button_resources())
            .padding(0.0)
            .min_width(0.0)
            .automation_name("Phân loại")
            .content(
                Border::new()
                    .background(if label_filter_active {
                        Brush::Solid(palette.accent_tonal_bg)
                    } else {
                        Color::transparent().into()
                    })
                    .corner_radius(12.0)
                    .padding(Thickness::new(8.0, 3.0, 6.0, 3.0))
                    .content(
                        StackPanel::new()
                            .orientation(Orientation::Horizontal)
                            .spacing(4.0)
                            .vertical_alignment(VerticalAlignment::Center)
                            .children((
                                label(
                                    &label_trigger_text,
                                    13.0,
                                    trigger_fg,
                                    if label_filter_active {
                                        FontWeight::SEMI_BOLD
                                    } else {
                                        FontWeight::MEDIUM
                                    },
                                )
                                .max_width(if self.effective_sidebar_width() < 268.0 {
                                    56.0
                                } else if compact_sidebar {
                                    86.0
                                } else {
                                    116.0
                                })
                                .max_lines(1)
                                .text_trimming(TextTrimming::CharacterEllipsis)
                                .vertical_alignment(VerticalAlignment::Center),
                                assets::zalo_icon(
                                    assets::ZaloIcon::ChevronDownLine,
                                    trigger_fg_color,
                                    13.0,
                                ),
                            )),
                    ),
            )
            .flyout_with(label_flyout)
            .tooltip("Phân loại hội thoại");
        let mut right_items: Vec<KeyedView> = vec![keyed(
            format!("label-filter-{}", self.label_filter_popup_revision),
            label_trigger,
        )];
        if let Some(warning) = self.connection_warning.as_deref() {
            right_items.push(keyed(
                "net-warning",
                Border::new()
                    .vertical_alignment(VerticalAlignment::Center)
                    .automation_name(warning)
                    .automation_live_setting(AutomationLiveSetting::Polite)
                    .content(assets::network_warning_icon(16.0))
                    .tooltip(warning),
            ));
        }
        let filter_right = StackPanel::new()
            .grid_column(1)
            .orientation(Orientation::Horizontal)
            .spacing(6.0)
            .vertical_alignment(VerticalAlignment::Center)
            .margin(Thickness::new(4.0, 0.0, 0.0, 3.0))
            .keyed_children(right_items);
        let filter_row = Grid::new()
            .columns([GridLength::STAR, GridLength::Auto])
            .children((
                Border::new()
                    .pointer_cursor(InputSystemCursorShape::Hand)
                    .allow_focus_on_interaction(false)
                    .content(filter_left_tabs),
                filter_right,
            ));

        let list_content: View = if let Some(source) = &self.sidebar_source {
            ItemsRepeater::new().virtual_source(source.clone()).into()
        } else if !self.search_query.trim().is_empty() {
            Border::new()
                .padding(Thickness::new(20.0, 36.0, 20.0, 20.0))
                .content(
                    StackPanel::new()
                        .spacing(8.0)
                        .horizontal_alignment(HorizontalAlignment::Center)
                        .children((
                            Border::new()
                                .horizontal_alignment(HorizontalAlignment::Center)
                                .content(assets::search_keyword_empty_illustration(92.0)),
                            label(
                                "Không tìm thấy hội thoại phù hợp",
                                13.0,
                                palette.secondary(),
                                FontWeight::NORMAL,
                            )
                            .text_wrapping(TextWrapping::Wrap)
                            .text_alignment(TextAlignment::Center),
                        )),
                )
                .into()
        } else {
            let (empty_title, empty_sub) = if !self.selected_label_ids.is_empty() {
                (
                    "Không có hội thoại phù hợp",
                    "Thử chọn thẻ phân loại khác hoặc bỏ lọc để xem tất cả.",
                )
            } else if self.thread_filter == ThreadFilter::Unread {
                (
                    "Không có hội thoại chưa đọc",
                    "Tất cả tin nhắn hiện tại đã được xem.",
                )
            } else if self.thread_filter == ThreadFilter::Personal {
                (
                    "Không có hội thoại cá nhân",
                    "Chọn trạng thái khác hoặc bỏ lọc để xem tất cả.",
                )
            } else if self.thread_filter == ThreadFilter::Group {
                (
                    "Không có hội thoại nhóm",
                    "Chọn trạng thái khác hoặc bỏ lọc để xem tất cả.",
                )
            } else {
                (
                    "Chưa có hội thoại nào",
                    "Hội thoại mới sẽ xuất hiện tại đây sau khi đồng bộ.",
                )
            };
            Border::new()
                .padding(Thickness::new(20.0, 36.0, 20.0, 20.0))
                .content(
                    StackPanel::new()
                        .spacing(6.0)
                        .horizontal_alignment(HorizontalAlignment::Center)
                        .children((
                            Border::new()
                                .horizontal_alignment(HorizontalAlignment::Center)
                                .content(assets::conversation_empty_illustration(96.0)),
                            label(empty_title, 13.0, palette.primary(), FontWeight::MEDIUM)
                                .text_wrapping(TextWrapping::Wrap)
                                .text_alignment(TextAlignment::Center),
                            label(empty_sub, 12.0, palette.secondary(), FontWeight::NORMAL)
                                .text_wrapping(TextWrapping::Wrap)
                                .text_alignment(TextAlignment::Center),
                        )),
                )
                .into()
        };
        let list = ScrollViewer::new()
            .grid_row(3)
            .vertical_scroll_bar_visibility(ScrollBarVisibility::Auto)
            .horizontal_scroll_bar_visibility(ScrollBarVisibility::Disabled)
            .content(list_content);

        let folder_bar = self.render_folder_chip_bar(palette, context);
        let hidden_strip = self.render_hidden_matches_strip(palette, context);
        let top_strips = match hidden_strip {
            Some(strip) => StackPanel::new().children((folder_bar, strip)).into(),
            None => folder_bar,
        };
        Border::new()
            .background(palette.sidebar())
            .border_brush(palette.border_brush())
            .border_thickness(Thickness::new(0.0, 0.0, 1.0, 0.0))
            .horizontal_alignment(HorizontalAlignment::Stretch)
            .vertical_alignment(VerticalAlignment::Stretch)
            .content(
                Grid::new()
                    .rows([
                        GridLength::Auto,
                        GridLength::Auto,
                        GridLength::Auto,
                        GridLength::STAR,
                    ])
                    .children((
                        Border::new()
                            .grid_row(0)
                            .padding(Thickness::new(14.0, 16.0, 12.0, 10.0))
                            .content(search_box),
                        Border::new()
                            .grid_row(1)
                            .border_brush(palette.border_subtle_brush())
                            .border_thickness(Thickness::new(0.0, 0.0, 0.0, 1.0))
                            .padding(Thickness::new(14.0, 0.0, 14.0, 0.0))
                            .content(filter_row),
                        Border::new().grid_row(2).content(top_strips),
                        list,
                    )),
            )
    }

    fn render_chat_area(&self, palette: &Palette, context: &mut ViewContext<Self>) -> View {
        let Some(thread) = self.selected_thread() else {
            return Border::new()
                .background(palette.bg())
                .horizontal_alignment(HorizontalAlignment::Stretch)
                .vertical_alignment(VerticalAlignment::Stretch)
                .content(
                    StackPanel::new()
                        .spacing(12.0)
                        .horizontal_alignment(HorizontalAlignment::Center)
                        .vertical_alignment(VerticalAlignment::Center)
                        .margin(Thickness::uniform(24.0))
                        .children((
                            label(
                                "Chào mừng đến với Zaslop!",
                                20.0,
                                palette.primary(),
                                FontWeight::SEMI_BOLD,
                            )
                            .text_alignment(TextAlignment::Center)
                            .horizontal_alignment(HorizontalAlignment::Center),
                            label(
                                "Chọn một cuộc trò chuyện ở danh sách bên trái để xem tin nhắn, gửi tệp và kết nối nhanh trên máy tính.",
                                13.0,
                                palette.secondary(),
                                FontWeight::NORMAL,
                            )
                            .text_alignment(TextAlignment::Center)
                            .text_wrapping(TextWrapping::Wrap)
                            .max_width(420.0)
                            .horizontal_alignment(HorizontalAlignment::Center),
                            assets::welcome_illustration(palette.is_dark),
                        )),
                )
                .into();
        };
        let tid = thread.id.clone();
        let is_group = thread.is_group;
        let is_cloud = crate::chat::is_cloud_thread(thread, &self.user_uin);
        let is_oa = crate::chat::is_oa_or_system_thread(thread);
        let is_stranger =
            !is_group && !is_oa && !is_cloud && thread.presentation.is_friend == Some(false);
        let is_system_zalo = is_oa
            && (thread.id == "0"
                || thread.name.trim().eq_ignore_ascii_case("zalo")
                || thread.name.trim().eq_ignore_ascii_case("zalo oa"));
        let avatar_key = WinUiApp::thread_avatar_key(thread);
        let display_name = self.thread_display_name(thread);
        let typing_uid = self
            .settings
            .show_typing_indicator
            .then(|| {
                self.typing
                    .get(&tid)
                    .filter(|(_, until)| *until > Instant::now())
                    .map(|(uid, _)| uid.as_str())
            })
            .flatten();
        let typing_now = typing_uid.is_some();
        let subtitle: Option<String> = if typing_now {
            Some("Đang nhập…".to_string())
        } else if is_cloud {
            Some("Lưu và đồng bộ dữ liệu giữa các thiết bị".to_owned())
        } else if is_group {
            Some(
                thread
                    .presentation
                    .member_count
                    .map_or_else(|| "Nhóm".to_owned(), |count| format!("{count} thành viên")),
            )
        } else if is_oa {
            Some("Tài khoản chính thức".to_owned())
        } else {
            None
        };

        let mut identity_lines: Vec<View> = if is_stranger {
            vec![Grid::new()
                .columns([GridLength::STAR, GridLength::Auto])
                .column_spacing(6.0)
                .children((
                    label(
                        &display_name,
                        18.0,
                        palette.primary(),
                        FontWeight::SEMI_BOLD,
                    )
                    .grid_column(0)
                    .text_trimming(TextTrimming::CharacterEllipsis)
                    .max_lines(1)
                    .vertical_alignment(VerticalAlignment::Center),
                    Border::new()
                        .grid_column(1)
                        .background(palette.quote_bg)
                        .corner_radius(4.0)
                        .padding(Thickness::new(6.0, 1.0, 6.0, 1.0))
                        .vertical_alignment(VerticalAlignment::Center)
                        .content(label(
                            "Người lạ",
                            11.5,
                            palette.secondary(),
                            FontWeight::MEDIUM,
                        )),
                ))
                .into()]
        } else {
            vec![label(
                &display_name,
                18.0,
                palette.primary(),
                FontWeight::SEMI_BOLD,
            )
            .text_trimming(TextTrimming::CharacterEllipsis)
            .max_lines(1)
            .vertical_alignment(VerticalAlignment::Center)
            .into()]
        };
        if let Some(sub) = subtitle.as_deref() {
            identity_lines.push(
                label(
                    sub,
                    13.5,
                    if typing_now {
                        Brush::Solid(palette.link)
                    } else {
                        palette.secondary()
                    },
                    if typing_now {
                        FontWeight::MEDIUM
                    } else {
                        FontWeight::NORMAL
                    },
                )
                .max_lines(1)
                .text_trimming(TextTrimming::CharacterEllipsis)
                .into(),
            );
        }
        if let Some(badges) = self.render_thread_security_badges(thread, palette) {
            identity_lines.push(badges);
        }
        let identity_click = if is_group {
            Message::InfoSidebar(info_sidebar::Action::OpenMembers)
        } else {
            Message::OpenProfile(tid.clone(), display_name.to_owned())
        };
        let identity_btn = Button::new()
            .style(ButtonStyle::Subtle)
            .resource_overrides(transparent_button_resources())
            .padding(Thickness::uniform(0.0))
            .min_width(0.0)
            .min_height(0.0)
            .horizontal_alignment(HorizontalAlignment::Stretch)
            .horizontal_content_alignment(HorizontalAlignment::Stretch)
            .is_enabled(is_group || (!is_oa && !is_cloud))
            .on_click(context.message(identity_click))
            .content(
                Grid::new()
                    .columns([GridLength::Auto, GridLength::STAR])
                    .column_spacing(10.0)
                    .children((
                        Border::new()
                            .grid_column(0)
                            .vertical_alignment(VerticalAlignment::Center)
                            .content(render_thread_avatar_view(
                                avatar_key.as_deref().and_then(|k| self.images.get(k)),
                                &display_name,
                                48.0,
                                ThreadAvatarStyle {
                                    is_cloud,
                                    is_group,
                                    is_system_zalo,
                                    is_oa,
                                },
                                palette,
                            )),
                        StackPanel::new()
                            .grid_column(1)
                            .spacing(1.0)
                            .vertical_alignment(VerticalAlignment::Center)
                            .children(identity_lines),
                    )),
            );

        let is_pinned = thread.presentation.pinned || self.settings.pinned_threads.contains(&tid);
        let is_muted = thread.presentation.muted || thread.unread.muted;
        let can_load_older = crate::winui::can_load_older_messages(
            thread.messages.len(),
            self.message_window,
            self.history_start_reached.contains(&tid),
        );
        let more_entries = thread_action_entries(is_pinned, is_muted, can_load_older);
        let more_tid = tid.clone();
        let more_menu = native_menu(
            &more_entries,
            context,
            Rc::new(move |key| Message::SidebarRowMenu(more_tid.clone(), key)),
        );

        let mut header_actions: Vec<View> = Vec::new();
        if is_group {
            header_actions.push(
                zalo_icon_button(assets::ZaloIcon::Group, 22.0, palette.text_primary, palette)
                    .width(38.0)
                    .height(38.0)
                    .padding(0.0)
                    .automation_name("Thành viên nhóm")
                    .on_click(
                        context.message(Message::InfoSidebar(info_sidebar::Action::OpenMembers)),
                    )
                    .tooltip("Thành viên nhóm"),
            );
        }
        if self.can_call(thread) {
            let call_enabled = self.call.is_none();
            header_actions.push(
                zalo_icon_button(assets::ZaloIcon::Call, 22.0, palette.text_primary, palette)
                    .width(38.0)
                    .height(38.0)
                    .padding(0.0)
                    .automation_name("Gọi thoại")
                    .is_enabled(call_enabled)
                    .on_click(context.message(Message::StartCall(tid.clone(), false)))
                    .tooltip("Gọi thoại"),
            );
            header_actions.push(
                zalo_icon_button(
                    assets::ZaloIcon::VideoCall,
                    22.0,
                    palette.text_primary,
                    palette,
                )
                .width(38.0)
                .height(38.0)
                .padding(0.0)
                .automation_name("Gọi video")
                .is_enabled(call_enabled)
                .on_click(context.message(Message::StartCall(tid.clone(), true)))
                .tooltip("Gọi video"),
            );
        }
        header_actions.push(
            zalo_icon_button(
                assets::ZaloIcon::Search,
                22.0,
                palette.text_primary,
                palette,
            )
            .width(38.0)
            .height(38.0)
            .padding(0.0)
            .automation_name("Tìm trong hội thoại")
            .on_click(context.message(Message::MessageSearch(
                message_search::Action::OpenThreadSearch(tid.clone()),
            )))
            .tooltip("Tìm trong hội thoại"),
        );
        header_actions.push(
            zalo_icon_button(assets::ZaloIcon::More, 22.0, palette.text_primary, palette)
                .width(38.0)
                .height(38.0)
                .padding(0.0)
                .automation_name("Thao tác hội thoại")
                .menu(more_menu)
                .tooltip("Thao tác hội thoại"),
        );
        header_actions.push({
            let tip = if is_group {
                "Thông tin nhóm"
            } else {
                "Thông tin hội thoại"
            };
            let icon = if self.info_sidebar.open {
                assets::ZaloIcon::SidebarFilled
            } else {
                assets::ZaloIcon::SidebarLine
            };
            let color = if self.info_sidebar.open {
                palette.accent_tonal_text
            } else {
                palette.text_primary
            };
            Border::new()
                .corner_radius(6.0)
                .background(if self.info_sidebar.open {
                    palette.accent_tonal_bg
                } else {
                    Color::transparent()
                })
                .content(
                    zalo_icon_button(icon, 22.0, color, palette)
                        .width(38.0)
                        .height(38.0)
                        .padding(0.0)
                        .automation_name(tip)
                        .on_click(
                            context.message(Message::InfoSidebar(info_sidebar::Action::Toggle)),
                        )
                        .tooltip(tip),
                )
                .into()
        });
        let header = Grid::new()
            .columns([GridLength::STAR, GridLength::Auto])
            .column_spacing(10.0)
            .children((
                Border::new()
                    .grid_column(0)
                    .pointer_cursor(InputSystemCursorShape::Hand)
                    .allow_focus_on_interaction(false)
                    .content(identity_btn),
                Border::new()
                    .grid_column(1)
                    .vertical_alignment(VerticalAlignment::Center)
                    .pointer_cursor(InputSystemCursorShape::Hand)
                    .allow_focus_on_interaction(false)
                    .content(
                        StackPanel::new()
                            .orientation(Orientation::Horizontal)
                            .spacing(6.0)
                            .vertical_alignment(VerticalAlignment::Center)
                            .children(header_actions),
                    ),
            ));

        let mut transcript_rows: Vec<(String, Border)> = Vec::new();
        let mut elevated_row_idx: Option<usize> = None;
        if can_load_older {
            let is_loading_older = self.loading_older.contains(&tid);
            transcript_rows.push((
                "load-older".to_owned(),
                Border::new()
                    .horizontal_alignment(HorizontalAlignment::Center)
                    .margin(Thickness::new(0.0, 2.0, 0.0, 6.0))
                    .content(
                        Button::new()
                            .style(ButtonStyle::Subtle)
                            .resource_overrides(zalo_subtle_resources(palette))
                            .padding(Thickness::new(12.0, 4.0, 12.0, 4.0))
                            .is_enabled(!is_loading_older)
                            .on_click(context.message(Message::LoadOlder))
                            .content(label(
                                if is_loading_older {
                                    "Đang tải tin nhắn cũ hơn…"
                                } else {
                                    "Tải tin nhắn cũ hơn"
                                },
                                11.5,
                                Brush::Solid(if is_loading_older {
                                    palette.text_secondary
                                } else {
                                    palette.link
                                }),
                                FontWeight::MEDIUM,
                            )),
                    ),
            ));
        }
        let window = self.message_window.max(80);
        let skip = thread.messages.len().saturating_sub(window);
        let today = chrono::Local::now().date_naive();
        let mut previous_date = None;
        let same_sender = |a: &ChatMessage, b: &ChatMessage| {
            a.is_outgoing == b.is_outgoing
                && a.sender == b.sender
                && a.wire_ref.sender == b.wire_ref.sender
                && a.kind != crate::message_model::MessageKind::System
                && b.kind != crate::message_model::MessageKind::System
        };
        let last_outgoing_idx = thread.messages.iter().rposition(|m| m.is_outgoing);
        let msg_dates: Vec<Option<chrono::NaiveDate>> = thread.messages[skip..]
            .iter()
            .map(|msg| crate::clock::local_datetime(msg.ts).map(|dt| dt.date_naive()))
            .collect();
        let mut seen_msg_keys: HashSet<String> = HashSet::new();
        let mut seen_day_keys: HashSet<String> = HashSet::new();
        let visible_msgs = &thread.messages[skip..];
        let visible_refs: Vec<&ChatMessage> = visible_msgs.iter().collect();
        let active_jump = self
            .pending_jump_scroll
            .as_ref()
            .filter(|p| p.thread_id == thread.id);
        let mut jump_target_row_idx: Option<usize> = None;
        let is_album_photo = |m: &ChatMessage| {
            !m.text.trim().starts_with("[Đã thu hồi]")
                && crate::gui::winui_bridge::sticker_target(m).is_none()
                && crate::gui::winui_bridge::photo_url(m).is_some()
        };
        let album_runs = crate::photo_album_layout::album_run_lengths(
            &visible_refs,
            is_album_photo,
            |m| crate::gui::winui_bridge::photo_caption(m).is_some(),
        );
        let mut offset = 0usize;
        while offset < visible_msgs.len() {
            let run_len = album_runs.get(offset).copied().unwrap_or(1).max(1);
            let msg = &visible_msgs[offset];
            let index = skip + offset;
            let key = crate::winui::stable_message_key(
                &msg.id,
                &msg.client_message_id,
                msg.ts,
                msg.is_outgoing,
                &mut seen_msg_keys,
            );
            let date = msg_dates.get(offset).copied().flatten();
            let new_day = date.is_some() && date != previous_date;
            if new_day {
                if let Some(date) = date {
                    let day = match today.signed_duration_since(date).num_days() {
                        0 => "Hôm nay".to_owned(),
                        1 => "Hôm qua".to_owned(),
                        _ => date.format("%d/%m/%Y").to_string(),
                    };
                    let mut day_key = format!("day-{}", date.format("%Y%m%d"));
                    if !seen_day_keys.insert(day_key.clone()) {
                        let mut dup = 1usize;
                        loop {
                            let cand = format!("{day_key}-d{dup}");
                            if seen_day_keys.insert(cand.clone()) {
                                day_key = cand;
                                break;
                            }
                            dup = dup.saturating_add(1);
                        }
                    }
                    transcript_rows.push((
                        day_key,
                        Border::new()
                            .background(palette.date_pill_bg)
                            .corner_radius(13.0)
                            .horizontal_alignment(HorizontalAlignment::Center)
                            .margin(Thickness::new(0.0, 12.0, 0.0, 6.0))
                            .padding(Thickness::new(14.0, 4.0, 14.0, 4.0))
                            .content(label(
                                &day,
                                12.5,
                                Brush::Solid(palette.date_pill_text),
                                FontWeight::MEDIUM,
                            )),
                    ));
                }
                previous_date = date;
            }
            if run_len >= 2 && offset + run_len <= visible_msgs.len() && is_album_photo(msg) {
                let slice: Vec<&ChatMessage> = visible_msgs[offset..offset + run_len].iter().collect();
                let album_grid = self.render_photo_album_grid(
                    &slice,
                    self.message_bubble_max_width(),
                    palette,
                    context,
                );
                let align = if msg.is_outgoing {
                    HorizontalAlignment::Right
                } else {
                    HorizontalAlignment::Left
                };
                let album_highlighted = self.rich.highlighted_message.as_ref().is_some_and(
                    |(ht, hm, _)| {
                        ht == &thread.id
                            && slice.iter().any(|m| {
                                crate::message_navigation::message_matches_reference(m, hm)
                            })
                    },
                );
                let row_idx = transcript_rows.len();
                if active_jump.is_some_and(|p| {
                    slice.iter().any(|m| {
                        crate::message_navigation::message_matches_reference(m, &p.message_id)
                    })
                }) {
                    jump_target_row_idx = Some(row_idx);
                }
                let mut album_border = Border::new()
                    .horizontal_alignment(align)
                    .margin(Thickness::new(0.0, 4.0, 0.0, 2.0))
                    .padding(Thickness::uniform(4.0))
                    .corner_radius(8.0)
                    .background(if msg.is_outgoing {
                        palette.bubble_out
                    } else {
                        palette.bubble_in
                    })
                    .content(album_grid);
                if album_highlighted {
                    album_border = album_border
                        .border_brush(palette.link)
                        .border_thickness(1.5);
                }
                transcript_rows.push((format!("album-{key}"), album_border));
                offset += run_len;
                continue;
            }
            let show_sender = index == skip
                || new_day
                || thread.messages.get(index - 1).is_none_or(|previous| {
                    !same_sender(previous, msg)
                        || crate::clock::normalize_ts_ms(msg.ts)
                            .saturating_sub(crate::clock::normalize_ts_ms(previous.ts))
                            > 300_000
                });
            let next_date = msg_dates.get(offset + 1).copied().flatten();
            let is_last_in_group = thread.messages.get(index + 1).is_none_or(|next| {
                !same_sender(msg, next)
                    || date != next_date
                    || crate::clock::normalize_ts_ms(next.ts)
                        .saturating_sub(crate::clock::normalize_ts_ms(msg.ts))
                        > 300_000
            });
            let show_time = thread.messages.get(index + 1).is_none_or(|next| {
                !same_sender(msg, next)
                    || date != next_date
                    || crate::clock::normalize_ts_ms(next.ts)
                        .saturating_sub(crate::clock::normalize_ts_ms(msg.ts))
                        > 300_000
            });
            let show_delivery = msg.is_outgoing
                && (Some(index) == last_outgoing_idx
                    || matches!(
                        msg.delivery,
                        crate::message_model::DeliveryState::Pending
                            | crate::message_model::DeliveryState::Failed
                    ));
            let mut row = self.render_message(
                msg,
                thread,
                show_sender,
                is_last_in_group,
                show_time,
                show_delivery,
                palette,
                context,
            );
            if let Some(&(kind, phase)) = self.message_entrances.get(&key) {
                let pose = crate::winui::message_entrance_pose(
                    kind,
                    phase,
                    crate::winui::prefers_reduced_motion(),
                );
                row = row
                    .opacity(pose.opacity)
                    .translation(pose.translate_x, pose.translate_y)
                    .scale(pose.scale, pose.scale);
                if let Some(ms) = pose.opacity_ms {
                    row = row.opacity_transition(Duration::from_millis(ms));
                }
                if let Some(ms) = pose.transform_ms {
                    row = row
                        .translation_transition(Duration::from_millis(ms))
                        .scale_transition(Duration::from_millis(ms));
                }
            }
            if self
                .rich
                .highlighted_message
                .as_ref()
                .is_some_and(|(ht, hm, _)| {
                    ht == &thread.id && crate::message_navigation::message_matches_reference(msg, hm)
                })
            {
                row = row
                    .background(Brush::Solid(palette.accent_tonal_bg))
                    .border_brush(palette.link)
                    .border_thickness(1.5)
                    .corner_radius(8.0);
            }
            let row_idx = transcript_rows.len();
            if active_jump.is_some_and(|p| {
                crate::message_navigation::message_matches_reference(msg, &p.message_id)
            }) {
                jump_target_row_idx = Some(row_idx);
            }
            if self
                .elevated_transcript_row
                .as_ref()
                .is_some_and(|t| t.matches(&thread.id, &msg.id, self.active_account_epoch))
            {
                elevated_row_idx = Some(row_idx);
            }
            transcript_rows.push((key, row));
            offset += 1;
        }
        if thread.messages.is_empty() {
            transcript_rows.push((
                "empty-chat".to_owned(),
                Border::new().content(empty_state_with_view(
                    assets::conversation_empty_illustration(104.0),
                    "Chưa có tin nhắn",
                    "Hãy gửi tin nhắn đầu tiên để bắt đầu cuộc trò chuyện.",
                    palette,
                )),
            ));
        }
        let row_count = transcript_rows.len();
        self.jump_rendered_row_idx.set(
            active_jump.and_then(|p| jump_target_row_idx.map(|idx| (p.seq, idx))),
        );
        let paint_order = crate::winui::transcript_paint_order(row_count, elevated_row_idx);
        let mut slots: Vec<Option<(String, Border)>> =
            transcript_rows.into_iter().map(Some).collect();
        let mut message_children: Vec<KeyedView> = Vec::with_capacity(row_count + 2);
        if let (Some(pending), Some(target_row_idx)) = (active_jump, jump_target_row_idx) {
            if target_row_idx > 0 {
                message_children.push(KeyedView::new(
                    format!("jump-prefix-{}", pending.seq),
                    Grid::new()
                        .grid_row(0)
                        .grid_row_span(target_row_idx as i32)
                        .is_hit_test_visible(false)
                        .element_ref(&self.jump_prefix_ref),
                ));
            }
            message_children.push(KeyedView::new(
                format!("jump-target-{}", pending.seq),
                Grid::new()
                    .grid_row(target_row_idx as i32)
                    .is_hit_test_visible(false)
                    .element_ref(&self.jump_target_ref),
            ));
        }
        for row_idx in paint_order {
            if let Some((key, row)) = slots.get_mut(row_idx).and_then(Option::take) {
                message_children.push(KeyedView::new(key, row.grid_row(row_idx as i32)));
            }
        }

        let messages_scroll = ScrollView::new()
            .element_ref(&self.transcript_ref)
            .content_orientation(ScrollingContentOrientation::Vertical)
            .horizontal_scroll_bar_visibility(ScrollingScrollBarVisibility::Hidden)
            .vertical_scroll_bar_visibility(ScrollingScrollBarVisibility::Auto)
            .content(
                Border::new()
                    .background(Color::transparent())
                    .min_height(self.transcript_height)
                    .padding(Thickness::new(16.0, 12.0, 16.0, 12.0))
                    .content(
                        Grid::new()
                            .rows(vec![GridLength::Auto; row_count])
                            .row_spacing(2.0)
                            .vertical_alignment(if thread.messages.is_empty() {
                                VerticalAlignment::Center
                            } else {
                                VerticalAlignment::Bottom
                            })
                            .horizontal_alignment(HorizontalAlignment::Stretch)
                            .keyed_children(message_children),
                    ),
            );

        let pointer_enter_flag = Rc::clone(&self.pointer_over_transcript);
        let pointer_move_flag = Rc::clone(&self.pointer_over_transcript);
        let pointer_exit_flag = Rc::clone(&self.pointer_over_transcript);
        let mut transcript_children = vec![keyed("messages-scroll", messages_scroll)];
        let sticker_suggestions = self.render_sticker_suggestions(palette, context);
        if !self.transcript_at_latest && !thread.messages.is_empty() {
            let scroll_to_latest_bottom = if sticker_suggestions.is_some() {
                100.0
            } else {
                14.0
            };
            transcript_children.push(keyed(
                "scroll-to-latest",
                Border::new()
                    .width(36.0)
                    .height(36.0)
                    .corner_radius(18.0)
                    .background(palette.header())
                    .border_brush(palette.border_brush())
                    .border_thickness(1.0)
                    .horizontal_alignment(HorizontalAlignment::Right)
                    .vertical_alignment(VerticalAlignment::Bottom)
                    .margin(Thickness::new(0.0, 0.0, 20.0, scroll_to_latest_bottom))
                    .pointer_cursor(InputSystemCursorShape::Hand)
                    .allow_focus_on_interaction(false)
                    .content(
                        zalo_icon_button(
                            assets::ZaloIcon::ChevronDoubleDown,
                            18.0,
                            palette.text_primary,
                            palette,
                        )
                        .width(34.0)
                        .height(34.0)
                        .padding(0.0)
                        .automation_name("Đến tin nhắn mới nhất")
                        .on_click(context.message(Message::ScrollToLatest))
                        .tooltip("Đến tin nhắn mới nhất"),
                    ),
            ));
        }
        let pinned_bar_slot = self.render_pinned_messages(thread, palette, context);
        if let Some(t_uid) = typing_uid {
            let typing_label =
                crate::winui::format_typing_indicator_label(thread, &self.threads, t_uid);
            let typing_bottom = if sticker_suggestions.is_some() {
                92.0
            } else {
                0.0
            };
            transcript_children.push(keyed(
                "typing-indicator",
                Border::new()
                    .background(palette.header())
                    .border_brush(palette.border_subtle_brush())
                    .border_thickness(Thickness::new(0.0, 1.0, 1.0, 0.0))
                    .corner_radius(CornerRadius::new(0.0, 10.0, 0.0, 0.0))
                    .padding(Thickness::new(14.0, 5.0, 14.0, 5.0))
                    .margin(Thickness::new(0.0, 0.0, 0.0, typing_bottom))
                    .horizontal_alignment(HorizontalAlignment::Left)
                    .vertical_alignment(VerticalAlignment::Bottom)
                    .is_hit_test_visible(false)
                    .content(
                        StackPanel::new()
                            .orientation(Orientation::Horizontal)
                            .spacing(5.0)
                            .children((
                                label(&typing_label, 12.5, palette.primary(), FontWeight::NORMAL)
                                    .vertical_alignment(VerticalAlignment::Center),
                                label("···", 14.0, palette.secondary(), FontWeight::BOLD)
                                    .vertical_alignment(VerticalAlignment::Center),
                            )),
                    ),
            ));
        }
        if let Some(strip) = sticker_suggestions {
            transcript_children.push(keyed("sticker-suggestions", strip));
        }

        let mut composer_children: Vec<KeyedView> = Vec::new();
        let mut uploads = self
            .attachment_uploads
            .values()
            .filter(|upload| upload.thread_id == thread.id);
        if let Some(upload) = uploads.next() {
            let progress = &upload.progress;
            let fraction = (progress.total_bytes > 0).then(|| {
                progress.confirmed_bytes.min(progress.total_bytes) as f64
                    / progress.total_bytes as f64
            });
            let title = match fraction {
                Some(1.0) => "Đang hoàn tất gửi".to_owned(),
                Some(value) => format!("Đang tải lên {}%", (value * 100.0) as u32),
                None => "Đang chuẩn bị tải lên".to_owned(),
            };
            let other_batches = uploads.count();
            let more = if other_batches > 0 {
                format!(" · +{other_batches} lượt gửi")
            } else {
                String::new()
            };
            let status = format!(
                "{title} · {}/{} · {}{more}",
                progress.file_number,
                progress.file_count,
                truncate_chars(&progress.file_name, 80),
            );
            composer_children.push(keyed(
                "upload-progress",
                Border::new()
                    .padding(Thickness::new(14.0, 6.0, 14.0, 6.0))
                    .content(
                        StackPanel::new().spacing(4.0).children((
                            label(&status, 12.0, palette.secondary(), FontWeight::NORMAL)
                                .text_trimming(TextTrimming::CharacterEllipsis),
                            ProgressBar::new()
                                .minimum(0.0)
                                .maximum(1.0)
                                .value(fraction.unwrap_or_default())
                                .is_indeterminate(progress.confirmed_bytes == 0)
                                .horizontal_alignment(HorizontalAlignment::Stretch),
                        )),
                    ),
            ));
        }
        if let Some(reply) = self.replying_to.as_ref() {
            let sender = if reply.is_outgoing {
                let own = self.user_name.trim();
                if own.is_empty() {
                    "Bạn".to_owned()
                } else {
                    own.to_owned()
                }
            } else {
                let resolved = self.resolve_member_display_name(thread, reply).0;
                if !resolved.trim().is_empty() {
                    resolved
                } else if !reply.sender.trim().is_empty() {
                    reply.sender.trim().to_owned()
                } else {
                    "tin nhắn".to_owned()
                }
            };
            let reply_photo_url = crate::gui::winui_bridge::photo_url(reply);
            let preview = if reply_photo_url.is_some() {
                match crate::gui::winui_bridge::photo_caption(reply) {
                    Some(caption) => format!("[Hình ảnh] {}", truncate_chars(caption.trim(), 120)),
                    None => "[Hình ảnh]".to_owned(),
                }
            } else {
                let clean = crate::gui::winui_bridge::sanitize_preview_text(&reply.text);
                truncate_chars(clean.trim(), 140)
            };
            let reply_thumb = reply_photo_url
                .as_deref()
                .map(crate::gui::thumb_cache_key)
                .or_else(|| crate::gui::winui_bridge::sticker_target(reply).map(|(key, _)| key))
                .and_then(|key| self.images.get(&key));
            let thumb_view: View = if let Some(img) = reply_thumb {
                Border::new()
                    .width(36.0)
                    .height(36.0)
                    .corner_radius(5.0)
                    .vertical_alignment(VerticalAlignment::Center)
                    .content(
                        Image::new()
                            .source_data(img.clone())
                            .width(36.0)
                            .height(36.0)
                            .stretch(Stretch::UniformToFill)
                            .is_hit_test_visible(false),
                    )
                    .into()
            } else {
                Border::new().width(0.0).height(0.0).into()
            };
            composer_children.push(keyed(
                "reply-bar",
                Border::new()
                    .background(palette.quote_bg)
                    .border_brush(palette.accent_brush())
                    .border_thickness(Thickness::new(3.0, 0.0, 0.0, 0.0))
                    .corner_radius(CornerRadius::new(0.0, 6.0, 6.0, 0.0))
                    .margin(Thickness::new(10.0, 6.0, 10.0, 2.0))
                    .padding(Thickness::new(10.0, 6.0, 6.0, 6.0))
                    .content(
                        Grid::new()
                            .columns([GridLength::Auto, GridLength::STAR, GridLength::Auto])
                            .column_spacing(8.0)
                            .children((
                                thumb_view,
                                StackPanel::new()
                                    .grid_column(1)
                                    .spacing(2.0)
                                    .vertical_alignment(VerticalAlignment::Center)
                                    .children((
                                        Grid::new()
                                            .columns([GridLength::Auto, GridLength::STAR])
                                            .column_spacing(5.0)
                                            .children((
                                                Border::new()
                                                    .vertical_alignment(VerticalAlignment::Center)
                                                    .content(assets::zalo_icon(
                                                        assets::ZaloIcon::Quote,
                                                        palette.link,
                                                        13.0,
                                                    )),
                                                label(
                                                    &format!("Trả lời {sender}"),
                                                    11.5,
                                                    Brush::Solid(palette.link),
                                                    FontWeight::SEMI_BOLD,
                                                )
                                                .grid_column(1)
                                                .max_lines(1)
                                                .text_trimming(TextTrimming::CharacterEllipsis)
                                                .vertical_alignment(VerticalAlignment::Center),
                                            )),
                                        label(
                                            &preview,
                                            12.0,
                                            palette.secondary(),
                                            FontWeight::NORMAL,
                                        )
                                        .text_wrapping(TextWrapping::Wrap)
                                        .max_lines(2)
                                        .text_trimming(TextTrimming::CharacterEllipsis),
                                    )),
                                zalo_icon_button(
                                    assets::ZaloIcon::Close,
                                    13.0,
                                    palette.text_secondary,
                                    palette,
                                )
                                .grid_column(2)
                                .vertical_alignment(VerticalAlignment::Center)
                                .automation_name("Hủy trả lời")
                                .on_click(context.message(Message::CancelReply))
                                .tooltip("Hủy trả lời"),
                            )),
                    ),
            ));
        }
        if !self.pending_attachments.is_empty() {
            let names: Vec<String> = self
                .pending_attachments
                .iter()
                .filter_map(|file| {
                    file.path
                        .file_name()
                        .map(|name| name.to_string_lossy().into_owned())
                })
                .collect();
            let summary = truncate_chars(&names.join(", "), 140);
            let previews: Vec<View> = self
                .pending_attachments
                .iter()
                .filter_map(|file| {
                    let preview = file.preview.as_ref()?;
                    Some(
                        Image::new()
                            .source_data(preview.clone())
                            .width(54.0)
                            .height(54.0)
                            .stretch(Stretch::Uniform)
                            .automation_name(file.path.file_name()?.to_string_lossy().into_owned())
                            .into(),
                    )
                })
                .collect();
            if !previews.is_empty() {
                composer_children.push(keyed(
                    "attachment-previews",
                    ScrollViewer::new()
                        .margin(Thickness::new(10.0, 6.0, 10.0, 0.0))
                        .horizontal_scroll_bar_visibility(ScrollBarVisibility::Auto)
                        .vertical_scroll_bar_visibility(ScrollBarVisibility::Disabled)
                        .content(
                            StackPanel::new()
                                .orientation(Orientation::Horizontal)
                                .spacing(5.0)
                                .children(previews),
                        ),
                ));
            }
            composer_children.push(keyed(
                "attachment-summary",
                Border::new()
                    .background(palette.quote_bg)
                    .border_brush(palette.border_subtle_brush())
                    .border_thickness(1.0)
                    .corner_radius(8.0)
                    .margin(Thickness::new(10.0, 6.0, 10.0, 2.0))
                    .padding(Thickness::new(10.0, 6.0, 8.0, 6.0))
                    .content(
                        Grid::new()
                            .columns([GridLength::Auto, GridLength::STAR, GridLength::Auto])
                            .column_spacing(8.0)
                            .children((
                                Border::new()
                                    .vertical_alignment(VerticalAlignment::Center)
                                    .content(assets::zalo_icon(
                                        assets::ZaloIcon::Attach,
                                        palette.link,
                                        15.0,
                                    )),
                                StackPanel::new().grid_column(1).spacing(2.0).children((
                                    label(
                                        &format!(
                                            "Tệp đính kèm ({} tệp)",
                                            self.pending_attachments.len()
                                        ),
                                        11.5,
                                        Brush::Solid(palette.link),
                                        FontWeight::SEMI_BOLD,
                                    ),
                                    label(&summary, 12.0, palette.secondary(), FontWeight::NORMAL)
                                        .text_wrapping(TextWrapping::Wrap)
                                        .max_lines(2),
                                )),
                                StackPanel::new()
                                    .grid_column(2)
                                    .orientation(Orientation::Horizontal)
                                    .spacing(6.0)
                                    .vertical_alignment(VerticalAlignment::Center)
                                    .children((
                                        Border::new()
                                            .corner_radius(6.0)
                                            .background(if self.composer_tools.send_hd_original {
                                                palette.accent_tonal_bg
                                            } else {
                                                palette.btn_neutral_bg
                                            })
                                            .content(
                                                Button::new()
                                                    .style(ButtonStyle::Subtle)
                                                    .resource_overrides(zalo_subtle_resources(
                                                        palette,
                                                    ))
                                                    .padding(Thickness::new(8.0, 4.0, 8.0, 4.0))
                                                    .on_click(context.message(
                                                        Message::ComposerTool(
                                                            composer_tools::Action::ToggleSendHd,
                                                        ),
                                                    ))
                                                    .content(label(
                                                        "HD",
                                                        11.5,
                                                        Brush::Solid(
                                                            if self.composer_tools.send_hd_original
                                                            {
                                                                palette.accent_tonal_text
                                                            } else {
                                                                palette.text_secondary
                                                            },
                                                        ),
                                                        FontWeight::BOLD,
                                                    ))
                                                    .tooltip(
                                                        if self.composer_tools.send_hd_original {
                                                            "Đang gửi ảnh gốc HD"
                                                        } else {
                                                            "Đang gửi ảnh nén thường"
                                                        },
                                                    ),
                                            ),
                                        zalo_neutral_button("Bỏ hết", palette)
                                            .padding(Thickness::new(10.0, 4.0, 10.0, 4.0))
                                            .vertical_alignment(VerticalAlignment::Center)
                                            .on_click(context.message(Message::ClearAttachments)),
                                    )),
                            )),
                    ),
            ));
        }

        let ctrl_to_send = self.settings.send_message_key == "cmd_enter";
        let composer_box = TextBox::new()
            .element_ref(&self.composer_ref)
            .text(&self.composer_text)
            .automation_name("Nhập tin nhắn")
            .automation_help_text(if ctrl_to_send {
                "Ctrl+Enter để gửi · Enter để xuống dòng"
            } else {
                "Enter để gửi · Shift+Enter để xuống dòng"
            })
            .placeholder_text(format!("Nhập @, tin nhắn tới {display_name}"))
            .background(Color::transparent())
            .border_brush(Color::transparent())
            .border_thickness(0.0)
            .corner_radius(0.0)
            .padding(Thickness::new(14.0, 12.0, 8.0, 12.0))
            .accepts_return(true)
            .text_wrapping(TextWrapping::Wrap)
            .max_height(140.0)
            .vertical_alignment(VerticalAlignment::Center)
            .horizontal_alignment(HorizontalAlignment::Stretch)
            .on_text_changed(
                context.callback(|value: Rc<str>| Message::ComposerChanged(value.to_string())),
            );
        let composer_host = Button::new()
            .style(ButtonStyle::Subtle)
            .resource_overrides(flat_textbox_resources())
            .padding(Thickness::uniform(0.0))
            .min_width(0.0)
            .min_height(0.0)
            .background(Color::transparent())
            .horizontal_alignment(HorizontalAlignment::Stretch)
            .horizontal_content_alignment(HorizontalAlignment::Stretch)
            .vertical_content_alignment(VerticalAlignment::Center)
            .on_click(context.message(Message::FocusComposer))
            .content(composer_box);
        let composer_border = Border::new()
            .min_height(54.0)
            .pointer_cursor(InputSystemCursorShape::IBeam)
            .on_preview_key_down(self.composer_key_down.clone())
            .content(composer_host);

        let can_send =
            !self.composer_text.trim().is_empty() || !self.pending_attachments.is_empty();
        let toolbar = self.render_composer_toolbar(thread.is_group, palette, context);
        if let Some(format_bar) = self.render_composer_format_bar(palette, context) {
            composer_children.insert(0, keyed("format-bar", format_bar));
        }
        composer_children.insert(0, keyed("composer-toolbar", toolbar));
        if let Some(link_bar) = self.render_link_preview_bar(palette, context) {
            composer_children.insert(0, keyed("link-preview", link_bar));
        }
        if let Some(rec_bar) = self.render_voice_recording_strip(palette, context) {
            composer_children.insert(0, keyed("voice-recording", rec_bar));
        }
        if let Some(quick_bar) = self.render_quick_reply_suggestions(palette, context) {
            composer_children.insert(0, keyed("quick-reply", quick_bar));
        }
        if thread.is_group {
            let candidates = self.active_mention_candidates();
            if !candidates.is_empty() {
                let active_idx = self.composer_tools.mention_cursor % candidates.len();
                let rows: Vec<View> = candidates
                    .into_iter()
                    .enumerate()
                    .map(|(idx, (display, ava_key))| {
                        let row_bg = if idx == active_idx {
                            palette.selected
                        } else {
                            Color::transparent()
                        };
                        let row_content: View = if display == "All" && ava_key.is_none() {
                            Grid::new()
                                .columns([GridLength::Auto, GridLength::STAR])
                                .column_spacing(8.0)
                                .children((
                                    assets::mention_all_icon(26.0),
                                    label(
                                        "All · Báo cho cả nhóm",
                                        13.0,
                                        palette.primary(),
                                        FontWeight::SEMI_BOLD,
                                    )
                                    .grid_column(1)
                                    .max_lines(1)
                                    .text_trimming(TextTrimming::CharacterEllipsis)
                                    .vertical_alignment(VerticalAlignment::Center),
                                ))
                                .into()
                        } else {
                            Grid::new()
                                .columns([GridLength::Auto, GridLength::STAR])
                                .column_spacing(8.0)
                                .children((
                                    self.render_avatar(ava_key.as_deref(), &display, 26.0, palette),
                                    label(&display, 13.0, palette.primary(), FontWeight::MEDIUM)
                                        .grid_column(1)
                                        .max_lines(1)
                                        .text_trimming(TextTrimming::CharacterEllipsis)
                                        .vertical_alignment(VerticalAlignment::Center),
                                ))
                                .into()
                        };
                        Border::new()
                            .corner_radius(6.0)
                            .background(row_bg)
                            .content(
                                Button::new()
                                    .style(ButtonStyle::Subtle)
                                    .padding(Thickness::new(8.0, 5.0, 8.0, 5.0))
                                    .horizontal_alignment(HorizontalAlignment::Stretch)
                                    .horizontal_content_alignment(HorizontalAlignment::Stretch)
                                    .on_click(context.message(Message::PickMention(display)))
                                    .content(row_content),
                            )
                            .into()
                    })
                    .collect();
                composer_children.insert(
                    0,
                    keyed(
                        "mention-suggestions",
                        Border::new()
                            .background(palette.header())
                            .border_brush(palette.border_brush())
                            .border_thickness(1.0)
                            .corner_radius(8.0)
                            .margin(Thickness::new(8.0, 4.0, 8.0, 4.0))
                            .padding(Thickness::uniform(4.0))
                            .content(
                                ScrollViewer::new()
                                    .max_height(200.0)
                                    .vertical_scroll_bar_visibility(ScrollBarVisibility::Auto)
                                    .horizontal_scroll_bar_visibility(
                                        ScrollBarVisibility::Disabled,
                                    )
                                    .content(StackPanel::new().spacing(2.0).children(rows)),
                            ),
                    ),
                );
            }
        }
        if let Some(edit_bar) = self.render_edit_composer_bar(palette, context) {
            composer_children.insert(0, keyed("edit-bar", edit_bar));
        }
        let emoji_btn = self.render_composer_emoji_button(palette, context);
        let send_or_like: View = Border::new()
            .grid_column(2)
            .margin(Thickness::new(0.0, 0.0, 8.0, 0.0))
            .vertical_alignment(VerticalAlignment::Center)
            .pointer_cursor(InputSystemCursorShape::Hand)
            .allow_focus_on_interaction(false)
            .content(if can_send {
                zalo_icon_button(assets::ZaloIcon::Send, 24.0, palette.link, palette)
                    .width(44.0)
                    .height(40.0)
                    .padding(0.0)
                    .automation_name("Gửi")
                    .on_click(context.message(Message::SendComposer))
                    .tooltip("Gửi tin nhắn")
            } else {
                Button::new()
                    .style(ButtonStyle::Subtle)
                    .resource_overrides(zalo_subtle_resources(palette))
                    .width(44.0)
                    .height(40.0)
                    .padding(0.0)
                    .automation_name("Gửi nhanh thích")
                    .content(assets::quick_like_emoji(26.0))
                    .on_click(context.message(Message::SendQuickLike))
                    .tooltip("Gửi nhanh 👍")
            })
            .into();
        let input_row = Grid::new()
            .columns([GridLength::STAR, GridLength::Auto, GridLength::Auto])
            .keyed_children([
                keyed("composer-input", composer_border),
                keyed("composer-emoji", emoji_btn),
                keyed("composer-send", send_or_like),
            ]);
        composer_children.push(keyed("input-row", input_row));
        transcript_children.extend(
            self.render_composer_tool_overlays(thread, palette, context)
                .into_iter()
                .enumerate()
                .map(|(idx, view)| keyed(format!("overlay-{idx}"), view)),
        );

        let stranger_bar = self.render_stranger_chat_bar(thread, palette, context);
        let reminder_bar = self.render_due_reminder_banner(palette, context);
        let mut top_bars: Vec<View> = Vec::new();
        if let Some(bar) = reminder_bar {
            top_bars.push(bar);
        }
        if let Some(bar) = stranger_bar {
            top_bars.push(bar);
        }
        if let Some(bar) = pinned_bar_slot {
            top_bars.push(bar);
        }
        let pinned_slot = if top_bars.is_empty() {
            Border::new().grid_row(1)
        } else {
            Border::new()
                .grid_row(1)
                .content(StackPanel::new().children(top_bars))
        };
        let chat_grid = Grid::new()
            .rows([
                GridLength::Auto,
                GridLength::Auto,
                GridLength::STAR,
                GridLength::Auto,
            ])
            .horizontal_alignment(HorizontalAlignment::Stretch)
            .vertical_alignment(VerticalAlignment::Stretch)
            .keyed_children([
                keyed(
                    "chat-header",
                    Border::new()
                        .grid_row(0)
                        .height(72.0)
                        .background(palette.header())
                        .border_brush(palette.border_brush())
                        .border_thickness(Thickness::new(0.0, 0.0, 0.0, 1.0))
                        .padding(Thickness::new(16.0, 0.0, 10.0, 0.0))
                        .content(header),
                ),
                keyed("chat-pinned", pinned_slot),
                keyed(
                    "chat-transcript",
                    self.attachment_drop_target(
                        attachments::DropZone::QuickSend,
                        Border::new()
                            .background(Color::transparent())
                            .on_pointer_entered(RoutedCallback::new(move |_: PointerEventInfo| {
                                pointer_enter_flag.set(true);
                                false
                            }))
                            .on_pointer_moved(RoutedCallback::new(move |_: PointerEventInfo| {
                                pointer_move_flag.set(true);
                                false
                            }))
                            .on_pointer_exited(RoutedCallback::new(move |_: PointerEventInfo| {
                                pointer_exit_flag.set(false);
                                false
                            }))
                            .content(Grid::new().keyed_children(transcript_children))
                            .into(),
                        palette,
                        context,
                    )
                    .grid_row(2),
                ),
                keyed(
                    "chat-composer",
                    self.attachment_drop_target(
                        attachments::DropZone::Preview,
                        Border::new()
                            .background(palette.header())
                            .border_brush(palette.border_brush())
                            .border_thickness(Thickness::new(0.0, 1.0, 0.0, 0.0))
                            .content(StackPanel::new().keyed_children(composer_children))
                            .into(),
                        palette,
                        context,
                    )
                    .grid_row(3),
                ),
            ]);
        let chat_area_width =
            (self.window_width - RAIL_WIDTH - self.effective_sidebar_width()).max(0.0);
        let mounted = self.info_sidebar.is_mounted();
        if self.info_sidebar_uses_drawer() {
            let drawer_slot = if mounted {
                let drawer_width = 300.0_f64.min((chat_area_width - 24.0).max(240.0));
                let pose = crate::winui::right_sidebar_pose(
                    self.info_sidebar.phase,
                    self.info_sidebar.open,
                    drawer_width,
                );
                let mut scrim = Border::new()
                    .background(Brush::Solid(Color::argb(96, 0, 0, 0)))
                    .horizontal_alignment(HorizontalAlignment::Stretch)
                    .vertical_alignment(VerticalAlignment::Stretch)
                    .opacity(pose.scrim_opacity)
                    .is_hit_test_visible(pose.interactive)
                    .on_pointer_pressed(context.callback(|_: PointerEventInfo| {
                        Message::InfoSidebar(info_sidebar::Action::Toggle)
                    }));
                if let Some(ms) = pose.scrim_opacity_ms {
                    scrim = scrim.opacity_transition(Duration::from_millis(ms));
                }
                let mut panel = Border::new()
                    .width(drawer_width)
                    .horizontal_alignment(HorizontalAlignment::Right)
                    .vertical_alignment(VerticalAlignment::Stretch)
                    .translation(pose.translate_x, 0.0)
                    .opacity(pose.panel_opacity)
                    .is_hit_test_visible(pose.interactive)
                    .content(self.render_info_sidebar(thread, palette, context));
                if let Some(ms) = pose.transform_ms {
                    panel = panel.translation_transition(Duration::from_millis(ms));
                }
                if let Some(ms) = pose.opacity_ms {
                    panel = panel.opacity_transition(Duration::from_millis(ms));
                }
                Border::new()
                    .horizontal_alignment(HorizontalAlignment::Stretch)
                    .vertical_alignment(VerticalAlignment::Stretch)
                    .is_hit_test_visible(pose.interactive)
                    .content(
                        Grid::new()
                            .horizontal_alignment(HorizontalAlignment::Stretch)
                            .vertical_alignment(VerticalAlignment::Stretch)
                            .keyed_children([keyed("scrim", scrim), keyed("panel", panel)]),
                    )
            } else {
                Border::new().is_hit_test_visible(false)
            };
            Grid::new()
                .columns([GridLength::STAR])
                .horizontal_alignment(HorizontalAlignment::Stretch)
                .vertical_alignment(VerticalAlignment::Stretch)
                .keyed_children([
                    keyed("chat", chat_grid.grid_column(0)),
                    keyed("info-sidebar-drawer", drawer_slot),
                ])
                .into()
        } else {
            let panel_width = if chat_area_width < 792.0 {
                300.0
            } else {
                344.0
            };
            let sidebar_slot = if mounted {
                let pose = crate::winui::right_sidebar_pose(
                    self.info_sidebar.phase,
                    self.info_sidebar.open,
                    panel_width,
                );
                let mut panel = Border::new()
                    .grid_column(1)
                    .width(panel_width)
                    .horizontal_alignment(HorizontalAlignment::Stretch)
                    .vertical_alignment(VerticalAlignment::Stretch)
                    .translation(pose.translate_x, 0.0)
                    .opacity(pose.panel_opacity)
                    .is_hit_test_visible(pose.interactive)
                    .content(self.render_info_sidebar(thread, palette, context));
                if let Some(ms) = pose.transform_ms {
                    panel = panel.translation_transition(Duration::from_millis(ms));
                }
                if let Some(ms) = pose.opacity_ms {
                    panel = panel.opacity_transition(Duration::from_millis(ms));
                }
                panel
            } else {
                Border::new()
                    .grid_column(1)
                    .width(0.0)
                    .is_hit_test_visible(false)
            };
            Grid::new()
                .columns([GridLength::STAR, GridLength::Auto])
                .horizontal_alignment(HorizontalAlignment::Stretch)
                .vertical_alignment(VerticalAlignment::Stretch)
                .keyed_children([
                    keyed("chat", chat_grid.grid_column(0)),
                    keyed("info-sidebar-panel", sidebar_slot),
                ])
                .into()
        }
    }

    pub(super) fn pinned_message_items(
        &self,
        thread: &Thread,
        limit: usize,
    ) -> Vec<crate::winui::PinnedMessageItem> {
        let topics = self
            .board_pins
            .get(&thread.id)
            .map(Vec::as_slice)
            .unwrap_or_default();
        crate::winui::resolve_pinned_items(thread, topics, limit)
    }

    #[cfg(feature = "winui-offline-fixture")]
    pub(super) fn pinned_message_previews(&self, thread: &Thread, limit: usize) -> Vec<String> {
        self.pinned_message_items(thread, limit)
            .into_iter()
            .map(|item| item.preview)
            .collect()
    }

    fn render_pinned_messages(
        &self,
        thread: &Thread,
        palette: &Palette,
        context: &mut ViewContext<Self>,
    ) -> Option<View> {
        let pinned = self.pinned_message_items(thread, 140);
        let latest = pinned.first()?;
        let right_ctrl: View = if pinned.len() > 1 {
            Border::new()
                .grid_column(1)
                .margin(Thickness::new(0.0, 0.0, 10.0, 0.0))
                .vertical_alignment(VerticalAlignment::Center)
                .pointer_cursor(InputSystemCursorShape::Hand)
                .allow_focus_on_interaction(false)
                .content(
                    Button::new()
                        .style(ButtonStyle::Subtle)
                        .resource_overrides(zalo_subtle_resources(palette))
                        .padding(Thickness::new(8.0, 3.0, 8.0, 3.0))
                        .on_click(context.message(Message::TogglePinnedExpanded))
                        .content(
                            StackPanel::new()
                                .orientation(Orientation::Horizontal)
                                .spacing(4.0)
                                .children((
                                    label(
                                        &format!("+{} ghim", pinned.len() - 1),
                                        11.0,
                                        palette.primary(),
                                        FontWeight::SEMI_BOLD,
                                    )
                                    .vertical_alignment(VerticalAlignment::Center),
                                    Border::new()
                                        .vertical_alignment(VerticalAlignment::Center)
                                        .content(assets::zalo_icon(
                                            if self.pinned_expanded {
                                                assets::ZaloIcon::ChevronUp
                                            } else {
                                                assets::ZaloIcon::ChevronDownLine
                                            },
                                            palette.text_secondary,
                                            12.0,
                                        )),
                                )),
                        ),
                )
                .into()
        } else {
            Border::new().grid_column(1).into()
        };
        let latest_content = Grid::new()
            .columns([GridLength::Auto, GridLength::STAR])
            .column_spacing(10.0)
            .children((
                Border::new()
                    .vertical_alignment(VerticalAlignment::Center)
                    .content(assets::pin_icon(16.0)),
                StackPanel::new().grid_column(1).spacing(1.0).children((
                    label(
                        "Tin nhắn đã ghim",
                        11.5,
                        palette.primary(),
                        FontWeight::SEMI_BOLD,
                    ),
                    label(
                        &latest.preview,
                        12.0,
                        palette.secondary(),
                        FontWeight::NORMAL,
                    )
                    .max_lines(1)
                    .text_trimming(TextTrimming::CharacterEllipsis),
                )),
            ));
        let latest_view: View = if let Some(msg_id) = latest.message_id.clone() {
            Border::new()
                .grid_column(0)
                .pointer_cursor(InputSystemCursorShape::Hand)
                .allow_focus_on_interaction(false)
                .content(
                    Button::new()
                        .style(ButtonStyle::Subtle)
                        .resource_overrides(zalo_subtle_resources(palette))
                        .padding(Thickness::new(14.0, 7.0, 10.0, 7.0))
                        .min_width(0.0)
                        .min_height(0.0)
                        .horizontal_alignment(HorizontalAlignment::Stretch)
                        .horizontal_content_alignment(HorizontalAlignment::Stretch)
                        .automation_name("Cuộn tới tin nhắn đã ghim")
                        .on_click(context.message(Message::RichMessage(
                            rich_messages::Action::JumpToPinnedMessage(thread.id.clone(), msg_id),
                        )))
                        .content(latest_content)
                        .tooltip("Nhấn để cuộn tới tin nhắn đã ghim"),
                )
                .into()
        } else {
            Border::new()
                .grid_column(0)
                .padding(Thickness::new(14.0, 7.0, 10.0, 7.0))
                .content(latest_content)
                .into()
        };
        let heading = Grid::new()
            .columns([GridLength::STAR, GridLength::Auto])
            .column_spacing(6.0)
            .children((latest_view, right_ctrl));
        let mut stack: Vec<View> = vec![heading.into()];
        if self.pinned_expanded && pinned.len() > 1 {
            let items: Vec<_> = pinned.into_iter().skip(1).collect();
            let sender = context.sender();
            let tid = thread.id.clone();
            let extras = VirtualSource::new(0, items.len(), Key::from, {
                let palette = *palette;
                move |index| {
                    let Some(item) = items.get(index) else {
                        return Border::new();
                    };
                    let text_view = label(
                        &item.preview,
                        12.0,
                        palette.primary(),
                        FontWeight::NORMAL,
                    )
                    .text_wrapping(TextWrapping::Wrap);
                    if let Some(msg_id) = item.message_id.clone() {
                        Border::new()
                            .border_brush(palette.border_subtle_brush())
                            .border_thickness(Thickness::new(0.0, 1.0, 0.0, 0.0))
                            .pointer_cursor(InputSystemCursorShape::Hand)
                            .allow_focus_on_interaction(false)
                            .content(
                                Button::new()
                                    .style(ButtonStyle::Subtle)
                                    .resource_overrides(zalo_subtle_resources(&palette))
                                    .padding(Thickness::new(40.0, 6.0, 14.0, 6.0))
                                    .min_width(0.0)
                                    .min_height(0.0)
                                    .horizontal_alignment(HorizontalAlignment::Stretch)
                                    .horizontal_content_alignment(HorizontalAlignment::Stretch)
                                    .automation_name("Cuộn tới tin nhắn đã ghim")
                                    .on_click(sender.message(Message::RichMessage(
                                        rich_messages::Action::JumpToPinnedMessage(
                                            tid.clone(),
                                            msg_id,
                                        ),
                                    )))
                                    .content(text_view)
                                    .tooltip("Nhấn để cuộn tới tin nhắn đã ghim"),
                            )
                    } else {
                        Border::new()
                            .border_brush(palette.border_subtle_brush())
                            .border_thickness(Thickness::new(0.0, 1.0, 0.0, 0.0))
                            .padding(Thickness::new(40.0, 6.0, 14.0, 6.0))
                            .content(text_view)
                    }
                }
            });
            stack.push(
                ScrollViewer::new()
                    .max_height(132.0)
                    .vertical_scroll_bar_visibility(ScrollBarVisibility::Auto)
                    .horizontal_scroll_bar_visibility(ScrollBarVisibility::Disabled)
                    .content(ItemsRepeater::new().virtual_source(extras))
                    .into(),
            );
        }
        Some(
            Border::new()
                .horizontal_alignment(HorizontalAlignment::Stretch)
                .vertical_alignment(VerticalAlignment::Top)
                .background(palette.header())
                .border_brush(palette.border_brush())
                .border_thickness(Thickness::new(0.0, 0.0, 0.0, 1.0))
                .allow_focus_on_interaction(false)
                .content(StackPanel::new().children(stack))
                .into(),
        )
    }

    fn render_message(
        &self,
        msg: &ChatMessage,
        thread: &Thread,
        show_sender: bool,
        is_last_in_group: bool,
        show_time: bool,
        show_delivery: bool,
        palette: &Palette,
        context: &mut ViewContext<Self>,
    ) -> Border {
        let top_gap = if show_sender { 6.0 } else { 2.0 };
        if msg.kind == crate::message_model::MessageKind::System {
            let text = msg.text.trim();
            if text.is_empty() {
                return Border::new();
            }
            return Border::new()
                .background(palette.date_pill_bg)
                .corner_radius(12.0)
                .horizontal_alignment(HorizontalAlignment::Center)
                .margin(Thickness::new(24.0, 8.0, 24.0, 4.0))
                .padding(Thickness::new(12.0, 4.0, 12.0, 4.0))
                .content(
                    label(
                        text,
                        self.scaled_font(11.5),
                        Brush::Solid(palette.date_pill_text),
                        FontWeight::NORMAL,
                    )
                    .text_wrapping(TextWrapping::Wrap)
                    .text_alignment(TextAlignment::Center),
                );
        }
        let outgoing = msg.is_outgoing;
        let trimmed_message_text = msg.text.trim();
        let recalled_label = crate::winui::recalled_message_label(msg.kind, trimmed_message_text);
        let is_recalled = recalled_label.is_some();
        let text_brush = if outgoing {
            Brush::Solid(palette.bubble_out_text)
        } else {
            palette.primary()
        };
        let is_cloud = crate::chat::is_cloud_thread(thread, &self.user_uin);
        let (resolved_sender_name, member_avatar) = if thread.is_group && !outgoing {
            self.resolve_member_display_name(thread, msg)
        } else {
            (msg.sender.trim().to_string(), thread.avatar.clone())
        };
        let sender_profile = (!outgoing)
            .then(|| {
                crate::winui::resolve_message_sender_profile(
                    thread,
                    &self.threads,
                    &self.user_uin,
                    msg,
                    &resolved_sender_name,
                )
            })
            .flatten();
        let mut header_items: Vec<View> = Vec::new();
        if thread.is_group && show_sender && !outgoing && !resolved_sender_name.is_empty() {
            let sender_label = label(
                &resolved_sender_name,
                self.scaled_font(13.0),
                palette.secondary(),
                FontWeight::MEDIUM,
            );
            if let Some((ref uid, ref name)) = sender_profile {
                header_items.push(
                    Border::new()
                        .horizontal_alignment(HorizontalAlignment::Left)
                        .pointer_cursor(InputSystemCursorShape::Hand)
                        .allow_focus_on_interaction(false)
                        .content(
                            Button::new()
                                .style(ButtonStyle::Subtle)
                                .resource_overrides(transparent_button_resources())
                                .padding(Thickness::uniform(0.0))
                                .min_width(0.0)
                                .min_height(0.0)
                                .automation_name(&format!("Xem thông tin {name}"))
                                .on_click(
                                    context.message(Message::OpenProfile(uid.clone(), name.clone())),
                                )
                                .content(sender_label)
                                .tooltip(format!("Xem thông tin {name}")),
                        )
                        .into(),
                );
            } else {
                header_items.push(sender_label.into());
            }
        }

        let mut has_quote = false;
        let quoted_target = msg
            .reply_to_id
            .as_deref()
            .and_then(|qid| thread.messages.iter().find(|candidate| candidate.id == qid));
        let quote_data = if is_recalled {
            None
        } else {
            crate::gui::winui_bridge::resolve_quote(msg, quoted_target)
        };
        if let Some((quote_text, quote_thumb)) = quote_data {
            let mut quote_lines: Vec<View> = Vec::new();
            let reply_sender = msg.reply_to_sender.as_deref().unwrap_or("").trim();
            if !reply_sender.is_empty() {
                quote_lines.push(
                    label(
                        reply_sender,
                        self.scaled_font(12.5),
                        palette.primary(),
                        FontWeight::SEMI_BOLD,
                    )
                    .max_lines(1)
                    .text_trimming(TextTrimming::CharacterEllipsis)
                    .into(),
                );
            }
            if !quote_text.trim().is_empty() {
                quote_lines.push(
                    label(
                        &truncate_chars(quote_text.trim(), 140),
                        self.scaled_font(12.5),
                        palette.secondary(),
                        FontWeight::NORMAL,
                    )
                    .text_wrapping(TextWrapping::Wrap)
                    .max_lines(2)
                    .text_trimming(TextTrimming::CharacterEllipsis)
                    .into(),
                );
            }
            let thumb_img = quote_thumb
                .as_deref()
                .and_then(|url| self.images.get(&crate::gui::thumb_cache_key(url)));
            if !quote_lines.is_empty() || thumb_img.is_some() {
                has_quote = true;
                let quote_inner: View = if let Some(img) = thumb_img {
                    Grid::new()
                        .columns([GridLength::Auto, GridLength::STAR])
                        .column_spacing(8.0)
                        .children((
                            Border::new()
                                .width(42.0)
                                .height(42.0)
                                .corner_radius(4.0)
                                .vertical_alignment(VerticalAlignment::Center)
                                .content(
                                    Image::new()
                                        .source_data(img.clone())
                                        .width(42.0)
                                        .height(42.0)
                                        .stretch(Stretch::UniformToFill),
                                ),
                            StackPanel::new()
                                .grid_column(1)
                                .spacing(2.0)
                                .vertical_alignment(VerticalAlignment::Center)
                                .children(quote_lines),
                        ))
                        .into()
                } else {
                    StackPanel::new().spacing(2.0).children(quote_lines).into()
                };
                let quote_card = Border::new()
                    .background(if outgoing {
                        palette.quote_out_bg
                    } else {
                        palette.quote_in_bg
                    })
                    .border_brush(palette.link)
                    .border_thickness(Thickness::new(3.0, 0.0, 0.0, 0.0))
                    .corner_radius(CornerRadius::new(2.0, 6.0, 6.0, 2.0))
                    .padding(Thickness::new(8.0, 5.0, 8.0, 5.0))
                    .content(quote_inner);
                if let Some(reply_id) = msg.reply_to_id.clone().filter(|id| !id.is_empty()) {
                    header_items.push(
                        Button::new()
                            .style(ButtonStyle::Subtle)
                            .resource_overrides(transparent_button_resources())
                            .padding(0.0)
                            .min_width(0.0)
                            .min_height(0.0)
                            .horizontal_alignment(HorizontalAlignment::Stretch)
                            .horizontal_content_alignment(HorizontalAlignment::Stretch)
                            .on_click(context.message(Message::RichMessage(
                                rich_messages::Action::JumpToMessage(thread.id.clone(), reply_id),
                            )))
                            .content(quote_card)
                            .into(),
                    );
                } else {
                    header_items.push(quote_card.into());
                }
            }
        }

        let sticker = if is_recalled {
            None
        } else {
            crate::gui::winui_bridge::sticker_target(msg)
        };
        let photo = if !is_recalled && sticker.is_none() {
            crate::gui::winui_bridge::photo_url(msg)
        } else {
            None
        };
        let call_card = if !is_recalled && sticker.is_none() && photo.is_none() {
            crate::gui::winui_bridge::call_card(msg)
        } else {
            None
        };
        let contact_card = if !is_recalled
            && sticker.is_none()
            && photo.is_none()
            && call_card.is_none()
        {
            crate::gui::winui_bridge::contact_card(msg)
        } else {
            None
        };
        let attachment = if !is_recalled
            && sticker.is_none()
            && photo.is_none()
            && call_card.is_none()
            && contact_card.is_none()
        {
            crate::gui::winui_bridge::attachment_info(msg)
        } else {
            None
        };
        let photo_caption_opt = photo
            .as_ref()
            .and_then(|_| crate::gui::winui_bridge::photo_caption(msg));
        let is_native_video = attachment.is_some()
            && crate::gui::winui_bridge::attachment_kind_id(msg) == Some("video");
        let is_file_card = attachment.is_some() && !is_native_video;
        let video_caption_opt = is_native_video
            .then(|| crate::gui::winui_bridge::video_caption(msg))
            .flatten();
        let is_sticker_only = sticker.is_some() && !has_quote;
        let is_frameless_photo = photo.is_some() && photo_caption_opt.is_none() && !has_quote;
        let is_full_bleed_photo = photo.is_some() && !is_frameless_photo;
        let is_frameless_video = is_native_video && video_caption_opt.is_none() && !has_quote;
        let is_full_bleed_video = is_native_video && !is_frameless_video;
        let is_frameless_media = is_frameless_photo || is_frameless_video;
        let is_full_bleed_media = is_full_bleed_photo || is_full_bleed_video;
        let is_call_card = call_card.is_some();
        let is_contact_card = contact_card.is_some();
        let is_frameless_contact = is_contact_card && !has_quote;
        let is_floating_meta =
            is_sticker_only || is_frameless_media || is_call_card || is_frameless_contact;

        let mut body_items: Vec<View> = Vec::new();
        let mut photo_view: Option<View> = None;
        let mut body_handled = false;

        if let Some((key, _url)) = sticker {
            body_handled = true;
            if let Some(img) = self.images.get(&key) {
                body_items.push(
                    Image::new()
                        .source_data(img.clone())
                        .width(132.0)
                        .height(132.0)
                        .stretch(Stretch::Uniform)
                        .into(),
                );
            } else {
                body_items.push(
                    label(
                        "[Nhãn dán]",
                        self.scaled_font(13.0),
                        text_brush,
                        FontWeight::MEDIUM,
                    )
                    .into(),
                );
            }
        } else if let Some(url) = photo.as_deref() {
            body_handled = true;
            let key = crate::gui::thumb_cache_key(url);
            if let Some(img) = self.images.get(&key) {
                let is_gif = msg.kind == crate::message_model::MessageKind::Gif
                    || crate::gui::animated_media::is_gif_bytes(img.as_bytes());
                let is_hd = !is_gif
                    && (msg.media_size.is_some_and(|[w, h]| w.max(h) >= 1000)
                        || msg.photo_original_url.is_some());
                let mut overlays: Vec<View> = vec![Image::new()
                    .source_data(img.clone())
                    .max_width(320.0)
                    .max_height(340.0)
                    .stretch(Stretch::Uniform)
                    .into()];
                if is_hd {
                    overlays.push(
                        Border::new()
                            .background(Brush::Solid(Color::argb(175, 16, 18, 22)))
                            .corner_radius(4.0)
                            .padding(Thickness::new(5.0, 1.0, 5.0, 1.0))
                            .margin(Thickness::new(8.0, 8.0, 0.0, 0.0))
                            .horizontal_alignment(HorizontalAlignment::Left)
                            .vertical_alignment(VerticalAlignment::Top)
                            .is_hit_test_visible(false)
                            .content(label(
                                "HD",
                                10.5,
                                Brush::Solid(Color::rgb(255, 255, 255)),
                                FontWeight::BOLD,
                            ))
                            .into(),
                    );
                }
                if is_cloud {
                    overlays.push(
                        Border::new()
                            .background(Brush::Solid(Color::argb(165, 16, 18, 22)))
                            .corner_radius(10.0)
                            .padding(Thickness::new(4.0, 3.0, 4.0, 3.0))
                            .margin(Thickness::new(8.0, 0.0, 0.0, 8.0))
                            .horizontal_alignment(HorizontalAlignment::Left)
                            .vertical_alignment(VerticalAlignment::Bottom)
                            .is_hit_test_visible(false)
                            .content(assets::on_cloud_icon(15.0))
                            .into(),
                    );
                }
                let img_grid = Grid::new()
                    .horizontal_alignment(HorizontalAlignment::Center)
                    .children(overlays);
                let img_card = if is_frameless_photo {
                    Border::new()
                        .corner_radius(8.0)
                        .border_brush(palette.border_brush())
                        .border_thickness(1.0)
                        .content(img_grid)
                } else {
                    Border::new()
                        .horizontal_alignment(HorizontalAlignment::Stretch)
                        .content(img_grid)
                };
                photo_view = Some(if msg.id.is_empty() {
                    img_card.into()
                } else {
                    Button::new()
                        .style(ButtonStyle::Subtle)
                        .resource_overrides(transparent_button_resources())
                        .padding(Thickness::uniform(0.0))
                        .min_width(0.0)
                        .min_height(0.0)
                        .background(Color::transparent())
                        .horizontal_alignment(if is_frameless_photo {
                            HorizontalAlignment::Left
                        } else {
                            HorizontalAlignment::Stretch
                        })
                        .horizontal_content_alignment(HorizontalAlignment::Center)
                        .automation_name("Xem ảnh")
                        .content(img_card)
                        .on_click(context.message(Message::OpenPhoto(msg.id.clone())))
                        .into()
                });
            } else if self.failed_images.contains(&key) {
                photo_view = Some(
                    Border::new()
                        .background(palette.quote_bg)
                        .corner_radius(8.0)
                        .padding(Thickness::new(14.0, 12.0, 14.0, 12.0))
                        .content(
                            StackPanel::new()
                                .orientation(Orientation::Horizontal)
                                .spacing(10.0)
                                .children((
                                    assets::image_error_icon(40.0),
                                    label(
                                        "Không thể tải ảnh.",
                                        self.scaled_font(12.5),
                                        palette.secondary(),
                                        FontWeight::NORMAL,
                                    )
                                    .vertical_alignment(VerticalAlignment::Center),
                                )),
                        )
                        .into(),
                );
            } else {
                photo_view = Some(
                    Border::new()
                        .background(palette.quote_bg)
                        .corner_radius(8.0)
                        .padding(Thickness::new(14.0, 12.0, 14.0, 12.0))
                        .content(
                            StackPanel::new()
                                .orientation(Orientation::Horizontal)
                                .spacing(8.0)
                                .children((
                                    ProgressRing::new()
                                        .width(16.0)
                                        .height(16.0)
                                        .is_indeterminate(true)
                                        .is_active(true),
                                    label(
                                        "Đang tải ảnh...",
                                        self.scaled_font(12.0),
                                        text_brush,
                                        FontWeight::NORMAL,
                                    ),
                                )),
                        )
                        .into(),
                );
            }
            if let Some(caption) = photo_caption_opt {
                let menu = self.message_menu_for_text(msg, thread, context);
                body_items.push(self.render_message_text(
                    MessageTextSpec {
                        thread,
                        msg,
                        text: &caption,
                        size: self.scaled_font(14.5),
                        brush: text_brush,
                        palette,
                    },
                    menu,
                    context,
                ));
            }
        } else if let Some(card) = call_card {
            body_handled = true;
            let subtitle_brush = if card.is_missed_or_failed {
                palette.danger_brush()
            } else {
                palette.secondary()
            };
            let call_card_w = if self.transcript_width > 0.0 {
                (self.transcript_width - 140.0).clamp(140.0, 220.0)
            } else {
                196.0
            };
            body_items.push(
                StackPanel::new()
                    .min_width(call_card_w)
                    .spacing(8.0)
                    .children((
                        label(
                            &card.title,
                            self.scaled_font(14.5),
                            text_brush,
                            FontWeight::SEMI_BOLD,
                        ),
                        StackPanel::new()
                            .orientation(Orientation::Horizontal)
                            .spacing(6.0)
                            .children((
                                Border::new()
                                    .vertical_alignment(VerticalAlignment::Center)
                                    .content(assets::call_icon(
                                        card.is_video,
                                        card.is_incoming,
                                        card.is_missed_or_failed,
                                        20.0,
                                    )),
                                label(
                                    &card.subtitle,
                                    self.scaled_font(13.0),
                                    subtitle_brush,
                                    FontWeight::NORMAL,
                                )
                                .vertical_alignment(VerticalAlignment::Center),
                            )),
                        Border::new()
                            .height(1.0)
                            .background(palette.border_brush())
                            .horizontal_alignment(HorizontalAlignment::Stretch),
                        Button::new()
                            .style(ButtonStyle::Subtle)
                            .horizontal_alignment(HorizontalAlignment::Stretch)
                            .horizontal_content_alignment(HorizontalAlignment::Center)
                            .padding(Thickness::new(0.0, 2.0, 0.0, 2.0))
                            .is_enabled(self.can_call(thread) && self.call.is_none())
                            .on_click(
                                context
                                    .message(Message::StartCall(thread.id.clone(), card.is_video)),
                            )
                            .content(label(
                                "Gọi lại",
                                self.scaled_font(14.0),
                                Brush::Solid(palette.link),
                                FontWeight::SEMI_BOLD,
                            )),
                    ))
                    .into(),
            );
        } else if crate::gui::winui_bridge::is_voice_message(msg) {
            body_handled = true;
            let voice = self
                .media
                .voice
                .as_ref()
                .filter(|voice| voice.msg_id() == msg.id);
            let duration = voice
                .map(|voice| voice.duration_secs())
                .or_else(|| crate::gui::winui_bridge::voice_duration(msg));
            let is_playing = voice.is_some_and(|v| !v.is_paused());
            let pending = self.media.voice_pending.as_deref() == Some(msg.id.as_str());
            let can_play = !msg.id.is_empty()
                && self.media.voice_pending.is_none()
                && msg.link_url.as_deref().is_some_and(media::web_url);
            let play_btn: View = if pending {
                Border::new()
                    .width(38.0)
                    .height(38.0)
                    .corner_radius(19.0)
                    .background(palette.accent_tonal_bg)
                    .content(
                        ProgressRing::new()
                            .width(16.0)
                            .height(16.0)
                            .is_indeterminate(true)
                            .is_active(true)
                            .horizontal_alignment(HorizontalAlignment::Center)
                            .vertical_alignment(VerticalAlignment::Center),
                    )
                    .into()
            } else {
                zalo_icon_button(
                    if is_playing {
                        assets::ZaloIcon::PauseCircle
                    } else {
                        assets::ZaloIcon::PlayCircle
                    },
                    34.0,
                    palette.accent,
                    palette,
                )
                .width(38.0)
                .height(38.0)
                .padding(0.0)
                .is_enabled(can_play)
                .automation_name(if is_playing {
                    "Tạm dừng tin nhắn thoại"
                } else {
                    "Phát tin nhắn thoại"
                })
                .on_click(context.message(Message::VoiceToggle(msg.id.clone())))
                .tooltip(if is_playing { "Tạm dừng" } else { "Phát" })
            };
            let bars: [f64; 10] = [8.0, 14.0, 20.0, 11.0, 18.0, 22.0, 13.0, 17.0, 10.0, 15.0];
            let wave = StackPanel::new()
                .orientation(Orientation::Horizontal)
                .spacing(3.0)
                .vertical_alignment(VerticalAlignment::Center)
                .children(
                    bars.iter()
                        .enumerate()
                        .map(|(i, &h)| {
                            Border::new()
                                .width(3.0)
                                .height(h)
                                .corner_radius(1.5)
                                .vertical_alignment(VerticalAlignment::Center)
                                .background(if is_playing && i < 6 {
                                    palette.accent
                                } else {
                                    palette.text_secondary
                                })
                                .opacity(if is_playing { 1.0 } else { 0.55 })
                                .into()
                        })
                        .collect::<Vec<View>>(),
                );
            let time_text = if let Some(v) = voice {
                format!(
                    "{}/{}",
                    format_duration(v.position_secs()),
                    format_duration(v.duration_secs())
                )
            } else {
                duration.map_or_else(|| "Thoại".to_owned(), format_duration)
            };
            let mut voice_items: Vec<View> = vec![
                play_btn,
                wave.into(),
                label(&time_text, 12.5, palette.secondary(), FontWeight::MEDIUM)
                    .vertical_alignment(VerticalAlignment::Center)
                    .into(),
            ];
            if let Some(v) = voice {
                let speed_label = match v.speed_x100() {
                    150 => "1.5x",
                    200 => "2x",
                    _ => "1x",
                };
                voice_items.push(
                    zalo_neutral_button(speed_label, palette)
                        .padding(Thickness::new(6.0, 2.0, 6.0, 2.0))
                        .min_width(0.0)
                        .min_height(24.0)
                        .on_click(context.message(Message::RichMessage(
                            rich_messages::Action::VoiceCycleSpeed,
                        )))
                        .into(),
                );
                voice_items.push(
                    zalo_icon_button(assets::ZaloIcon::StopCircle, 22.0, palette.danger, palette)
                        .width(26.0)
                        .height(26.0)
                        .padding(0.0)
                        .automation_name("Dừng tin nhắn thoại")
                        .on_click(context.message(Message::VoiceStop))
                        .tooltip("Dừng"),
                );
            }
            let mut voice_stack: Vec<View> = vec![StackPanel::new()
                .orientation(Orientation::Horizontal)
                .spacing(8.0)
                .margin(Thickness::new(0.0, 2.0, 2.0, 2.0))
                .children(voice_items)
                .into()];
            if let Some(v) = voice {
                voice_stack.push(
                    Slider::new()
                        .minimum(0.0)
                        .maximum(1.0)
                        .step_frequency(0.01)
                        .value(f64::from(v.progress().clamp(0.0, 1.0)))
                        .horizontal_alignment(HorizontalAlignment::Stretch)
                        .on_value_changed(context.callback(|val| {
                            Message::RichMessage(rich_messages::Action::VoiceSeek(val))
                        }))
                        .into(),
                );
            }
            body_items.push(StackPanel::new().spacing(4.0).children(voice_stack).into());
        } else if let Some(card) = contact_card {
            body_handled = true;
            let card_bg = if palette.is_dark {
                Color::rgb(11, 75, 156)
            } else {
                Color::rgb(14, 92, 178)
            };
            let avail_bubble_w = self.message_bubble_max_width();
            let card_w = avail_bubble_w.min(300.0);
            let white = Brush::Solid(Color::rgb(255, 255, 255));
            let soft_white = Brush::Solid(Color::argb(230, 224, 238, 255));
            let muted_white = Brush::Solid(Color::argb(180, 214, 232, 255));
            let avatar_img = card
                .avatar_url
                .as_deref()
                .and_then(crate::gui::avatar_cache_key)
                .and_then(|k| self.images.get(&k));
            let qr_key = card
                .qr_code_url
                .as_deref()
                .map(crate::gui::thumb_cache_key);
            let qr_img = qr_key.as_deref().and_then(|k| self.images.get(k));
            let qr_pending = qr_key
                .as_deref()
                .is_some_and(|k| self.pending_images.contains(k));
            let subtitle_text = card
                .phone
                .as_deref()
                .or(card.oa_short_link.as_deref())
                .unwrap_or("")
                .trim();
            let mut info_lines: Vec<View> = vec![label(
                &truncate_chars(&card.display_name, 48),
                self.scaled_font(16.5),
                white.clone(),
                FontWeight::BOLD,
            )
            .text_wrapping(TextWrapping::Wrap)
            .max_lines(2)
            .text_trimming(TextTrimming::CharacterEllipsis)
            .into()];
            if !subtitle_text.is_empty() {
                info_lines.push(
                    label(
                        &truncate_chars(subtitle_text, 36),
                        self.scaled_font(14.0),
                        soft_white,
                        FontWeight::NORMAL,
                    )
                    .max_lines(1)
                    .text_trimming(TextTrimming::CharacterEllipsis)
                    .into(),
                );
            }
            let header_row = Grid::new()
                .columns([GridLength::Auto, GridLength::STAR])
                .column_spacing(12.0)
                .children((
                    Grid::new()
                        .width(56.0)
                        .height(56.0)
                        .vertical_alignment(VerticalAlignment::Center)
                        .children((
                            render_avatar_image(avatar_img, &card.display_name, 54.0, palette)
                                .horizontal_alignment(HorizontalAlignment::Center)
                                .vertical_alignment(VerticalAlignment::Center),
                            Border::new()
                                .width(56.0)
                                .height(56.0)
                                .corner_radius(28.0)
                                .border_brush(Brush::Solid(Color::argb(96, 255, 255, 255)))
                                .border_thickness(1.5)
                                .is_hit_test_visible(false),
                        )),
                    StackPanel::new()
                        .grid_column(1)
                        .spacing(3.0)
                        .vertical_alignment(VerticalAlignment::Center)
                        .children(info_lines),
                ));
            let type_label = if card.is_oa {
                "Official Account"
            } else {
                "Tài khoản cá nhân"
            };
            let bottom_right: Option<View> = if let Some(img) = qr_img {
                Some(
                    Border::new()
                        .width(66.0)
                        .height(66.0)
                        .corner_radius(6.0)
                        .background(Brush::Solid(Color::rgb(255, 255, 255)))
                        .padding(Thickness::uniform(4.0))
                        .content(
                            Image::new()
                                .source_data(img.clone())
                                .width(58.0)
                                .height(58.0)
                                .stretch(Stretch::Uniform),
                        )
                        .into(),
                )
            } else if qr_pending {
                Some(
                    Border::new()
                        .width(66.0)
                        .height(66.0)
                        .corner_radius(6.0)
                        .background(Brush::Solid(Color::argb(235, 255, 255, 255)))
                        .content(
                            ProgressRing::new()
                                .width(22.0)
                                .height(22.0)
                                .is_indeterminate(true)
                                .is_active(true)
                                .horizontal_alignment(HorizontalAlignment::Center)
                                .vertical_alignment(VerticalAlignment::Center),
                        )
                        .into(),
                )
            } else {
                None
            };
            let mut bottom_items: Vec<View> = vec![label(
                type_label,
                self.scaled_font(11.5),
                muted_white,
                FontWeight::NORMAL,
            )
            .vertical_alignment(VerticalAlignment::Bottom)
            .into()];
            if let Some(qr_view) = bottom_right {
                bottom_items.push(
                    Border::new()
                        .grid_column(1)
                        .horizontal_alignment(HorizontalAlignment::Right)
                        .vertical_alignment(VerticalAlignment::Bottom)
                        .content(qr_view)
                        .into(),
                );
            }
            let top_body = StackPanel::new()
                .spacing(12.0)
                .children((
                    header_row,
                    Grid::new()
                        .columns([GridLength::STAR, GridLength::Auto])
                        .column_spacing(8.0)
                        .children(bottom_items),
                ));
            let has_valid_uid = crate::account_manager::is_safe_uin(&card.user_id)
                && card.user_id != "0";
            let top_section: View = if has_valid_uid {
                Button::new()
                    .style(ButtonStyle::Subtle)
                    .resource_overrides(transparent_button_resources())
                    .padding(Thickness::new(14.0, 14.0, 14.0, 12.0))
                    .min_width(0.0)
                    .min_height(0.0)
                    .horizontal_alignment(HorizontalAlignment::Stretch)
                    .horizontal_content_alignment(HorizontalAlignment::Stretch)
                    .automation_name("Xem thông tin danh thiếp")
                    .content(top_body)
                    .on_click(context.message(Message::OpenProfile(
                        card.user_id.clone(),
                        card.display_name.clone(),
                    )))
                    .into()
            } else {
                Border::new()
                    .padding(Thickness::new(14.0, 14.0, 14.0, 12.0))
                    .content(top_body)
                    .into()
            };
            let footer_btn_res = ResourceOverrides::new()
                .set("ButtonBackground", Color::transparent())
                .set("ButtonBackgroundPointerOver", Color::argb(28, 255, 255, 255))
                .set("ButtonBackgroundPressed", Color::argb(48, 255, 255, 255))
                .set("ButtonBorderBrush", Color::transparent())
                .set("ButtonBorderBrushPointerOver", Color::transparent())
                .set("ButtonBorderBrushPressed", Color::transparent())
                .set("SubtleFillColorSecondary", Color::argb(28, 255, 255, 255))
                .set("SubtleFillColorTertiary", Color::argb(48, 255, 255, 255))
                .set("ControlCornerRadius", CornerRadius::uniform(0.0));
            let make_card_btn = |text: &str, action: Message, ctx: &mut ViewContext<Self>| -> View {
                Button::new()
                    .style(ButtonStyle::Subtle)
                    .resource_overrides(footer_btn_res.clone())
                    .height(34.0)
                    .min_width(0.0)
                    .padding(Thickness::new(8.0, 0.0, 8.0, 0.0))
                    .horizontal_alignment(HorizontalAlignment::Stretch)
                    .horizontal_content_alignment(HorizontalAlignment::Center)
                    .automation_name(text)
                    .on_click(ctx.message(action))
                    .content(label(
                        text,
                        self.scaled_font(12.5),
                        white.clone(),
                        FontWeight::SEMI_BOLD,
                    ))
                    .into()
            };
            let footer_view: Option<View> = if has_valid_uid && card.user_id != self.user_uin {
                let is_friend = self.social.friend_ids.contains(&card.user_id);
                let left_action = if is_friend {
                    Some(("Gọi điện", Message::StartCall(card.user_id.clone(), false)))
                } else if !card.is_oa {
                    Some((
                        "Kết bạn",
                        Message::ContactRequest(
                            social::ContactRequest::Send,
                            card.user_id.clone(),
                        ),
                    ))
                } else {
                    None
                };
                let right_btn = make_card_btn(
                    "Nhắn tin",
                    Message::ProfileChat(card.user_id.clone(), card.display_name.clone()),
                    context,
                );
                let inner: View = if let Some((left_label, left_msg)) = left_action {
                    let left_btn = make_card_btn(left_label, left_msg, context);
                    Grid::new()
                        .columns([GridLength::STAR, GridLength::Auto, GridLength::STAR])
                        .children((
                            left_btn,
                            Border::new()
                                .grid_column(1)
                                .width(1.0)
                                .height(18.0)
                                .background(Brush::Solid(Color::argb(56, 255, 255, 255)))
                                .vertical_alignment(VerticalAlignment::Center),
                            Border::new().grid_column(2).content(right_btn),
                        ))
                        .into()
                } else {
                    right_btn
                };
                Some(
                    Border::new()
                        .background(Brush::Solid(Color::argb(48, 0, 0, 0)))
                        .border_brush(Brush::Solid(Color::argb(48, 255, 255, 255)))
                        .border_thickness(Thickness::new(0.0, 1.0, 0.0, 0.0))
                        .content(inner)
                        .into(),
                )
            } else {
                card.phone.as_ref().map(|phone| {
                    let copy_btn = make_card_btn(
                        "Sao chép số điện thoại",
                        Message::CopyPhone(phone.clone()),
                        context,
                    );
                    Border::new()
                        .background(Brush::Solid(Color::argb(48, 0, 0, 0)))
                        .border_brush(Brush::Solid(Color::argb(48, 255, 255, 255)))
                        .border_thickness(Thickness::new(0.0, 1.0, 0.0, 0.0))
                        .content(copy_btn)
                        .into()
                })
            };
            let mut card_rows: Vec<View> = vec![top_section];
            if let Some(fv) = footer_view {
                card_rows.push(fv);
            }
            body_items.push(
                Border::new()
                    .width(card_w)
                    .corner_radius(10.0)
                    .background(Brush::Solid(card_bg))
                    .border_brush(Brush::Solid(Color::argb(48, 255, 255, 255)))
                    .border_thickness(1.0)
                    .content(StackPanel::new().spacing(0.0).children(card_rows))
                    .into(),
            );
        } else if let Some((kind_label, file_name)) = attachment {
            body_handled = true;
            let kind_id = crate::gui::winui_bridge::attachment_kind_id(msg).unwrap_or("generic");
            let ext = crate::chat::attachment_file_extension(&file_name).to_ascii_uppercase();
            let size_text = crate::gui::winui_bridge::attachment_file_size(msg);
            if kind_id == "video" {
                let thumb_key = video::thumb_key(msg);
                let thumb = thumb_key
                    .as_ref()
                    .and_then(|key| self.images.get(key).cloned());
                let thumb_pending = thumb_key
                    .as_ref()
                    .is_some_and(|key| self.pending_images.contains(key));
                let duration_secs = crate::gui::winui_bridge::video_duration(msg);
                let max_video_w = self.message_bubble_max_width();
                let dims = msg.media_size.map(|[w, h]| (w, h)).or_else(|| {
                    thumb
                        .as_ref()
                        .and_then(|img| crate::winui::png_dimensions(img.as_bytes()))
                });
                let (preview_w, preview_h) = match dims {
                    Some((w, h)) if w > 0 && h > 0 => {
                        let wf = w as f64;
                        let hf = h as f64;
                        if hf > wf {
                            let mw = 240.0_f64.min(max_video_w);
                            let mh = 340.0_f64;
                            let scale = (mw / wf).min(mh / hf);
                            (
                                (wf * scale).clamp(150.0_f64.min(mw), mw),
                                (hf * scale).clamp(180.0_f64.min(mh), mh),
                            )
                        } else {
                            let mw = 320.0_f64.min(max_video_w);
                            let mh = 220.0_f64;
                            let scale = (mw / wf).min(mh / hf);
                            (
                                (wf * scale).clamp(180.0_f64.min(mw), mw),
                                (hf * scale).clamp(110.0_f64.min(mh), mh),
                            )
                        }
                    }
                    _ => {
                        let pw = 300.0_f64.min(max_video_w);
                        (pw, pw * 9.0 / 16.0)
                    }
                };
                let preview_content: View = if let Some(image) = thumb {
                    Image::new()
                        .source_data(image)
                        .width(preview_w)
                        .height(preview_h)
                        .stretch(Stretch::UniformToFill)
                        .is_hit_test_visible(false)
                        .into()
                } else if thumb_pending {
                    StackPanel::new()
                        .horizontal_alignment(HorizontalAlignment::Center)
                        .vertical_alignment(VerticalAlignment::Center)
                        .children((ProgressRing::new()
                            .width(26.0)
                            .height(26.0)
                            .is_active(true),))
                        .into()
                } else {
                    Border::new()
                        .horizontal_alignment(HorizontalAlignment::Center)
                        .vertical_alignment(VerticalAlignment::Center)
                        .is_hit_test_visible(false)
                        .content(assets::play_video_icon(56.0))
                        .into()
                };
                let mut overlays: Vec<View> = vec![preview_content];
                if thumb_pending || dims.is_some() || video::thumb_key(msg).is_some() {
                    overlays.push(
                        Border::new()
                            .horizontal_alignment(HorizontalAlignment::Center)
                            .vertical_alignment(VerticalAlignment::Center)
                            .is_hit_test_visible(false)
                            .content(assets::play_video_icon(56.0))
                            .into(),
                    );
                }
                let mut badge_parts: Vec<String> = Vec::new();
                if let Some(secs) = duration_secs {
                    badge_parts.push(format_duration(secs));
                }
                if let Some(sz) = size_text.as_deref() {
                    badge_parts.push(sz.to_string());
                }
                if !badge_parts.is_empty() {
                    overlays.push(
                        Border::new()
                            .background(Brush::Solid(Color::argb(175, 16, 18, 22)))
                            .corner_radius(6.0)
                            .padding(Thickness::new(6.0, 2.0, 6.0, 2.0))
                            .margin(Thickness::new(8.0, 0.0, 0.0, 8.0))
                            .horizontal_alignment(HorizontalAlignment::Left)
                            .vertical_alignment(VerticalAlignment::Bottom)
                            .is_hit_test_visible(false)
                            .content(label(
                                &badge_parts.join(" · "),
                                11.0,
                                Brush::Solid(Color::rgb(255, 255, 255)),
                                FontWeight::SEMI_BOLD,
                            ))
                            .into(),
                    );
                }
                if !msg.id.is_empty() {
                    if let Some((url, _)) = media::download_target(msg) {
                        let saving = self.media.saving.contains(&url);
                        let tip = if saving {
                            "Đang lưu…"
                        } else {
                            "Tải xuống"
                        };
                        let dl_res = ResourceOverrides::new()
                            .set("ButtonBackground", Color::transparent())
                            .set("ButtonBackgroundPointerOver", Color::argb(40, 255, 255, 255))
                            .set("ButtonBackgroundPressed", Color::argb(64, 255, 255, 255))
                            .set("ButtonBorderBrush", Color::transparent())
                            .set("ButtonBorderBrushPointerOver", Color::transparent())
                            .set("ButtonBorderBrushPressed", Color::transparent())
                            .set("ControlCornerRadius", CornerRadius::uniform(15.0));
                        overlays.push(
                            Border::new()
                                .width(30.0)
                                .height(30.0)
                                .corner_radius(15.0)
                                .background(Brush::Solid(Color::argb(165, 16, 18, 22)))
                                .margin(Thickness::new(0.0, 8.0, 8.0, 0.0))
                                .horizontal_alignment(HorizontalAlignment::Right)
                                .vertical_alignment(VerticalAlignment::Top)
                                .content(
                                    Button::new()
                                        .style(ButtonStyle::Subtle)
                                        .resource_overrides(dl_res)
                                        .width(30.0)
                                        .height(30.0)
                                        .min_width(0.0)
                                        .min_height(0.0)
                                        .padding(Thickness::uniform(0.0))
                                        .automation_name(tip)
                                        .is_enabled(!saving)
                                        .on_click(context.message(Message::SaveMedia(msg.id.clone())))
                                        .content(assets::zalo_icon(
                                            assets::ZaloIcon::Download,
                                            Color::rgb(255, 255, 255),
                                            15.0,
                                        ))
                                        .tooltip(tip),
                                )
                                .into(),
                        );
                    }
                }
                photo_view = Some(
                    Border::new()
                        .width(preview_w)
                        .height(preview_h)
                        .corner_radius(10.0)
                        .background(Brush::Solid(Color::rgb(24, 31, 46)))
                        .on_pointer_pressed(context.callback({
                            let id = msg.id.clone();
                            move |_: PointerEventInfo| Message::OpenVideo(id.clone())
                        }))
                        .content(Grid::new().children(overlays))
                        .into(),
                );
                if let Some(caption) = video_caption_opt {
                    let menu = self.message_menu_for_text(msg, thread, context);
                    body_items.push(self.render_message_text(
                        MessageTextSpec {
                            thread,
                            msg,
                            text: &caption,
                            size: self.scaled_font(14.5),
                            brush: text_brush,
                            palette,
                        },
                        menu,
                        context,
                    ));
                }
            } else {
            let meta = if let Some(size) = size_text {
                size
            } else if ext.is_empty() || kind_label.to_ascii_uppercase().contains(&ext) {
                kind_label.to_string()
            } else {
                format!("{kind_label} · {ext}")
            };
            let local_file_path = self.media.resolve_local_attachment_path(
                msg,
                &file_name,
                self.settings.winui_download_dir(),
            );
            let on_cloud = is_cloud
                || msg.link_url.as_deref().is_some_and(|u| {
                    u.contains("zdn.vn") || u.contains("zadn.vn") || u.contains("dlfl.vn")
                });
            let mut status_items: Vec<View> = vec![label(
                &meta,
                self.scaled_font(12.5),
                palette.secondary(),
                FontWeight::NORMAL,
            )
            .vertical_alignment(VerticalAlignment::Center)
            .into()];
            if local_file_path.is_some() {
                status_items.push(
                    StackPanel::new()
                        .orientation(Orientation::Horizontal)
                        .spacing(4.0)
                        .vertical_alignment(VerticalAlignment::Center)
                        .children((
                            Border::new()
                                .vertical_alignment(VerticalAlignment::Center)
                                .content(assets::zalo_icon(
                                    assets::ZaloIcon::CheckCircleLine,
                                    palette.success,
                                    14.0,
                                )),
                            label(
                                "Đã có trên máy",
                                self.scaled_font(12.5),
                                Brush::Solid(palette.success),
                                FontWeight::NORMAL,
                            )
                            .vertical_alignment(VerticalAlignment::Center),
                        ))
                        .into(),
                );
            } else if on_cloud {
                status_items.push(
                    StackPanel::new()
                        .orientation(Orientation::Horizontal)
                        .spacing(4.0)
                        .vertical_alignment(VerticalAlignment::Center)
                        .children((
                            Border::new()
                                .vertical_alignment(VerticalAlignment::Center)
                                .content(assets::on_cloud_icon(14.0)),
                            label(
                                "Đã có trên Cloud",
                                self.scaled_font(12.5),
                                palette.secondary(),
                                FontWeight::NORMAL,
                            )
                            .vertical_alignment(VerticalAlignment::Center),
                        ))
                        .into(),
                );
            }
            let status_meta_view = StackPanel::new()
                .orientation(Orientation::Horizontal)
                .spacing(6.0)
                .vertical_alignment(VerticalAlignment::Center)
                .children(status_items);
            let btn_box_bg = if palette.is_dark {
                Brush::Solid(Color::rgb(34, 38, 43))
            } else {
                palette.header()
            };
            let btn_box_border = if palette.is_dark {
                Brush::Solid(Color::rgb(78, 81, 85))
            } else {
                palette.border_brush()
            };
            let folder_tip = if local_file_path.is_some() {
                "Mở thư mục chứa tệp"
            } else {
                "Mở thư mục tải xuống"
            };
            let mut action_btns: Vec<View> = vec![Border::new()
                .width(24.0)
                .height(24.0)
                .corner_radius(4.0)
                .background(btn_box_bg.clone())
                .border_brush(btn_box_border.clone())
                .border_thickness(1.0)
                .content(
                    zalo_icon_button(
                        assets::ZaloIcon::FolderLine,
                        14.5,
                        palette.text_primary,
                        palette,
                    )
                    .padding(0.0)
                    .min_width(0.0)
                    .min_height(0.0)
                    .horizontal_alignment(HorizontalAlignment::Stretch)
                    .vertical_alignment(VerticalAlignment::Stretch)
                    .automation_name(folder_tip)
                    .on_click(context.message(Message::RevealFileOrDownloadFolder(
                        local_file_path.clone(),
                    )))
                    .tooltip(folder_tip),
                )
                .into()];
            if !msg.id.is_empty() {
                if let Some((url, _)) = media::download_target(msg) {
                    let saving = self.media.saving.contains(&url);
                    let tip = if saving {
                        "Đang lưu…"
                    } else {
                        "Tải xuống"
                    };
                    action_btns.push(
                        Border::new()
                            .width(24.0)
                            .height(24.0)
                            .corner_radius(4.0)
                            .background(btn_box_bg)
                            .border_brush(btn_box_border)
                            .border_thickness(1.0)
                            .content(
                                zalo_icon_button(
                                    assets::ZaloIcon::Download,
                                    14.5,
                                    palette.text_primary,
                                    palette,
                                )
                                .padding(0.0)
                                .min_width(0.0)
                                .min_height(0.0)
                                .horizontal_alignment(HorizontalAlignment::Stretch)
                                .vertical_alignment(VerticalAlignment::Stretch)
                                .automation_name(tip)
                                .is_enabled(!saving)
                                .on_click(context.message(Message::SaveMedia(msg.id.clone())))
                                .tooltip(tip),
                            )
                            .into(),
                    );
                }
            }
            body_items.push(
                Grid::new()
                    .columns([GridLength::Auto, GridLength::STAR])
                    .column_spacing(10.0)
                    .children((
                        Border::new()
                            .vertical_alignment(VerticalAlignment::Center)
                            .margin(Thickness::new(-8.0, -4.0, -8.0, -4.0))
                            .content(assets::file_badge_icon(kind_id, &ext, 56.0)),
                        StackPanel::new()
                            .grid_column(1)
                            .spacing(4.0)
                            .vertical_alignment(VerticalAlignment::Center)
                            .children((
                                label(
                                    &truncate_chars(&file_name, 72),
                                    self.scaled_font(14.0),
                                    text_brush,
                                    FontWeight::SEMI_BOLD,
                                )
                                .text_wrapping(TextWrapping::Wrap)
                                .max_lines(2)
                                .text_trimming(TextTrimming::CharacterEllipsis),
                                Grid::new()
                                    .columns([GridLength::STAR, GridLength::Auto])
                                    .column_spacing(14.0)
                                    .children((
                                        Border::new()
                                            .vertical_alignment(VerticalAlignment::Center)
                                            .content(status_meta_view),
                                        StackPanel::new()
                                            .grid_column(1)
                                            .orientation(Orientation::Horizontal)
                                            .spacing(5.0)
                                            .vertical_alignment(VerticalAlignment::Center)
                                            .children(action_btns),
                                    )),
                            )),
                    ))
                    .into(),
            );
            }
        } else if let Some(ref loc) = msg.location {
            body_handled = true;
            body_items.push(self.render_location_card(
                loc,
                self.message_bubble_max_width(),
                palette,
                context,
            ));
        } else if let Some(pref) = (!is_recalled).then(|| crate::poll::poll_ref(msg)).flatten() {
            body_handled = true;
            body_items.push(self.render_poll_card(
                &pref,
                self.message_bubble_max_width(),
                palette,
                context,
            ));
        } else if let Some(oa_card) = (!is_recalled)
            .then(|| self.rich.oa_cards.get(&msg.id).cloned().or_else(|| crate::gui::winui_bridge::extract_oa_card(msg)))
            .flatten()
        {
            body_handled = true;
            body_items.push(self.render_oa_card(
                &oa_card,
                self.message_bubble_max_width(),
                palette,
                context,
            ));
        }

        let trimmed_text = msg.text.trim();
        let show_plain_text = !body_handled
            && !is_recalled
            && !trimmed_text.is_empty()
            && trimmed_text != "[Nhãn dán]";
        if let (true, Some(recalled_label)) = (is_recalled && !body_handled, recalled_label) {
            let preserved = msg
                .text
                .trim()
                .strip_prefix("[Đã thu hồi]")
                .map(str::trim)
                .filter(|s| !s.is_empty());
            body_items.push(
                label(
                    recalled_label,
                    self.scaled_font(14.5),
                    palette.secondary(),
                    FontWeight::NORMAL,
                )
                .into(),
            );
            if let Some(orig) = preserved {
                body_items.push(
                    Border::new()
                        .margin(Thickness::new(0.0, 4.0, 0.0, 0.0))
                        .padding(Thickness::new(8.0, 4.0, 8.0, 4.0))
                        .corner_radius(6.0)
                        .background(palette.quote_bg)
                        .content(StackPanel::new().spacing(2.0).children((
                            label(
                                "Nội dung gốc được giữ lại (chống thu hồi)",
                                10.5,
                                Brush::Solid(palette.link),
                                FontWeight::SEMI_BOLD,
                            ),
                            label(orig, self.scaled_font(13.0), palette.primary(), FontWeight::NORMAL)
                                .text_wrapping(TextWrapping::Wrap)
                                .is_text_selection_enabled(true),
                        )))
                        .into(),
                );
            }
        } else if show_plain_text {
            if let Some(rich_view) = self.render_markdown_code_or_table(
                &msg.text,
                self.scaled_font(14.5),
                text_brush.clone(),
                palette,
                context,
            ) {
                body_items.push(rich_view);
            } else {
                let menu = self.message_menu_for_text(msg, thread, context);
                body_items.push(self.render_message_text(
                    MessageTextSpec {
                        thread,
                        msg,
                        text: &msg.text,
                        size: self.scaled_font(15.0),
                        brush: text_brush,
                        palette,
                    },
                    menu,
                    context,
                ));
            }
        } else if !body_handled {
            body_items.push(
                label(
                    "[Tin nhắn]",
                    self.scaled_font(14.5),
                    text_brush,
                    FontWeight::NORMAL,
                )
                .into(),
            );
        }
        if !is_recalled {
            if let Some(trans_view) = self.render_translation_block(&msg.id, palette, context) {
                body_items.push(trans_view);
            }
        }
        if !body_handled && !is_recalled {
            if let (Some(url), Some(title)) = (
                msg.link_url.as_deref().filter(|u| media::web_url(u)),
                msg.link_title
                    .as_deref()
                    .map(str::trim)
                    .filter(|s| !s.is_empty()),
            ) {
                let host = reqwest::Url::parse(url)
                    .ok()
                    .and_then(|u| u.host_str().map(str::to_owned))
                    .unwrap_or_default();
                let mut lp_lines: Vec<View> = vec![label(
                    &truncate_chars(title, 90),
                    13.5,
                    palette.primary(),
                    FontWeight::SEMI_BOLD,
                )
                .text_wrapping(TextWrapping::Wrap)
                .max_lines(2)
                .into()];
                if let Some(desc) = msg
                    .link_desc
                    .as_deref()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                {
                    lp_lines.push(
                        label(
                            &truncate_chars(desc, 120),
                            12.5,
                            palette.secondary(),
                            FontWeight::NORMAL,
                        )
                        .text_wrapping(TextWrapping::Wrap)
                        .max_lines(2)
                        .into(),
                    );
                }
                if !host.is_empty() {
                    lp_lines.push(
                        label(&host, 12.0, Brush::Solid(palette.link), FontWeight::NORMAL)
                            .max_lines(1)
                            .text_trimming(TextTrimming::CharacterEllipsis)
                            .into(),
                    );
                }
                let lp_card = Border::new()
                    .background(if outgoing {
                        palette.quote_out_bg
                    } else {
                        palette.quote_in_bg
                    })
                    .corner_radius(6.0)
                    .padding(Thickness::new(10.0, 7.0, 10.0, 7.0))
                    .content(StackPanel::new().spacing(2.0).children(lp_lines));
                if let Some(safe_url) = crate::winui::normalize_clickable_web_url(url) {
                    body_items.push(
                        Border::new()
                            .pointer_cursor(InputSystemCursorShape::Hand)
                            .allow_focus_on_interaction(false)
                            .content(
                                Button::new()
                                    .style(ButtonStyle::Subtle)
                                    .resource_overrides(transparent_button_resources())
                                    .padding(Thickness::uniform(0.0))
                                    .min_width(0.0)
                                    .min_height(0.0)
                                    .background(Color::transparent())
                                    .horizontal_alignment(HorizontalAlignment::Stretch)
                                    .horizontal_content_alignment(HorizontalAlignment::Stretch)
                                    .automation_name(title)
                                    .on_click(context.message(Message::OpenExternalUrl(
                                        safe_url.clone(),
                                    )))
                                    .content(lp_card)
                                    .tooltip(safe_url),
                            )
                            .into(),
                    );
                }
            }
        }

        let mut reaction_counts: Vec<(String, u64)> = if !msg.reaction_summaries.is_empty() {
            msg.reaction_summaries
                .iter()
                .map(|summary| {
                    let emoji = if summary.emoji.trim().is_empty() {
                        "•"
                    } else {
                        summary.emoji.trim()
                    };
                    (emoji.to_string(), summary.count.max(1))
                })
                .collect()
        } else {
            let mut grouped: Vec<(String, u64)> = Vec::new();
            for raw in &msg.reactions {
                let key = raw.trim();
                if key.is_empty() {
                    continue;
                }
                if let Some((_, count)) = grouped.iter_mut().find(|(emoji, _)| emoji == key) {
                    *count = count.saturating_add(1);
                } else {
                    grouped.push((key.to_string(), 1));
                }
            }
            grouped
        };
        reaction_counts.sort_unstable_by_key(|&(_, count)| std::cmp::Reverse(count));
        let total_reactions: u64 = reaction_counts.iter().map(|(_, count)| *count).sum();
        let reaction_tooltip =
            crate::winui::format_reaction_tooltip(&msg.reaction_summaries, &msg.reactions, |uid| {
                self.resolve_reactor_name(thread, uid)
            });
        let reaction_pill: Option<View> = (total_reactions > 0).then(|| {
            let mut pill_items: Vec<View> = reaction_counts
                .iter()
                .take(3)
                .map(|(emoji, _)| assets::reaction_emoji_view(emoji, 16.0))
                .collect();
            pill_items.push(
                TextBlock::new()
                    .text(total_reactions.to_string())
                    .font_size(12.0)
                    .font_weight(FontWeight::SEMI_BOLD)
                    .foreground(palette.primary())
                    .vertical_alignment(VerticalAlignment::Center)
                    .margin(Thickness::new(2.0, 0.0, 0.0, 0.0))
                    .into(),
            );
            let pill = Border::new()
                .background(palette.reaction_bg)
                .border_brush(palette.reaction_border_brush())
                .border_thickness(1.0)
                .height(24.0)
                .corner_radius(12.0)
                .padding(Thickness::new(6.0, 0.0, 7.0, 0.0))
                .vertical_alignment(VerticalAlignment::Bottom)
                .content(
                    StackPanel::new()
                        .orientation(Orientation::Horizontal)
                        .spacing(2.0)
                        .vertical_alignment(VerticalAlignment::Center)
                        .children(pill_items),
                );
            let pill_btn = Button::new()
                .style(ButtonStyle::Subtle)
                .resource_overrides(transparent_button_resources())
                .padding(0.0)
                .min_width(0.0)
                .min_height(0.0)
                .vertical_alignment(VerticalAlignment::Bottom)
                .on_click(context.message(Message::RichMessage(
                    rich_messages::Action::OpenReactionsDialog(thread.id.clone(), msg.id.clone()),
                )))
                .content(pill);
            match reaction_tooltip.as_deref() {
                Some(tip) => pill_btn.tooltip(tip),
                None => pill_btn.into(),
            }
        });
        let msg_can_react = message_actions::can_react(msg);
        let has_reaction_pill = reaction_pill.is_some();

        let mut meta = msg.time.clone();
        if msg.edited && !meta.is_empty() {
            meta.push_str(" · đã sửa");
        } else if msg.edited {
            meta = "đã sửa".to_string();
        }
        let delivery_pill: Option<View> = if show_delivery && outgoing {
            use crate::message_model::DeliveryState as D;
            crate::winui::separated_delivery_status(msg.delivery).map(|(caption, is_error)| {
                let icon = match msg.delivery {
                    D::Pending => assets::ZaloIcon::Clock,
                    D::ServerAccepted => assets::ZaloIcon::Check,
                    D::Delivered | D::Read => assets::ZaloIcon::DuoCheck,
                    D::Failed => assets::ZaloIcon::Close,
                    D::Unknown | D::DeliveryUnknown => assets::ZaloIcon::Check,
                };
                let pill_bg = if is_error {
                    Brush::Solid(palette.danger)
                } else {
                    Brush::Solid(palette.date_pill_bg)
                };
                let text_color = if is_error {
                    Color::rgb(255, 255, 255)
                } else {
                    palette.date_pill_text
                };
                let icon_color = if is_error {
                    Color::rgb(255, 255, 255)
                } else if matches!(msg.delivery, D::Read) && palette.is_dark {
                    palette.link
                } else {
                    palette.date_pill_text
                };
                Border::new()
                    .height(24.0)
                    .corner_radius(12.0)
                    .padding(Thickness::new(9.0, 0.0, 10.0, 0.0))
                    .background(pill_bg)
                    .horizontal_alignment(HorizontalAlignment::Right)
                    .content(
                        StackPanel::new()
                            .orientation(Orientation::Horizontal)
                            .spacing(4.0)
                            .vertical_alignment(VerticalAlignment::Center)
                            .children((
                                Border::new()
                                    .vertical_alignment(VerticalAlignment::Center)
                                    .content(assets::zalo_icon(icon, icon_color, 13.5)),
                                label(caption, 12.0, Brush::Solid(text_color), FontWeight::MEDIUM)
                                    .vertical_alignment(VerticalAlignment::Center),
                            )),
                    )
                    .into()
            })
        } else {
            None
        };
        let meta_view: Option<View> = ((show_time || msg.edited) && !meta.is_empty()).then(|| {
            let inner = TextBlock::new()
                .text(&meta)
                .font_size(12.0)
                .foreground(palette.secondary())
                .vertical_alignment(VerticalAlignment::Center);
            if is_floating_meta {
                Border::new()
                    .background(palette.header())
                    .border_brush(palette.border_subtle_brush())
                    .border_thickness(1.0)
                    .corner_radius(10.0)
                    .padding(Thickness::new(7.0, 2.0, 7.0, 2.0))
                    .horizontal_alignment(if outgoing {
                        HorizontalAlignment::Right
                    } else {
                        HorizontalAlignment::Left
                    })
                    .content(inner)
                    .into()
            } else {
                inner.margin(Thickness::new(0.0, 2.0, 0.0, 0.0)).into()
            }
        });

        let bubble_bg = if outgoing {
            Brush::Solid(palette.bubble_out)
        } else {
            Brush::Solid(palette.bubble_in)
        };
        let bubble_border = if outgoing {
            Brush::Solid(palette.bubble_out_border)
        } else {
            Brush::Solid(palette.bubble_in_border)
        };
        let bubble_radius = CornerRadius::uniform(if palette.is_dark { 5.5 } else { 6.5 });
        let max_bubble_w = self.message_bubble_max_width();

        let has_floating_footer = is_floating_meta && meta_view.is_some();
        let footer_meta_row: Option<View> = meta_view;

        let bubble = if is_sticker_only {
            let mut stack = header_items;
            stack.extend(body_items);
            if let Some(row) = footer_meta_row {
                stack.push(row);
            }
            Border::new()
                .background(Color::transparent())
                .border_thickness(0.0)
                .padding(Thickness::uniform(0.0))
                .content(StackPanel::new().spacing(4.0).children(stack))
        } else if is_frameless_media {
            let mut stack = header_items;
            if let Some(pv) = photo_view {
                stack.push(pv);
            }
            if let Some(row) = footer_meta_row {
                stack.push(row);
            }
            Border::new()
                .background(Color::transparent())
                .border_thickness(0.0)
                .padding(Thickness::uniform(0.0))
                .max_width(max_bubble_w)
                .content(StackPanel::new().spacing(4.0).children(stack))
        } else if is_full_bleed_media {
            let media_card_max_w = match msg.media_size {
                Some([w, h]) if w > 0 && h > 0 => {
                    ((w as f64 / h as f64) * 340.0).clamp(210.0, 320.0)
                }
                _ => 320.0,
            };
            let mut stack: Vec<View> = Vec::new();
            if !header_items.is_empty() {
                stack.push(
                    Border::new()
                        .padding(Thickness::new(12.0, 7.0, 12.0, 5.0))
                        .content(StackPanel::new().spacing(4.0).children(header_items))
                        .into(),
                );
            }
            if let Some(pv) = photo_view {
                stack.push(pv);
            }
            let mut footer = body_items;
            if let Some(row) = footer_meta_row {
                footer.push(row);
            }
            if !footer.is_empty() {
                stack.push(
                    Border::new()
                        .padding(Thickness::new(
                            12.0,
                            8.0,
                            12.0,
                            crate::winui::reaction_bubble_bottom_padding(
                                9.0,
                                has_reaction_pill,
                                msg_can_react,
                            ),
                        ))
                        .content(StackPanel::new().spacing(4.0).children(footer))
                        .into(),
                );
            }
            wrap_official_bubble_card(
                Border::new()
                    .background(bubble_bg.clone())
                    .border_brush(bubble_border)
                    .border_thickness(1.0)
                    .corner_radius(bubble_radius)
                    .padding(Thickness::uniform(0.0))
                    .max_width(media_card_max_w.min(max_bubble_w))
                    .content(StackPanel::new().spacing(0.0).children(stack)),
                bubble_bg,
                palette,
            )
        } else if is_frameless_contact {
            let mut outer = header_items;
            outer.extend(body_items);
            if let Some(row) = footer_meta_row {
                outer.push(row);
            }
            Border::new()
                .background(Color::transparent())
                .border_thickness(0.0)
                .padding(Thickness::uniform(0.0))
                .max_width(max_bubble_w)
                .content(StackPanel::new().spacing(4.0).children(outer))
        } else if is_call_card {
            let mut card_stack = header_items;
            card_stack.extend(body_items);
            let card_border = wrap_official_bubble_card(
                Border::new()
                    .background(bubble_bg.clone())
                    .border_brush(bubble_border)
                    .border_thickness(1.0)
                    .corner_radius(bubble_radius)
                    .padding(Thickness::new(12.0, 9.0, 12.0, 8.0))
                    .max_width(max_bubble_w)
                    .content(StackPanel::new().spacing(4.0).children(card_stack)),
                bubble_bg,
                palette,
            );
            let mut outer: Vec<View> = vec![card_border.into()];
            if let Some(row) = footer_meta_row {
                outer.push(row);
            }
            Border::new()
                .background(Color::transparent())
                .border_thickness(0.0)
                .padding(Thickness::uniform(0.0))
                .content(StackPanel::new().spacing(4.0).children(outer))
        } else {
            let mut stack = header_items;
            stack.extend(body_items);
            if let Some(row) = footer_meta_row {
                stack.push(row);
            }
            let reaction_min_w =
                crate::winui::bubble_min_width_for_reactions(reaction_counts.len(), total_reactions);
            let (padding, spacing, min_w) = if is_file_card {
                (
                    Thickness::new(
                        12.0,
                        12.0,
                        12.0,
                        crate::winui::reaction_bubble_bottom_padding(
                            12.0,
                            has_reaction_pill,
                            msg_can_react,
                        ),
                    ),
                    4.0,
                    396.0_f64.min(max_bubble_w).max(reaction_min_w),
                )
            } else {
                let (pad_l, pad_t, pad_r, pad_b) =
                    crate::winui::standard_bubble_padding(has_reaction_pill, msg_can_react);
                (
                    Thickness::new(pad_l, pad_t, pad_r, pad_b),
                    4.0,
                    reaction_min_w,
                )
            };
            wrap_official_bubble_card(
                Border::new()
                    .background(bubble_bg.clone())
                    .border_brush(bubble_border)
                    .border_thickness(1.0)
                    .corner_radius(bubble_radius)
                    .padding(padding)
                    .min_width(min_w)
                    .max_width(max_bubble_w)
                    .content(StackPanel::new().spacing(spacing).children(stack)),
                bubble_bg,
                palette,
            )
        };

        let alignment = if outgoing {
            HorizontalAlignment::Right
        } else {
            HorizontalAlignment::Left
        };
        let is_standalone_card = is_file_card
            || is_full_bleed_media
            || is_frameless_media
            || is_call_card
            || is_frameless_contact
            || is_sticker_only;
        let body = self
            .render_message_with_actions(
                bubble,
                reaction_pill,
                has_floating_footer,
                is_last_in_group,
                is_standalone_card,
                msg,
                thread,
                palette,
                context,
            )
            .horizontal_alignment(alignment);
        if outgoing {
            if let Some(status_pill) = delivery_pill {
                let status_gap = if msg.id.is_empty() && !has_reaction_pill {
                    6.0
                } else {
                    2.0
                };
                return Border::new()
                    .margin(Thickness::new(0.0, top_gap, 0.0, 0.0))
                    .content(
                        StackPanel::new()
                            .spacing(status_gap)
                            .horizontal_alignment(HorizontalAlignment::Right)
                            .children((body, status_pill)),
                    );
            }
            return Border::new()
                .margin(Thickness::new(0.0, top_gap, 0.0, 0.0))
                .content(body);
        }
        let avatar = if show_sender {
            let key = member_avatar
                .as_deref()
                .and_then(crate::gui::avatar_cache_key);
            let avatar_view =
                self.render_avatar(key.as_deref(), &resolved_sender_name, 40.0, palette);
            if let Some((uid, name)) = sender_profile {
                Border::new()
                    .vertical_alignment(VerticalAlignment::Top)
                    .pointer_cursor(InputSystemCursorShape::Hand)
                    .allow_focus_on_interaction(false)
                    .content(
                        Button::new()
                            .style(ButtonStyle::Subtle)
                            .resource_overrides(transparent_button_resources())
                            .padding(Thickness::uniform(0.0))
                            .min_width(0.0)
                            .min_height(0.0)
                            .width(40.0)
                            .height(40.0)
                            .automation_name(&format!("Xem thông tin {name}"))
                            .on_click(context.message(Message::OpenProfile(uid, name.clone())))
                            .content(avatar_view)
                            .tooltip(format!("Xem thông tin {name}")),
                    )
            } else {
                avatar_view.vertical_alignment(VerticalAlignment::Top)
            }
        } else {
            Border::new()
        };
        Border::new()
            .margin(Thickness::new(0.0, top_gap, 0.0, 0.0))
            .content(
                Grid::new()
                    .columns([GridLength::Pixel(40.0), GridLength::STAR])
                    .column_spacing(10.0)
                    .children((avatar, body.grid_column(1))),
            )
    }

    pub(super) fn render_lock_settings(&self, palette: &Palette, context: &mut ViewContext<Self>) -> View {
        use super::lock::LockSettingsAction as Action;
        use zeroize::Zeroizing;

        let config = &self.app_lock_config;
        let fields = &self.lock_settings;
        let mut items: Vec<View> = Vec::new();
        if config.enabled {
            items.push(settings_row(
                "Tự khóa khi không hoạt động",
                settings_combo(
                    "Tự khóa khi không hoạt động",
                    ["Không tự khóa", "5 phút", "15 phút", "30 phút"],
                    crate::app_lock::IDLE_PRESETS_SECS
                        .iter()
                        .position(|&secs| secs == config.idle_timeout_secs),
                    context.callback(|index| Message::LockSettings(Action::Idle(index))),
                ),
                palette,
            ));
            items.push(settings_row(
                "Khóa khi máy thức dậy",
                zalo_switch(
                    "Khóa khi máy thức dậy",
                    config.lock_on_sleep,
                    palette,
                    context.callback(|value| Message::LockSettings(Action::LockOnSleep(value))),
                ),
                palette,
            ));
            items.push(settings_row(
                "Ẩn nội dung thông báo khi khóa",
                zalo_switch(
                    "Ẩn nội dung thông báo khi khóa",
                    config.hide_notifications_when_locked,
                    palette,
                    context.callback(|value| {
                        Message::LockSettings(Action::HideNotifications(value))
                    }),
                ),
                palette,
            ));
            items.push(settings_row(
                "Khóa ngay",
                zalo_neutral_button("Khóa ngay (Ctrl+L)", palette)
                    .on_click(context.message(Message::LockSettings(Action::LockNow)))
                    .into(),
                palette,
            ));
            items.push(settings_row(
                "Mã khóa hiện tại",
                PasswordBox::new()
                    .automation_name("Mã khóa hiện tại")
                    .max_width(218.0)
                    .min_width(132.0)
                    .password(fields.current.as_str())
                    .password_reveal_mode(PasswordRevealMode::Hidden)
                    .on_password_changed(context.callback(|value: Rc<str>| {
                        Message::LockSettings(Action::Current(Zeroizing::new(value.to_string())))
                    }))
                    .into(),
                palette,
            ));
        }
        items.push(settings_row(
            "Loại mã khóa",
            settings_combo(
                "Loại mã khóa",
                ["PIN 4 chữ số", "Mật khẩu (4–32 ký tự)"],
                Some(usize::from(fields.custom)),
                context.callback(|index| Message::LockSettings(Action::Mode(index))),
            ),
            palette,
        ));
        items.push(settings_row(
            "Mã khóa mới",
            PasswordBox::new()
                .automation_name("Mã khóa mới")
                .max_width(218.0)
                .min_width(132.0)
                .password(fields.replacement.as_str())
                .password_reveal_mode(PasswordRevealMode::Hidden)
                .on_password_changed(context.callback(|value: Rc<str>| {
                    Message::LockSettings(Action::Replacement(Zeroizing::new(value.to_string())))
                }))
                .into(),
            palette,
        ));
        items.push(settings_row(
            "Xác nhận mã khóa mới",
            PasswordBox::new()
                .automation_name("Xác nhận mã khóa mới")
                .max_width(218.0)
                .min_width(132.0)
                .password(fields.confirmation.as_str())
                .password_reveal_mode(PasswordRevealMode::Hidden)
                .on_password_changed(context.callback(|value: Rc<str>| {
                    Message::LockSettings(Action::Confirmation(Zeroizing::new(value.to_string())))
                }))
                .into(),
            palette,
        ));
        let save = zalo_primary_button(
            if config.enabled {
                "Đổi mã khóa"
            } else {
                "Bật khóa ứng dụng"
            },
            palette,
        )
        .is_enabled(
            !fields.replacement.is_empty()
                && !fields.confirmation.is_empty()
                && (!config.enabled || !fields.current.is_empty()),
        )
        .on_click(context.message(Message::LockSettings(Action::SavePasscode)));
        let disable = zalo_danger_button("Tắt khóa", palette, true)
            .is_enabled(!fields.current.is_empty())
            .on_click(context.message(Message::LockSettings(Action::Disable)));
        items.push(settings_row(
            "Áp dụng",
            if config.enabled {
                StackPanel::new()
                    .orientation(Orientation::Horizontal)
                    .spacing(8.0)
                    .children((save, disable))
                    .into()
            } else {
                save.into()
            },
            palette,
        ));
        settings_section("Khóa ứng dụng", items, palette)
    }

    fn settings_body(&self, palette: &Palette, context: &mut ViewContext<Self>) -> Vec<View> {
        let mut body: Vec<View> = Vec::new();
        let lang = crate::gui::UiLang::from_setting(&self.settings.language);
        match self.settings_category {
            0 => {
                let lang_index = if self.settings.language.eq_ignore_ascii_case("english") {
                    Some(1)
                } else {
                    Some(0)
                };
                body.push(settings_section(
                    lang.pick("Ngôn ngữ", "Language"),
                    vec![settings_row(
                        lang.pick("Thay đổi ngôn ngữ", "Display language"),
                        settings_combo(
                            lang.pick("Thay đổi ngôn ngữ", "Display language"),
                            ["Tiếng Việt", "English"],
                            lang_index,
                            context.callback(Message::LanguageSelected),
                        ),
                        palette,
                    )],
                    palette,
                ));
                body.push(settings_section(
                    lang.pick("Khởi động & ghi nhớ tài khoản", "Startup & sign-in"),
                    vec![
                        settings_row(
                            lang.pick("Khởi động Zaslop khi mở máy", "Start Zaslop with Windows"),
                            zalo_switch(
                                lang.pick(
                                    "Khởi động Zaslop khi mở máy",
                                    "Start Zaslop with Windows",
                                ),
                                self.settings.autostart_on_boot,
                                palette,
                                context.callback(Message::AutostartToggled),
                            ),
                            palette,
                        ),
                        settings_row(
                            lang.pick("Ghi nhớ tài khoản đăng nhập", "Remember sign-in"),
                            zalo_switch(
                                lang.pick("Ghi nhớ tài khoản đăng nhập", "Remember sign-in"),
                                self.settings.remember_login,
                                palette,
                                context.callback(Message::RememberLoginToggled),
                            ),
                            palette,
                        ),
                    ],
                    palette,
                ));
            }
            1 => {
                let account_name = if self.user_name.trim().is_empty() {
                    "Tài khoản hiện tại"
                } else {
                    self.user_name.trim()
                };
                let info = StackPanel::new().spacing(1.0).children((
                    label(account_name, 13.5, palette.primary(), FontWeight::SEMI_BOLD),
                    label(
                        &format!("Zalo ID: {}", self.user_uin),
                        11.5,
                        palette.secondary(),
                        FontWeight::NORMAL,
                    ),
                ));
                body.push(settings_section(
                    "Tài khoản hiện tại",
                    vec![
                        settings_row("Hồ sơ Zalo", info.into(), palette),
                        settings_row(
                            "Thêm tài khoản",
                            settings_action_button(
                                "Thêm tài khoản",
                                false,
                                palette,
                                context.message(Message::AddAccount),
                            ),
                            palette,
                        ),
                        settings_row(
                            "Đăng xuất",
                            zalo_danger_button("Đăng xuất", palette, true)
                                .on_click(context.message(Message::LogoutConfirmOpen))
                                .into(),
                            palette,
                        ),
                    ],
                    palette,
                ));
                if let Some(accounts) = self.render_saved_accounts(palette, context) {
                    body.push(accounts);
                }
                body.push(self.render_lock_settings(palette, context));
            }
            2 => {
                body.push(settings_section(
                    "Quyền riêng tư",
                    vec![
                        settings_row(
                            "Ẩn trạng thái đang nhập",
                            zalo_switch(
                                "Ẩn trạng thái đang nhập",
                                self.settings.block_typing,
                                palette,
                                context.callback(Message::BlockTypingToggled),
                            ),
                            palette,
                        ),
                        settings_row(
                            "Ẩn trạng thái đã nhận",
                            zalo_switch(
                                "Ẩn trạng thái đã nhận",
                                self.settings.block_delivered,
                                palette,
                                context.callback(Message::BlockDeliveredToggled),
                            ),
                            palette,
                        ),
                        settings_row(
                            "Ẩn trạng thái đã xem",
                            zalo_switch(
                                "Ẩn trạng thái đã xem",
                                self.settings.block_seen,
                                palette,
                                context.callback(Message::BlockSeenToggled),
                            ),
                            palette,
                        ),
                    ],
                    palette,
                ));
            }
            3 => {
                let phone_busy = sync::is_phone_sync_running();
                let group_busy = sync::is_group_sync_running();
                let backup_busy = self.sync.backup_operation.is_some();
                let total_threads = self.threads.len();
                let total_msgs: usize = self.threads.iter().map(|t| t.messages.len()).sum();

                let mut phone_rows: Vec<View> = vec![
                    settings_note(
                        "Gửi yêu cầu đến Zalo trên điện thoại để đồng bộ tin nhắn cá nhân và nhóm gần đây về máy tính (Sync V2/V1).",
                        palette,
                    ),
                    settings_note(
                        "Điện thoại cần kết nối mạng và mở ứng dụng Zalo để xác nhận yêu cầu đồng bộ.",
                        palette,
                    ),
                ];
                if phone_busy {
                    let safe_prog = if self.sync.phone_progress.is_finite() {
                        f64::from(self.sync.phone_progress.clamp(0.05, 1.0))
                    } else {
                        0.05
                    };
                    let pct = (safe_prog * 100.0).round() as u32;
                    phone_rows.push(
                        Grid::new()
                            .columns([GridLength::Auto, GridLength::STAR])
                            .column_spacing(12.0)
                            .margin(Thickness::new(16.0, 4.0, 16.0, 6.0))
                            .children((
                                Border::new()
                                    .vertical_alignment(VerticalAlignment::Center)
                                    .content(assets::sync_status_icon(
                                        assets::SyncIcon::Wait,
                                        palette,
                                        44.0,
                                    )),
                                StackPanel::new().grid_column(1).spacing(6.0).children((
                                    label(
                                        &format!("Tiến độ đồng bộ: {pct}%"),
                                        12.5,
                                        palette.primary(),
                                        FontWeight::SEMI_BOLD,
                                    ),
                                    ProgressBar::new()
                                        .minimum(0.0)
                                        .maximum(1.0)
                                        .value(safe_prog)
                                        .horizontal_alignment(HorizontalAlignment::Stretch),
                                )),
                            ))
                            .into(),
                    );
                    let status = if self.sync.phone_status.is_empty() {
                        "Đang đồng bộ tin nhắn…"
                    } else {
                        &self.sync.phone_status
                    };
                    phone_rows.push(settings_note(status, palette));
                    phone_rows.push(
                        StackPanel::new()
                            .orientation(Orientation::Horizontal)
                            .spacing(8.0)
                            .margin(Thickness::new(16.0, 4.0, 16.0, 8.0))
                            .children((
                                settings_action_button(
                                    "Gửi lại yêu cầu",
                                    false,
                                    palette,
                                    context.message(Message::Sync(sync::Action::ResendPhoneSync)),
                                ),
                                settings_action_button(
                                    "Dừng đồng bộ điện thoại",
                                    false,
                                    palette,
                                    context.message(Message::Sync(sync::Action::CancelPhoneSync)),
                                ),
                            ))
                            .into(),
                    );
                } else {
                    phone_rows.push(settings_row(
                        "Đồng bộ gần đây từ điện thoại",
                        settings_action_button(
                            "Đồng bộ tin nhắn từ điện thoại",
                            true,
                            palette,
                            context.message(Message::Sync(sync::Action::StartPhoneSync)),
                        ),
                        palette,
                    ));
                    if !self.sync.phone_status.is_empty() {
                        let (has_err, has_warn) =
                            crate::gui::sync_report_has_issue(self.sync.phone_last_report.as_ref());
                        let status_brush = if has_err {
                            palette.danger_brush()
                        } else if has_warn {
                            Brush::Solid(Color::rgb(245, 158, 11))
                        } else {
                            palette.secondary()
                        };
                        phone_rows.push(
                            Grid::new()
                                .columns([GridLength::Auto, GridLength::STAR])
                                .column_spacing(10.0)
                                .margin(Thickness::new(16.0, 2.0, 16.0, 10.0))
                                .children((
                                    Border::new()
                                        .vertical_alignment(VerticalAlignment::Center)
                                        .content(assets::sync_status_icon(
                                            if has_err || has_warn {
                                                assets::SyncIcon::Error
                                            } else {
                                                assets::SyncIcon::Success
                                            },
                                            palette,
                                            28.0,
                                        )),
                                    label(
                                        &self.sync.phone_status,
                                        12.5,
                                        status_brush,
                                        FontWeight::NORMAL,
                                    )
                                    .grid_column(1)
                                    .vertical_alignment(VerticalAlignment::Center)
                                    .text_wrapping(TextWrapping::Wrap),
                                ))
                                .into(),
                        );
                    }
                }
                body.push(settings_section(
                    "Đồng bộ tin nhắn từ điện thoại",
                    phone_rows,
                    palette,
                ));

                let mut group_rows: Vec<View> = vec![settings_note(
                    &format!(
                        "Tải lịch sử tin nhắn nhóm và My Documents từ máy chủ Zalo. Đã lưu {total_threads} hội thoại ({total_msgs} tin nhắn) trên máy."
                    ),
                    palette,
                )];
                if group_busy {
                    group_rows.push(
                        StackPanel::new()
                            .spacing(6.0)
                            .margin(Thickness::new(16.0, 4.0, 16.0, 8.0))
                            .children((
                                ProgressBar::new()
                                    .is_indeterminate(true)
                                    .horizontal_alignment(HorizontalAlignment::Stretch),
                                label(
                                    &self.status_msg,
                                    12.5,
                                    palette.accent_brush(),
                                    FontWeight::NORMAL,
                                )
                                .text_wrapping(TextWrapping::Wrap),
                                settings_action_button(
                                    "Dừng",
                                    false,
                                    palette,
                                    context
                                        .message(Message::Sync(sync::Action::CancelGroupCloudSync)),
                                ),
                            ))
                            .into(),
                    );
                } else {
                    group_rows.push(
                        Border::new()
                            .padding(Thickness::new(16.0, 4.0, 16.0, 10.0))
                            .content(
                                StackPanel::new()
                                    .orientation(Orientation::Horizontal)
                                    .spacing(8.0)
                                    .children((
                                        settings_action_button(
                                            "Đồng bộ Nhóm & Cloud",
                                            true,
                                            palette,
                                            context.message(Message::Sync(
                                                sync::Action::StartGroupCloudSync,
                                            )),
                                        ),
                                        settings_action_button(
                                            "Làm mới danh sách",
                                            false,
                                            palette,
                                            context.message(Message::RefreshThreads),
                                        ),
                                    )),
                            )
                            .into(),
                    );
                }
                body.push(settings_section(
                    "Đồng bộ lịch sử Nhóm & My Documents",
                    group_rows,
                    palette,
                ));

                let selected_name = self
                    .sync
                    .backup_file
                    .as_ref()
                    .and_then(|p| p.file_name())
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_else(|| "Chưa chọn tệp".to_string());
                let selected_display = truncate_chars(&selected_name, 48);
                let backup_ready = self.is_logged_in && !self.user_uin.is_empty() && !backup_busy;
                let can_find_key = backup_ready && self.sync.backup_file.is_some();
                let can_import = backup_ready
                    && self.sync.backup_file.is_some()
                    && self.sync.backup_key.len() == 32;
                let mut backup_rows: Vec<View> = vec![
                    settings_note(
                        "Đăng nhập đúng tài khoản đã tạo bản sao lưu; khóa UIN nội bộ chỉ dùng tại máy và không lưu lại.",
                        palette,
                    ),
                    settings_row(
                        &selected_display,
                        zalo_neutral_button("Chọn bản sao lưu…", palette)
                            .is_enabled(backup_ready)
                            .on_click(context.message(Message::Sync(sync::Action::PickBackupFile)))
                            .into(),
                        palette,
                    ),
                    Border::new()
                        .padding(Thickness::new(16.0, 4.0, 16.0, 6.0))
                        .content(
                            Grid::new()
                                .columns([GridLength::STAR, GridLength::Auto])
                                .column_spacing(8.0)
                                .children((
                                    PasswordBox::new()
                                        .grid_column(0)
                                        .password(self.sync.backup_key.as_str())
                                        .is_enabled(backup_ready)
                                        .placeholder_text("UIN nội bộ (32 ký tự)")
                                        .password_reveal_mode(PasswordRevealMode::Hidden)
                                        .horizontal_alignment(HorizontalAlignment::Stretch)
                                        .on_password_changed(context.callback(|value: Rc<str>| {
                                            Message::Sync(sync::Action::BackupKeyChanged(
                                                zeroize::Zeroizing::new(value.to_string()),
                                            ))
                                        })),
                                    zalo_neutral_button("Tự tìm khóa", palette)
                                        .grid_column(1)
                                        .is_enabled(can_find_key)
                                        .on_click(context.message(Message::Sync(
                                            sync::Action::RecoverBackupKey,
                                        ))),
                                )),
                        )
                        .into(),
                    settings_row(
                        "Thực hiện nhập dữ liệu",
                        if backup_busy {
                            zalo_neutral_button("Dừng tác vụ", palette)
                                .on_click(context.message(Message::Sync(sync::Action::CancelBackup)))
                                .into()
                        } else {
                            zalo_primary_button("Nhập bản sao lưu", palette)
                                .is_enabled(can_import)
                                .on_click(context.message(Message::Sync(sync::Action::ImportBackup)))
                                .into()
                        },
                        palette,
                    ),
                ];
                if !self.sync.backup_status.is_empty() {
                    backup_rows.push(settings_note(&self.sync.backup_status, palette));
                }
                body.push(settings_section(
                    "Nhập bản sao lưu Zalo Desktop (.zl.zip)",
                    backup_rows,
                    palette,
                ));
            }
            4 => {
                let download_dir = self.settings.winui_download_dir();
                let download_label = truncate_chars(download_dir, 48);
                let (usage, detail) = match crate::storage_manager::latest_snapshot() {
                    Some(snapshot) => (
                        crate::storage_manager::format_bytes(snapshot.zalo_total_bytes),
                        format!(
                            "Ảnh, video và tệp: {} · Bộ nhớ đệm: {}",
                            crate::storage_manager::format_bytes(snapshot.media_total_bytes),
                            crate::storage_manager::format_bytes(snapshot.cache_bytes)
                        ),
                    ),
                    None => (
                        "Đang tính dung lượng…".into(),
                        "Đang kiểm tra dữ liệu đã lưu trên máy.".into(),
                    ),
                };
                body.push(settings_section(
                    "Dung lượng sử dụng",
                    vec![
                        settings_row(
                            "Dữ liệu Zaslop trên máy",
                            StackPanel::new()
                                .orientation(Orientation::Horizontal)
                                .spacing(10.0)
                                .children((
                                    Border::new()
                                        .vertical_alignment(VerticalAlignment::Center)
                                        .content(assets::storage_cloud_icon(palette, 36.0)),
                                    label(&usage, 15.0, palette.primary(), FontWeight::SEMI_BOLD)
                                        .vertical_alignment(VerticalAlignment::Center),
                                ))
                                .into(),
                            palette,
                        ),
                        settings_note(&detail, palette),
                    ],
                    palette,
                ));
                body.push(settings_section(
                    "Thư mục tải xuống",
                    vec![
                        settings_row(
                            "Vị trí hiện tại",
                            StackPanel::new()
                                .orientation(Orientation::Horizontal)
                                .spacing(6.0)
                                .children((
                                    Border::new()
                                        .vertical_alignment(VerticalAlignment::Center)
                                        .content(assets::folder_icon(18.0)),
                                    label(
                                        &download_label,
                                        12.5,
                                        palette.secondary(),
                                        FontWeight::NORMAL,
                                    )
                                    .vertical_alignment(VerticalAlignment::Center)
                                    .text_trimming(TextTrimming::CharacterEllipsis)
                                    .max_width(240.0),
                                ))
                                .into(),
                            palette,
                        ),
                        settings_row(
                            "Mở thư mục tải xuống",
                            settings_action_button(
                                "Mở thư mục",
                                false,
                                palette,
                                context.message(Message::OpenDownloadFolder),
                            ),
                            palette,
                        ),
                        settings_row(
                            "Thay đổi vị trí lưu tệp",
                            settings_action_button(
                                "Chọn thư mục",
                                false,
                                palette,
                                context.message(Message::ChooseDownloadFolder),
                            ),
                            palette,
                        ),
                    ],
                    palette,
                ));
                body.push(settings_section(
                    "Xóa dữ liệu cục bộ",
                    vec![settings_row(
                        "Xóa lịch sử tin nhắn và bộ nhớ đệm hội thoại trên máy",
                        zalo_danger_button("Xóa dữ liệu", palette, true)
                            .on_click(context.message(Message::WipeConfirmOpen))
                            .into(),
                        palette,
                    )],
                    palette,
                ));
            }
            5 => {
                let font_value = f64::from(self.settings.font_scale);
                let font_control = StackPanel::new()
                    .orientation(Orientation::Horizontal)
                    .spacing(10.0)
                    .children((
                        Slider::new()
                            .width(170.0)
                            .minimum(0.85)
                            .maximum(1.3)
                            .step_frequency(0.05)
                            .value(font_value)
                            .on_value_changed(context.callback(Message::FontScaleChanged)),
                        label(
                            &format!("{}%", (font_value * 100.0).round() as i64),
                            12.0,
                            palette.secondary(),
                            FontWeight::NORMAL,
                        )
                        .vertical_alignment(VerticalAlignment::Center),
                    ));
                body.push(settings_section(
                    "Chủ đề",
                    vec![theme_previews(&self.settings.theme_mode, palette, context)],
                    palette,
                ));
                body.push(settings_section(
                    "Hiển thị",
                    vec![settings_row(
                        "Cỡ chữ tin nhắn",
                        font_control.into(),
                        palette,
                    )],
                    palette,
                ));
                body.push(settings_section(
                    "Cửa sổ & khay hệ thống",
                    vec![settings_row(
                        "Thu nhỏ xuống khay khi đóng cửa sổ",
                        zalo_switch(
                            "Thu nhỏ xuống khay khi đóng cửa sổ",
                            self.settings.winui_close_to_tray(),
                            palette,
                            context.callback(Message::CloseToTrayToggled),
                        ),
                        palette,
                    )],
                    palette,
                ));
            }
            6 => {
                body.push(settings_section(
                    "Thông báo",
                    vec![
                        settings_row(
                            "Bật thông báo",
                            zalo_switch(
                                "Bật thông báo",
                                self.settings.enable_notifications,
                                palette,
                                context.callback(Message::NotificationsToggled),
                            ),
                            palette,
                        ),
                        settings_row(
                            "Âm thanh thông báo",
                            zalo_switch(
                                "Âm thanh thông báo",
                                self.settings.play_notification_sound,
                                palette,
                                context.callback(Message::SoundToggled),
                            ),
                            palette,
                        ),
                    ],
                    palette,
                ));
            }
            7 => {
                let key_index = if self.settings.send_message_key == "cmd_enter" {
                    Some(1)
                } else {
                    Some(0)
                };
                body.push(settings_section(
                    "Tin nhắn",
                    vec![
                        settings_row(
                            "Nhấp đúp để trả lời",
                            zalo_switch(
                                "Nhấp đúp để trả lời",
                                self.settings.double_click_to_reply,
                                palette,
                                context.callback(Message::DoubleClickReplyToggled),
                            ),
                            palette,
                        ),
                        settings_row(
                            "Hiển thị trạng thái đang nhập",
                            zalo_switch(
                                "Hiển thị trạng thái đang nhập",
                                self.settings.show_typing_indicator,
                                palette,
                                context.callback(Message::ShowTypingToggled),
                            ),
                            palette,
                        ),
                        settings_row(
                            "Hiển thị định dạng văn bản",
                            zalo_switch(
                                "Hiển thị định dạng văn bản",
                                self.settings.render_markdown,
                                palette,
                                context.callback(Message::RenderMarkdownToggled),
                            ),
                            palette,
                        ),
                        settings_row(
                            "Gửi tin nhắn bằng",
                            settings_combo(
                                "Gửi tin nhắn bằng",
                                ["Enter", "Ctrl+Enter"],
                                key_index,
                                context.callback(Message::SendKeySelected),
                            ),
                            palette,
                        ),
                    ],
                    palette,
                ));
            }
            8 => {
                let call_index = match self.settings.allow_call_from.as_str() {
                    "Tất cả mọi người" => Some(0),
                    "Chỉ bạn bè" => Some(2),
                    _ => Some(1),
                };
                let (mics, cameras, scanning) = crate::media::list_media_devices_nonblocking(false);
                body.push(settings_section(
                    "Thiết bị",
                    vec![
                        settings_row(
                            "Micrô",
                            device_combo(
                                "Micrô",
                                &self.settings.selected_mic_device,
                                mics,
                                false,
                                context,
                            ),
                            palette,
                        ),
                        settings_row(
                            "Camera",
                            device_combo(
                                "Camera",
                                &self.settings.selected_camera_device,
                                cameras,
                                true,
                                context,
                            ),
                            palette,
                        ),
                        settings_note(
                            if scanning {
                                "Đang tìm thiết bị…"
                            } else {
                                "Chọn thiết bị dùng cho các cuộc gọi tiếp theo."
                            },
                            palette,
                        ),
                    ],
                    palette,
                ));
                let gain = f64::from(self.settings.mic_gain_percent);
                let gain_control = StackPanel::new()
                    .orientation(Orientation::Horizontal)
                    .spacing(10.0)
                    .children((
                        Slider::new()
                            .width(170.0)
                            .minimum(0.0)
                            .maximum(200.0)
                            .step_frequency(5.0)
                            .value(gain)
                            .on_value_changed(context.callback(Message::MicGainChanged)),
                        label(
                            &format!("{}%", self.settings.mic_gain_percent),
                            12.0,
                            palette.secondary(),
                            FontWeight::NORMAL,
                        )
                        .vertical_alignment(VerticalAlignment::Center),
                    ));
                body.push(settings_section(
                    "Cài đặt cuộc gọi",
                    vec![
                        settings_row(
                            "Cho phép gọi đến",
                            settings_combo(
                                "Cho phép gọi đến",
                                [
                                    "Tất cả mọi người",
                                    "Bạn bè và người lạ từng liên hệ",
                                    "Chỉ bạn bè",
                                ],
                                call_index,
                                context.callback(Message::CallFromSelected),
                            ),
                            palette,
                        ),
                        settings_row("Âm lượng micrô", gain_control.into(), palette),
                    ],
                    palette,
                ));
            }
            9 => {
                let proxy_box = TextBox::new()
                    .min_width(140.0)
                    .max_width(240.0)
                    .horizontal_alignment(HorizontalAlignment::Stretch)
                    .text(&self.proxy_input)
                    .placeholder_text("http://127.0.0.1:8080")
                    .on_text_changed(
                        context.callback(|value: Rc<str>| Message::ProxyChanged(value.to_string())),
                    );
                body.push(settings_section(
                    "Mạng & Proxy",
                    vec![
                        settings_row("Proxy HTTP", proxy_box.into(), palette),
                        settings_row(
                            "Áp dụng cấu hình proxy",
                            settings_action_button(
                                "Áp dụng proxy",
                                true,
                                palette,
                                context.message(Message::ApplyProxy),
                            ),
                            palette,
                        ),
                    ],
                    palette,
                ));
                let update_control = ScrollViewer::new()
                    .horizontal_scroll_bar_visibility(ScrollBarVisibility::Auto)
                    .vertical_scroll_bar_visibility(ScrollBarVisibility::Disabled)
                    .content(
                        StackPanel::new()
                            .orientation(Orientation::Horizontal)
                            .spacing(8.0)
                            .children((
                                zalo_neutral_button(
                                    if self.update_checking {
                                        "Đang kiểm tra..."
                                    } else {
                                        "Kiểm tra cập nhật"
                                    },
                                    palette,
                                )
                                .is_enabled(!self.update_checking)
                                .on_click(context.message(Message::CheckUpdates)),
                                zalo_primary_button(
                                    if self.update_downloading {
                                        "Đang tải..."
                                    } else {
                                        "Tải và cài đặt"
                                    },
                                    palette,
                                )
                                .is_enabled(self.update_info.is_some() && !self.update_downloading)
                                .on_click(context.message(Message::DownloadUpdate)),
                            )),
                    );
                body.push(settings_section(
                    "Cập nhật",
                    vec![
                        settings_row(
                            "Tự động kiểm tra cập nhật",
                            zalo_switch(
                                "Tự động kiểm tra cập nhật",
                                self.settings.auto_check_updates,
                                palette,
                                context.callback(Message::AutoCheckUpdatesToggled),
                            ),
                            palette,
                        ),
                        settings_row(
                            "Nhận bản cập nhật thử nghiệm",
                            zalo_switch(
                                "Nhận bản cập nhật thử nghiệm",
                                self.settings.receive_beta_updates,
                                palette,
                                context.callback(Message::ReceiveBetaUpdatesToggled),
                            ),
                            palette,
                        ),
                        settings_row(
                            "Phiên bản hiện tại",
                            label(
                                env!("CARGO_PKG_VERSION"),
                                12.5,
                                palette.secondary(),
                                FontWeight::NORMAL,
                            )
                            .into(),
                            palette,
                        ),
                        settings_row("Cập nhật", update_control.into(), palette),
                    ],
                    palette,
                ));
                let status_text = if self.update_status.is_empty() {
                    format!(
                        "Zaslop {} · Ứng dụng Zalo PC gốc cho Windows.",
                        env!("CARGO_PKG_VERSION")
                    )
                } else {
                    self.update_status.clone()
                };
                body.push(settings_section(
                    "Giới thiệu",
                    vec![settings_row(
                        "Zaslop",
                        label(&status_text, 12.5, palette.secondary(), FontWeight::NORMAL)
                            .text_wrapping(TextWrapping::Wrap)
                            .max_width(300.0)
                            .into(),
                        palette,
                    )],
                    palette,
                ));
                if self.update_downloading {
                    body.push(
                        ProgressBar::new()
                            .minimum(0.0)
                            .maximum(1.0)
                            .value(self.update_progress)
                            .horizontal_alignment(HorizontalAlignment::Stretch)
                            .into(),
                    );
                }
                if let Some(info) = self.update_info.as_ref() {
                    let mut details: Vec<View> = Vec::new();
                    details.push(
                        label(
                            &format!("{} → {}", info.current_version, info.latest_version),
                            12.5,
                            palette.primary(),
                            FontWeight::SEMI_BOLD,
                        )
                        .into(),
                    );
                    if !info.release_title.trim().is_empty() {
                        details.push(
                            label(
                                &truncate_chars(info.release_title.trim(), 160),
                                13.0,
                                palette.primary(),
                                FontWeight::MEDIUM,
                            )
                            .text_wrapping(TextWrapping::Wrap)
                            .into(),
                        );
                    }
                    if !info.release_notes.trim().is_empty() {
                        details.push(
                            label(
                                &truncate_chars(info.release_notes.trim(), 400),
                                12.0,
                                palette.secondary(),
                                FontWeight::NORMAL,
                            )
                            .text_wrapping(TextWrapping::Wrap)
                            .max_lines(6)
                            .into(),
                        );
                    }
                    body.push(
                        Border::new()
                            .background(Brush::Solid(palette.settings_card))
                            .border_brush(Brush::Solid(palette.settings_card_border))
                            .border_thickness(1.0)
                            .corner_radius(8.0)
                            .padding(Thickness::uniform(14.0))
                            .content(StackPanel::new().spacing(6.0).children(details))
                            .into(),
                    );
                }
            }
            _ => {}
        }
        self.append_extended_settings_sections(
            self.settings_category,
            lang,
            palette,
            &mut body,
            context,
        );
        body
    }

    pub(super) fn render_settings_overlay(
        &self,
        palette: &Palette,
        context: &mut ViewContext<Self>,
    ) -> View {
        let modal_width = (self.window_width - 48.0).clamp(360.0, 800.0);
        let nav_width = if modal_width < 600.0 {
            168.0
        } else if modal_width < 750.0 {
            200.0
        } else {
            228.0
        };
        let modal_height = (self.window_height - 88.0).clamp(200.0, 800.0);
        let mut category_buttons: Vec<View> = Vec::new();
        let lang = crate::gui::UiLang::from_setting(&self.settings.language);
        let subtle = zalo_subtle_resources(palette);
        for (index, &(z_icon, title, english)) in SETTINGS_CATEGORIES.iter().enumerate() {
            let title = lang.pick(title, english);
            let selected = index == self.settings_category;
            let text_brush = if selected {
                Brush::Solid(palette.accent_tonal_text)
            } else {
                palette.primary()
            };
            let icon_color = if selected {
                palette.accent_tonal_text
            } else {
                palette.text_secondary
            };
            let mut button = Button::new()
                .style(ButtonStyle::Subtle)
                .resource_overrides(subtle.clone())
                .automation_name(title)
                .min_height(38.0)
                .horizontal_alignment(HorizontalAlignment::Stretch)
                .horizontal_content_alignment(HorizontalAlignment::Left)
                .padding(Thickness::new(10.0, 8.0, 10.0, 8.0))
                .content(
                    Grid::new()
                        .columns([GridLength::Auto, GridLength::STAR])
                        .column_spacing(10.0)
                        .children((
                            Border::new()
                                .grid_column(0)
                                .width(18.0)
                                .vertical_alignment(VerticalAlignment::Center)
                                .content(assets::zalo_icon(z_icon, icon_color, 16.0)),
                            label(
                                title,
                                13.0,
                                text_brush,
                                if selected {
                                    FontWeight::SEMI_BOLD
                                } else {
                                    FontWeight::MEDIUM
                                },
                            )
                            .grid_column(1)
                            .max_lines(1)
                            .text_trimming(TextTrimming::CharacterEllipsis)
                            .vertical_alignment(VerticalAlignment::Center),
                        )),
                )
                .on_click(context.message(Message::SelectSettingsCategory(index)));
            if selected {
                button = button.background(Brush::Solid(palette.settings_selected));
            }
            category_buttons.push(button.into());
        }
        let left_panel = Border::new()
            .grid_column(0)
            .background(Brush::Solid(palette.settings_side))
            .content(
                Grid::new()
                    .rows([GridLength::Auto, GridLength::STAR])
                    .children((
                        Border::new()
                            .height(56.0)
                            .padding(Thickness::new(16.0, 0.0, 16.0, 0.0))
                            .content(
                                label(
                                    lang.settings_title(),
                                    17.0,
                                    palette.primary(),
                                    FontWeight::BOLD,
                                )
                                .vertical_alignment(VerticalAlignment::Center),
                            ),
                        ScrollViewer::new()
                            .grid_row(1)
                            .vertical_scroll_bar_visibility(ScrollBarVisibility::Auto)
                            .horizontal_scroll_bar_visibility(ScrollBarVisibility::Disabled)
                            .content(
                                Border::new()
                                    .padding(Thickness::new(8.0, 2.0, 8.0, 16.0))
                                    .content(
                                        StackPanel::new().spacing(4.0).children(category_buttons),
                                    ),
                            ),
                    )),
            );
        let close_button: View =
            zalo_icon_button(assets::ZaloIcon::Close, 14.0, palette.text_primary, palette)
                .width(32.0)
                .height(32.0)
                .padding(0.0)
                .horizontal_content_alignment(HorizontalAlignment::Center)
                .vertical_content_alignment(VerticalAlignment::Center)
                .automation_name(lang.pick("Đóng cài đặt", "Close settings"))
                .element_ref(&self.settings_close_ref)
                .on_click(context.message(Message::ToggleSettings))
                .horizontal_alignment(HorizontalAlignment::Right)
                .tooltip(lang.pick("Đóng cài đặt (Esc)", "Close settings (Esc)"));
        let right_panel = Border::new()
            .grid_column(1)
            .background(Brush::Solid(palette.settings_bg))
            .content(
                Grid::new()
                    .rows([GridLength::Auto, GridLength::STAR])
                    .keyed_children([
                        keyed(
                            "heading",
                            Border::new()
                                .height(56.0)
                                .border_brush(palette.border_subtle_brush())
                                .border_thickness(Thickness::new(0.0, 0.0, 0.0, 1.0))
                                .padding(Thickness::new(20.0, 0.0, 14.0, 0.0))
                                .content(
                                    Grid::new()
                                        .columns([GridLength::STAR, GridLength::Auto])
                                        .column_spacing(12.0)
                                        .horizontal_alignment(HorizontalAlignment::Stretch)
                                        .children((
                                            label(
                                                {
                                                    let (_, vi, en) =
                                                        SETTINGS_CATEGORIES[self.settings_category];
                                                    lang.pick(vi, en)
                                                },
                                                16.5,
                                                palette.primary(),
                                                FontWeight::SEMI_BOLD,
                                            )
                                            .grid_column(0)
                                            .max_lines(1)
                                            .text_trimming(TextTrimming::CharacterEllipsis)
                                            .vertical_alignment(VerticalAlignment::Center),
                                            Border::new()
                                                .grid_column(1)
                                                .vertical_alignment(VerticalAlignment::Center)
                                                .content(close_button),
                                        )),
                                ),
                        ),
                        keyed(
                            self.settings_category.to_string(),
                            ScrollViewer::new()
                                .grid_row(1)
                                .vertical_scroll_bar_visibility(ScrollBarVisibility::Auto)
                                .horizontal_scroll_bar_visibility(ScrollBarVisibility::Disabled)
                                .content(
                                    Border::new()
                                        .padding(Thickness::new(12.0, 6.0, 12.0, 22.0))
                                        .content(
                                            StackPanel::new()
                                                .spacing(18.0)
                                                .children(self.settings_body(palette, context)),
                                        ),
                                ),
                        ),
                    ]),
            );
        let modal = Border::new()
            .width(modal_width)
            .height(modal_height)
            .horizontal_alignment(HorizontalAlignment::Center)
            .vertical_alignment(VerticalAlignment::Center)
            .background(Brush::Solid(palette.settings_bg))
            .border_brush(Brush::Solid(palette.settings_card_border))
            .border_thickness(1.0)
            .corner_radius(8.0)
            .content(
                Grid::new()
                    .columns([GridLength::Pixel(nav_width), GridLength::STAR])
                    .children((left_panel, right_panel)),
            );
        Grid::new()
            .horizontal_alignment(HorizontalAlignment::Stretch)
            .vertical_alignment(VerticalAlignment::Stretch)
            .children((
                Border::new()
                    .background(Brush::Solid(Color::argb(150, 0, 0, 0)))
                    .horizontal_alignment(HorizontalAlignment::Stretch)
                    .vertical_alignment(VerticalAlignment::Stretch)
                    .on_pointer_pressed(
                        context.callback(|_: PointerEventInfo| Message::DismissSettingsBackdrop),
                    ),
                modal,
            ))
            .into()
    }

    pub(super) fn render_logout_dialog(&self, context: &mut ViewContext<Self>) -> ContentDialog {
        let lang = crate::gui::UiLang::from_setting(&self.settings.language);
        ContentDialog::new()
            .title(lang.pick("Đăng xuất", "Sign out"))
            .content(lang.pick(
                "Bạn có chắc muốn đăng xuất khỏi tài khoản này?",
                "Are you sure you want to sign out of this account?",
            ))
            .primary_button_text(lang.pick("Đăng xuất", "Sign out"))
            .close_button_text(lang.pick("Hủy", "Cancel"))
            .default_button(ContentDialogButton::Close)
            .is_open(self.logout_confirm_open)
            .on_closed(context.callback(Message::LogoutDialogClosed))
    }

    pub(super) fn render_wipe_dialog(&self, context: &mut ViewContext<Self>) -> ContentDialog {
        let lang = crate::gui::UiLang::from_setting(&self.settings.language);
        ContentDialog::new()
            .title(lang.pick("Xóa dữ liệu cục bộ", "Clear local data"))
            .content(lang.pick(
                "Thao tác này sẽ xóa lịch sử tin nhắn và bộ nhớ đệm hội thoại trên máy. Bạn có muốn tiếp tục?",
                "This deletes local message history and conversation caches on this device. Continue?",
            ))
            .primary_button_text(lang.pick("Xóa dữ liệu", "Clear data"))
            .close_button_text(lang.pick("Hủy", "Cancel"))
            .default_button(ContentDialogButton::Close)
            .is_open(self.wipe_confirm_open)
            .on_closed(context.callback(Message::WipeDialogClosed))
    }

    pub(super) fn render_delete_message_dialog(
        &self,
        context: &mut ViewContext<Self>,
    ) -> ContentDialog {
        let lang = crate::gui::UiLang::from_setting(&self.settings.language);
        ContentDialog::new()
            .title(lang.pick("Xóa tin nhắn", "Delete message"))
            .content(lang.pick(
                "Tin nhắn này sẽ bị xóa khỏi lịch sử của bạn.",
                "This message will be removed from your history.",
            ))
            .primary_button_text(lang.pick("Xóa", "Delete"))
            .close_button_text(lang.pick("Hủy", "Cancel"))
            .default_button(ContentDialogButton::Close)
            .is_open(self.pending_delete_message.is_some())
            .on_closed(context.callback(Message::DeleteMessageDialogClosed))
    }

    pub(super) fn render_recall_message_dialog(
        &self,
        context: &mut ViewContext<Self>,
    ) -> ContentDialog {
        let lang = crate::gui::UiLang::from_setting(&self.settings.language);
        ContentDialog::new()
            .title(lang.pick("Thu hồi tin nhắn", "Recall message"))
            .content(lang.pick(
                "Gửi yêu cầu thu hồi tin nhắn này cho mọi người trong hội thoại?",
                "Recall this message for everyone in this conversation?",
            ))
            .primary_button_text(lang.pick("Thu hồi", "Recall"))
            .close_button_text(lang.pick("Hủy", "Cancel"))
            .default_button(ContentDialogButton::Close)
            .is_open(self.pending_recall_message.is_some())
            .on_closed(context.callback(Message::RecallMessageDialogClosed))
    }
    fn message_bubble_max_width(&self) -> f64 {
        let mut fallback =
            (self.window_width - RAIL_WIDTH - self.effective_sidebar_width()).max(0.0);
        if self.info_sidebar.is_mounted() && !self.info_sidebar_uses_drawer() {
            let panel_w = if fallback < 792.0 { 300.0 } else { 344.0 };
            fallback = (fallback - panel_w).max(0.0);
        }
        crate::winui::message_bubble_max_width(self.transcript_width, fallback)
    }

    fn make_mention_view(
        &self,
        spec: &MessageTextSpec<'_>,
        mention_text: String,
        context: &mut ViewContext<Self>,
    ) -> View {
        let MessageTextSpec {
            thread,
            msg,
            text: text_value,
            size,
            palette,
            ..
        } = *spec;
        let mention_label = TextBlock::new()
            .text(&mention_text)
            .font_size(size)
            .font_weight(FontWeight::MEDIUM)
            .foreground(Brush::Solid(palette.link));
        if crate::winui::is_all_mention_token(&mention_text) {
            return mention_label.is_text_selection_enabled(true).into();
        }
        let resolved = crate::winui::resolve_mention_user_profile(
            thread,
            &self.threads,
            &self.user_uin,
            &self.user_name,
            msg,
            text_value,
            &mention_text,
        );
        let (click_msg, tip, auto_name) = if let Some((uid, display_name)) = resolved {
            (
                Message::OpenProfile(uid, display_name.clone()),
                format!("Xem thông tin {display_name}"),
                format!("Xem thông tin {display_name}"),
            )
        } else if thread.is_group
            || msg.wire_ref.fields.contains_key("mentions")
            || msg
                .history_source
                .as_ref()
                .and_then(|s| s.pointer("/meta/mentionsList"))
                .is_some()
        {
            (
                Message::OpenMentionProfile(
                    thread.id.clone(),
                    msg.id.clone(),
                    mention_text.clone(),
                ),
                "Xem thông tin cá nhân".to_owned(),
                mention_text,
            )
        } else {
            return mention_label.is_text_selection_enabled(true).into();
        };
        Border::new()
            .pointer_cursor(InputSystemCursorShape::Hand)
            .allow_focus_on_interaction(false)
            .content(
                Button::new()
                    .style(ButtonStyle::Subtle)
                    .resource_overrides(transparent_button_resources())
                    .padding(Thickness::uniform(0.0))
                    .min_width(0.0)
                    .min_height(0.0)
                    .background(Color::transparent())
                    .horizontal_alignment(HorizontalAlignment::Left)
                    .horizontal_content_alignment(HorizontalAlignment::Left)
                    .automation_name(&auto_name)
                    .on_click(context.message(click_msg))
                    .content(mention_label)
                    .tooltip(tip),
            )
            .into()
    }

    fn render_message_text(
        &self,
        spec: MessageTextSpec<'_>,
        menu: Option<Menu>,
        context: &mut ViewContext<Self>,
    ) -> View {
        use crate::gui::color_emoji::{
            extract_jumbo_zalo_emojis, split_zalo_emoji_segments, InlineEmojiSegment,
        };
        use crate::gui::messages::{parse_inline_md_runs_for_message, InlineMdRun};

        let MessageTextSpec {
            thread,
            msg,
            text: text_value,
            size,
            brush: text_brush,
            palette,
        } = spec;
        let mention_spec = MessageTextSpec {
            thread,
            msg,
            text: text_value,
            size,
            brush: text_brush,
            palette,
        };
        let single_line_chars =
            crate::winui::message_single_line_char_budget(self.message_bubble_max_width(), size);

        if let Some(pngs) = extract_jumbo_zalo_emojis(text_value) {
            let icon_size = if pngs.len() <= 3 { 40.0 } else { 28.0 };
            let icons: Vec<View> = pngs
                .into_iter()
                .map(|png| assets::zalo_emoji_static(png, icon_size))
                .collect();
            let host = Border::new().content(
                StackPanel::new()
                    .orientation(Orientation::Horizontal)
                    .spacing(4.0)
                    .children(icons),
            );
            return match menu {
                Some(menu) => host.menu(menu),
                None => host.into(),
            };
        }
        let lines: Vec<&str> = text_value.split('\n').collect();
        if !text_value.contains("http://")
            && !text_value.contains("https://")
            && !text_value.contains("www.")
            && !text_value.contains('@')
            && lines.iter().all(|line| line.chars().count() <= single_line_chars)
        {
            let parsed_lines: Vec<Vec<InlineEmojiSegment<'_>>> = lines
                .iter()
                .map(|line| split_zalo_emoji_segments(line))
                .collect();
            let emoji_count: usize = parsed_lines
                .iter()
                .flat_map(|segs| segs.iter())
                .filter(|seg| matches!(seg, InlineEmojiSegment::Emoji(_, _)))
                .count();
            if (1..=8).contains(&emoji_count) {
                let emoji_size = (size * 1.35).clamp(16.0, 24.0);
                let line_views: Vec<View> = parsed_lines
                    .into_iter()
                    .map(|segs| {
                        if segs.is_empty() {
                            return Border::new().height(size * 0.5).into();
                        }
                        let items: Vec<View> = segs
                            .into_iter()
                            .map(|seg| match seg {
                                InlineEmojiSegment::Text(t) => {
                                    label(t, size, text_brush, FontWeight::NORMAL)
                                        .vertical_alignment(VerticalAlignment::Center)
                                        .into()
                                }
                                InlineEmojiSegment::Emoji(_, png) => Border::new()
                                    .vertical_alignment(VerticalAlignment::Center)
                                    .content(assets::zalo_emoji_static(png, emoji_size))
                                    .into(),
                            })
                            .collect();
                        StackPanel::new()
                            .orientation(Orientation::Horizontal)
                            .spacing(1.0)
                            .children(items)
                            .into()
                    })
                    .collect();
                let host =
                    Border::new().content(StackPanel::new().spacing(2.0).children(line_views));
                return match menu {
                    Some(menu) => host.menu(menu),
                    None => host.into(),
                };
            }
        }

        let render_markdown = self.settings.render_markdown;
        let zalo_bold = self.settings.zalo_single_star_bold;
        let may_have_link = text_value.contains("http://")
            || text_value.contains("https://")
            || text_value.contains("www.");
        let may_have_mention = text_value.contains('@');
        if (render_markdown || may_have_link || may_have_mention)
            && text_value.len() <= super::super::MAX_FORMATTED_MESSAGE_BYTES
        {
            let runs = parse_inline_md_runs_for_message(
                msg,
                text_value,
                render_markdown && zalo_bold,
            );
            let has_clickable_link = runs.iter().any(|run| match run {
                InlineMdRun::Link { url, .. } => {
                    crate::winui::normalize_clickable_web_url(url).is_some()
                }
                _ => false,
            });
            if has_clickable_link {
                enum LinkSeg {
                    Text {
                        text: String,
                        bold: bool,
                        mention: bool,
                    },
                    Mention(String),
                    Link {
                        label: String,
                        url: String,
                    },
                }
                let make_link_view = |display_label: String,
                                      target_url: String,
                                      ctx: &mut ViewContext<Self>|
                 -> View {
                    Border::new()
                        .pointer_cursor(InputSystemCursorShape::Hand)
                        .allow_focus_on_interaction(false)
                        .content(
                            Button::new()
                                .style(ButtonStyle::Subtle)
                                .resource_overrides(transparent_button_resources())
                                .padding(Thickness::uniform(0.0))
                                .min_width(0.0)
                                .min_height(0.0)
                                .background(Color::transparent())
                                .horizontal_alignment(HorizontalAlignment::Left)
                                .horizontal_content_alignment(HorizontalAlignment::Left)
                                .automation_name(&display_label)
                                .on_click(
                                    ctx.message(Message::OpenExternalUrl(target_url.clone())),
                                )
                                .content(
                                    TextBlock::new()
                                        .text(&display_label)
                                        .font_size(size)
                                        .foreground(Brush::Solid(palette.link))
                                        .text_wrapping(TextWrapping::Wrap),
                                )
                                .tooltip(target_url),
                        )
                        .into()
                };
                let mut parsed_lines: Vec<Vec<LinkSeg>> = vec![Vec::new()];
                for run in &runs {
                    let (part, bold, mention, link_url): (&str, bool, bool, Option<String>) =
                        match run {
                            InlineMdRun::Link { label, url } => (
                                label.as_str(),
                                false,
                                false,
                                crate::winui::normalize_clickable_web_url(url),
                            ),
                            InlineMdRun::Mention(t) => (t.as_str(), render_markdown, true, None),
                            InlineMdRun::Bold(t) => (t.as_str(), render_markdown, false, None),
                            InlineMdRun::Plain(t)
                            | InlineMdRun::Italic(t)
                            | InlineMdRun::Underline(t)
                            | InlineMdRun::Strike(t)
                            | InlineMdRun::Code(t) => (t.as_str(), false, false, None),
                        };
                    if let Some(url) = link_url {
                        if let Some(last) = parsed_lines.last_mut() {
                            last.push(LinkSeg::Link {
                                label: part.to_string(),
                                url,
                            });
                        }
                    } else if mention && !crate::winui::is_all_mention_token(part) {
                        if let Some(last) = parsed_lines.last_mut() {
                            last.push(LinkSeg::Mention(part.to_string()));
                        }
                    } else {
                        for (idx, seg) in part.split('\n').enumerate() {
                            if idx > 0 {
                                parsed_lines.push(Vec::new());
                            }
                            if !seg.is_empty() {
                                if let Some(last) = parsed_lines.last_mut() {
                                    last.push(LinkSeg::Text {
                                        text: seg.to_string(),
                                        bold,
                                        mention,
                                    });
                                }
                            }
                        }
                    }
                }
                let line_views: Vec<View> = parsed_lines
                    .into_iter()
                    .map(|segs| {
                        if segs.is_empty() {
                            return Border::new().height(size * 0.5).into();
                        }
                        let has_interactive = segs.iter().any(|s| {
                            matches!(s, LinkSeg::Link { .. } | LinkSeg::Mention(_))
                        });
                        if !has_interactive {
                            let joined: String = segs
                                .iter()
                                .filter_map(|s| match s {
                                    LinkSeg::Text { text, .. } => Some(text.as_str()),
                                    LinkSeg::Link { .. } | LinkSeg::Mention(_) => None,
                                })
                                .collect();
                            let has_bold = segs
                                .iter()
                                .any(|s| matches!(s, LinkSeg::Text { bold: true, .. }));
                            let only_mention = segs.len() == 1
                                && matches!(segs[0], LinkSeg::Text { mention: true, .. });
                            return TextBlock::new()
                                .text(joined)
                                .font_size(size)
                                .font_weight(if has_bold {
                                    FontWeight::SEMI_BOLD
                                } else {
                                    FontWeight::NORMAL
                                })
                                .foreground(if only_mention {
                                    Brush::Solid(palette.link)
                                } else {
                                    text_brush
                                })
                                .text_wrapping(TextWrapping::Wrap)
                                .is_text_selection_enabled(true)
                                .into();
                        }
                        if segs.len() == 1 {
                            return match segs.into_iter().next() {
                                Some(LinkSeg::Link { label, url }) => {
                                    make_link_view(label, url, context)
                                }
                                Some(LinkSeg::Mention(mention_text)) => {
                                    self.make_mention_view(&mention_spec, mention_text, context)
                                }
                                _ => Border::new().into(),
                            };
                        }
                        let total_chars: usize = segs
                            .iter()
                            .map(|s| match s {
                                LinkSeg::Text { text, .. } => text.chars().count(),
                                LinkSeg::Mention(text) => text.chars().count(),
                                LinkSeg::Link { label, .. } => label.chars().count(),
                            })
                            .sum();
                        if total_chars <= single_line_chars {
                            let row_items: Vec<View> = segs
                                .into_iter()
                                .map(|seg| match seg {
                                    LinkSeg::Text {
                                        text,
                                        bold,
                                        mention,
                                    } => TextBlock::new()
                                        .text(text)
                                        .font_size(size)
                                        .font_weight(if bold {
                                            FontWeight::SEMI_BOLD
                                        } else {
                                            FontWeight::NORMAL
                                        })
                                        .foreground(if mention {
                                            Brush::Solid(palette.link)
                                        } else {
                                            text_brush
                                        })
                                        .vertical_alignment(VerticalAlignment::Center)
                                        .is_text_selection_enabled(true)
                                        .into(),
                                    LinkSeg::Mention(mention_text) => {
                                        self.make_mention_view(&mention_spec, mention_text, context)
                                    }
                                    LinkSeg::Link { label, url } => {
                                        make_link_view(label, url, context)
                                    }
                                })
                                .collect();
                            StackPanel::new()
                                .orientation(Orientation::Horizontal)
                                .children(row_items)
                                .into()
                        } else {
                            let mut stacked: Vec<View> = Vec::new();
                            let mut text_buf = String::new();
                            let flush_text = |buf: &mut String, out: &mut Vec<View>| {
                                if !buf.is_empty() {
                                    out.push(
                                        label(buf, size, text_brush, FontWeight::NORMAL)
                                            .text_wrapping(TextWrapping::Wrap)
                                            .is_text_selection_enabled(true)
                                            .into(),
                                    );
                                    buf.clear();
                                }
                            };
                            for seg in segs {
                                match seg {
                                    LinkSeg::Text { text, .. } => text_buf.push_str(&text),
                                    LinkSeg::Mention(mention_text) => {
                                        flush_text(&mut text_buf, &mut stacked);
                                        stacked.push(self.make_mention_view(
                                            &mention_spec,
                                            mention_text,
                                            context,
                                        ));
                                    }
                                    LinkSeg::Link { label, url } => {
                                        flush_text(&mut text_buf, &mut stacked);
                                        stacked.push(make_link_view(label, url, context));
                                    }
                                }
                            }
                            flush_text(&mut text_buf, &mut stacked);
                            StackPanel::new().spacing(2.0).children(stacked).into()
                        }
                    })
                    .collect();
                let host = Border::new().content(StackPanel::new().spacing(2.0).children(line_views));
                return match menu {
                    Some(menu) => host.menu(menu),
                    None => host.into(),
                };
            }
            let has_mention = runs
                .iter()
                .any(|run| matches!(run, InlineMdRun::Mention(_)));
            let has_link = runs
                .iter()
                .any(|run| matches!(run, InlineMdRun::Link { .. }));
            if has_mention && !has_link && super::super::fits_mention_layout(&runs) {
                let mut lines: Vec<Vec<(String, bool, bool)>> = vec![Vec::new()];
                for run in &runs {
                    let (part, is_mention, is_bold) = match run {
                        InlineMdRun::Mention(t) => (t, true, true),
                        InlineMdRun::Bold(t) => (t, false, render_markdown),
                        InlineMdRun::Plain(t)
                        | InlineMdRun::Italic(t)
                        | InlineMdRun::Underline(t)
                        | InlineMdRun::Strike(t)
                        | InlineMdRun::Code(t) => (t, false, false),
                        InlineMdRun::Link { label, .. } => (label, false, false),
                    };
                    for (idx, seg) in part.split('\n').enumerate() {
                        if idx > 0 {
                            lines.push(Vec::new());
                        }
                        if !seg.is_empty() {
                            if let Some(last) = lines.last_mut() {
                                last.push((seg.to_string(), is_mention, is_bold));
                            }
                        }
                    }
                }
                let line_views: Vec<View> = lines
                    .into_iter()
                    .map(|segments| {
                        if segments.is_empty() {
                            return Border::new().height(size * 0.5).into();
                        }
                        let total_chars: usize =
                            segments.iter().map(|(s, _, _)| s.chars().count()).sum();
                        let has_line_mention = segments.iter().any(|(_, m, _)| *m);
                        if !has_line_mention {
                            let joined: String =
                                segments.into_iter().map(|(s, _, _)| s).collect();
                            return label(&joined, size, text_brush, FontWeight::NORMAL)
                                .text_wrapping(TextWrapping::Wrap)
                                .is_text_selection_enabled(true)
                                .into();
                        }
                        if segments.len() == 1 && segments[0].1 {
                            let mention_text = segments
                                .into_iter()
                                .next()
                                .map(|(s, _, _)| s)
                                .unwrap_or_default();
                            return self.make_mention_view(&mention_spec, mention_text, context);
                        }
                        if total_chars <= single_line_chars {
                            let items: Vec<View> = segments
                                .into_iter()
                                .map(|(seg, is_mention, is_bold)| {
                                    if is_mention {
                                        self.make_mention_view(&mention_spec, seg, context)
                                    } else {
                                        TextBlock::new()
                                            .text(seg)
                                            .font_size(size)
                                            .font_weight(if is_bold {
                                                FontWeight::SEMI_BOLD
                                            } else {
                                                FontWeight::NORMAL
                                            })
                                            .foreground(text_brush)
                                            .vertical_alignment(VerticalAlignment::Center)
                                            .is_text_selection_enabled(true)
                                            .into()
                                    }
                                })
                                .collect();
                            return StackPanel::new()
                                .orientation(Orientation::Horizontal)
                                .children(items)
                                .into();
                        }
                        if segments.len() == 2 && segments[0].1 && !segments[1].1 {
                            let mut iter = segments.into_iter();
                            let Some((first_text, _, _)) = iter.next() else {
                                return Border::new().into();
                            };
                            let Some((second_text, _, second_bold)) = iter.next() else {
                                return Border::new().into();
                            };
                            return Grid::new()
                                .columns([GridLength::Auto, GridLength::STAR])
                                .children((
                                    Border::new()
                                        .grid_column(0)
                                        .vertical_alignment(VerticalAlignment::Top)
                                        .content(self.make_mention_view(
                                            &mention_spec,
                                            first_text,
                                            context,
                                        )),
                                    TextBlock::new()
                                        .text(second_text)
                                        .grid_column(1)
                                        .font_size(size)
                                        .font_weight(if second_bold {
                                            FontWeight::SEMI_BOLD
                                        } else {
                                            FontWeight::NORMAL
                                        })
                                        .foreground(text_brush)
                                        .text_wrapping(TextWrapping::Wrap)
                                        .is_text_selection_enabled(true),
                                ))
                                .into();
                        }
                        let mut stacked: Vec<View> = Vec::new();
                        let mut text_buf = String::new();
                        let flush_text = |buf: &mut String, out: &mut Vec<View>| {
                            if !buf.is_empty() {
                                out.push(
                                    label(buf, size, text_brush, FontWeight::NORMAL)
                                        .text_wrapping(TextWrapping::Wrap)
                                        .is_text_selection_enabled(true)
                                        .into(),
                                );
                                buf.clear();
                            }
                        };
                        for (seg, is_mention, _) in segments {
                            if is_mention {
                                flush_text(&mut text_buf, &mut stacked);
                                stacked.push(self.make_mention_view(&mention_spec, seg, context));
                            } else {
                                text_buf.push_str(&seg);
                            }
                        }
                        flush_text(&mut text_buf, &mut stacked);
                        StackPanel::new().spacing(2.0).children(stacked).into()
                    })
                    .collect();
                let stack = StackPanel::new().spacing(2.0).children(line_views);
                let host = Border::new().content(stack);
                return match menu {
                    Some(menu) => host.menu(menu),
                    None => host.into(),
                };
            }
            if !render_markdown {
                let block = label(text_value, size, text_brush, FontWeight::NORMAL)
                    .text_wrapping(TextWrapping::Wrap)
                    .is_text_selection_enabled(true);
                return match menu {
                    Some(menu) => block.menu(menu),
                    None => block.into(),
                };
            }
            if let Some(formatted) = message_rich_text(runs) {
                let block = RichTextBlock::new()
                    .paragraphs(formatted)
                    .font_size(size)
                    .text_wrapping(TextWrapping::Wrap)
                    .is_text_selection_enabled(true);
                return match menu {
                    Some(menu) => block.menu(menu),
                    None => block.into(),
                };
            }
        }
        let block = label(text_value, size, text_brush, FontWeight::NORMAL)
            .text_wrapping(TextWrapping::Wrap)
            .is_text_selection_enabled(true);
        match menu {
            Some(menu) => block.menu(menu),
            None => block.into(),
        }
    }
}

struct MessageTextSpec<'a> {
    thread: &'a Thread,
    msg: &'a ChatMessage,
    text: &'a str,
    size: f64,
    brush: Brush,
    palette: &'a Palette,
}

fn message_rich_text(runs: Vec<crate::gui::messages::InlineMdRun>) -> Option<RichText> {
    use crate::gui::messages::InlineMdRun;

    if !runs.iter().any(|run| {
        matches!(
            run,
            InlineMdRun::Bold(_)
                | InlineMdRun::Italic(_)
                | InlineMdRun::Link { .. }
                | InlineMdRun::Mention(_)
        )
    }) {
        return None;
    }
    let mut inlines = Vec::new();
    for run in runs {
        let (text, bold, italic) = match run {
            InlineMdRun::Bold(text) | InlineMdRun::Mention(text) => (text, true, false),
            InlineMdRun::Italic(text) => (text, false, true),
            InlineMdRun::Link { label, url } => {
                if let Some(uri) = reqwest::Url::parse(&url).ok().filter(|uri| {
                    matches!(uri.scheme(), "http" | "https") && uri.host_str().is_some()
                }) {
                    inlines.push(RichTextInline::Hyperlink(RichTextHyperlink {
                        text: label,
                        uri: uri.to_string(),
                    }));
                    if inlines.len() > MAX_RICH_INLINES {
                        return None;
                    }
                    continue;
                }
                (label, false, false)
            }
            InlineMdRun::Plain(text) => (text, false, false),
            InlineMdRun::Underline(text) => (format!("__{text}__"), false, false),
            InlineMdRun::Strike(text) => (format!("~~{text}~~"), false, false),
            InlineMdRun::Code(text) => (format!("`{text}`"), false, false),
        };
        for (index, line) in text.split('\n').enumerate() {
            if index > 0 {
                inlines.push(RichTextInline::LineBreak);
            }
            if !line.is_empty() {
                inlines.push(RichTextInline::Run(RichTextRun {
                    text: line.into(),
                    is_bold: bold,
                    is_italic: italic,
                }));
            }
            if inlines.len() > MAX_RICH_INLINES {
                return None;
            }
        }
    }
    Some(RichText::single_paragraph(inlines))
}

const MAX_RICH_INLINES: usize = 128;

const SETTINGS_CATEGORIES: [(assets::ZaloIcon, &str, &str); 10] = [
    (assets::ZaloIcon::Settings, "Cài đặt chung", "General"),
    (
        assets::ZaloIcon::Security,
        "Tài khoản và bảo mật",
        "Account and security",
    ),
    (assets::ZaloIcon::Lock, "Quyền riêng tư", "Privacy"),
    (
        assets::ZaloIcon::Sync,
        "Đồng bộ và sao lưu",
        "Sync and backup",
    ),
    (
        assets::ZaloIcon::Storage,
        "Quản lý dữ liệu",
        "Data management",
    ),
    (assets::ZaloIcon::Theme, "Giao diện", "Appearance"),
    (assets::ZaloIcon::NotifOn, "Thông báo", "Notifications"),
    (assets::ZaloIcon::TabChatLine, "Tin nhắn", "Messages"),
    (assets::ZaloIcon::Call, "Cài đặt cuộc gọi", "Call settings"),
    (assets::ZaloIcon::Tools, "Tiện ích", "Utilities"),
];

pub(super) fn theme_previews(mode: &str, palette: &Palette, context: &mut ViewContext<WinUiApp>) -> View {
    const THEMES: [(&str, &str, &[u8]); 3] = [
        (
            "dark",
            "Tối",
            include_bytes!("../../assets/settings-theme-dark.png"),
        ),
        (
            "light",
            "Sáng",
            include_bytes!("../../assets/settings-theme-light.png"),
        ),
        (
            "system",
            "Theo hệ thống",
            include_bytes!("../../assets/settings-theme-system.png"),
        ),
    ];
    let cards: Vec<View> = THEMES
        .iter()
        .enumerate()
        .map(|(index, &(theme, name, preview))| {
            let checked = if matches!(mode, "light" | "system") {
                mode == theme
            } else {
                index == 0
            };
            let mut img_overlays: Vec<View> = vec![Image::new()
                .source_data(EncodedImage::from_static(preview))
                .height(74.0)
                .stretch(Stretch::Uniform)
                .is_hit_test_visible(false)
                .into()];
            if checked {
                img_overlays.push(
                    Border::new()
                        .horizontal_alignment(HorizontalAlignment::Right)
                        .vertical_alignment(VerticalAlignment::Bottom)
                        .margin(Thickness::new(0.0, 0.0, 6.0, 6.0))
                        .is_hit_test_visible(false)
                        .content(assets::check_rounded_icon(18.0))
                        .into(),
                );
            }
            let card_border = Border::new()
                .corner_radius(8.0)
                .border_brush(if checked {
                    palette.accent_brush()
                } else {
                    palette.border_subtle_brush()
                })
                .border_thickness(if checked { 2.0 } else { 1.0 })
                .padding(Thickness::uniform(6.0))
                .background(if checked {
                    palette.accent_tonal_bg
                } else {
                    palette.header_bg
                })
                .content(
                    StackPanel::new().spacing(6.0).children((
                        Border::new()
                            .corner_radius(6.0)
                            .content(Grid::new().children(img_overlays)),
                        label(
                            name,
                            12.5,
                            if checked {
                                Brush::Solid(palette.accent_tonal_text)
                            } else {
                                palette.primary()
                            },
                            if checked {
                                FontWeight::SEMI_BOLD
                            } else {
                                FontWeight::MEDIUM
                            },
                        )
                        .horizontal_alignment(HorizontalAlignment::Center)
                        .text_alignment(TextAlignment::Center),
                    )),
                );
            Button::new()
                .grid_column(index as i32)
                .style(ButtonStyle::Subtle)
                .resource_overrides(transparent_button_resources())
                .automation_name(name)
                .padding(0.0)
                .min_width(0.0)
                .horizontal_alignment(HorizontalAlignment::Stretch)
                .horizontal_content_alignment(HorizontalAlignment::Stretch)
                .on_click(context.message(Message::ThemeSelected(Some(index))))
                .content(card_border)
                .into()
        })
        .collect();
    Grid::new()
        .columns([GridLength::STAR; 3])
        .column_spacing(10.0)
        .margin(Thickness::new(14.0, 8.0, 14.0, 8.0))
        .children(cards)
        .into()
}

pub(super) fn settings_note(text: &str, palette: &Palette) -> View {
    label(text, 12.5, palette.secondary(), FontWeight::NORMAL)
        .text_wrapping(TextWrapping::Wrap)
        .margin(Thickness::new(16.0, 2.0, 16.0, 10.0))
        .into()
}

pub(super) fn device_combo(
    name: &str,
    selected: &str,
    mut devices: Vec<String>,
    camera: bool,
    context: &mut ViewContext<WinUiApp>,
) -> View {
    if !selected.is_empty() && !devices.iter().any(|device| device == selected) {
        devices.push(selected.to_owned());
    }
    devices.insert(0, String::new());
    let selected_index = devices.iter().position(|device| device == selected);
    ComboBox::new()
        .automation_name(name)
        .items_source(devices.iter().map(|device| {
            if device.is_empty() {
                "Thiết bị mặc định"
            } else {
                device.as_str()
            }
        }))
        .selected_index(selected_index)
        .min_width(132.0)
        .max_width(218.0)
        .on_selection_changed(context.callback(move |index: Option<usize>| {
            Message::CallDeviceSelected(camera, index.and_then(|i| devices.get(i)).cloned())
        }))
        .into()
}

fn settings_group(rows: Vec<View>, palette: &Palette) -> View {
    Border::new()
        .background(Brush::Solid(palette.settings_card))
        .corner_radius(8.0)
        .padding(Thickness::new(0.0, 4.0, 0.0, 4.0))
        .content(StackPanel::new().spacing(0.0).children(rows))
        .into()
}

pub(super) fn settings_section(title: &str, rows: Vec<View>, palette: &Palette) -> View {
    StackPanel::new()
        .spacing(8.0)
        .children((
            label(title, 14.5, palette.primary(), FontWeight::SEMI_BOLD)
                .margin(Thickness::new(16.0, 4.0, 0.0, 0.0)),
            settings_group(rows, palette),
        ))
        .into()
}

pub(super) fn settings_row(label_text: &str, control: View, palette: &Palette) -> View {
    Border::new()
        .padding(Thickness::new(16.0, 4.0, 16.0, 4.0))
        .content(
            Grid::new()
                .columns([GridLength::STAR, GridLength::Auto])
                .column_spacing(16.0)
                .min_height(28.0)
                .children((
                    label(label_text, 13.5, palette.primary(), FontWeight::MEDIUM)
                        .vertical_alignment(VerticalAlignment::Center)
                        .text_wrapping(TextWrapping::Wrap),
                    Border::new()
                        .grid_column(1)
                        .vertical_alignment(VerticalAlignment::Center)
                        .content(control),
                )),
        )
        .into()
}

pub(super) fn zalo_switch(
    name: &str,
    is_on: bool,
    palette: &Palette,
    callback: impl IntoPayloadCallback<bool>,
) -> View {
    let thumb = Border::new()
        .background(if is_on {
            Color::rgb(255, 255, 255)
        } else {
            palette.text_secondary
        })
        .corner_radius(6.0)
        .width(12.0)
        .height(12.0)
        .horizontal_alignment(if is_on {
            HorizontalAlignment::Right
        } else {
            HorizontalAlignment::Left
        })
        .vertical_alignment(VerticalAlignment::Center);
    let track = Border::new()
        .width(34.0)
        .height(20.0)
        .corner_radius(10.0)
        .background(if is_on {
            palette.accent
        } else {
            palette.settings_card
        })
        .border_brush(Brush::Solid(if is_on {
            palette.accent
        } else {
            palette.text_secondary
        }))
        .border_thickness(1.0)
        .padding(3.0)
        .vertical_alignment(VerticalAlignment::Center)
        .horizontal_alignment(HorizontalAlignment::Right)
        .content(thumb);
    Grid::new()
        .width(40.0)
        .children((
            ToggleSwitch::new()
                .automation_name(name)
                .is_on(is_on)
                .on_content(Border::new().width(0.0))
                .off_content(Border::new().width(0.0))
                .min_width(0.0)
                .height(28.0)
                .on_toggled(callback),
            Border::new()
                .width(40.0)
                .horizontal_alignment(HorizontalAlignment::Center)
                .background(Brush::Solid(palette.settings_card))
                .is_hit_test_visible(false)
                .content(track),
        ))
        .into()
}

pub(super) fn settings_combo<const N: usize>(
    name: &str,
    items: [&'static str; N],
    selected: Option<usize>,
    callback: impl IntoPayloadCallback<Option<usize>>,
) -> View {
    ComboBox::new()
        .automation_name(name)
        .items_source(items)
        .selected_index(selected)
        .max_width(218.0)
        .min_width(132.0)
        .on_selection_changed(callback)
        .into()
}

pub(super) fn settings_action_button(
    text: &str,
    accent: bool,
    palette: &Palette,
    callback: impl IntoUnitCallback,
) -> View {
    let button = if accent {
        zalo_primary_button(text, palette)
    } else {
        zalo_neutral_button(text, palette)
    };
    button.on_click(callback).into()
}
