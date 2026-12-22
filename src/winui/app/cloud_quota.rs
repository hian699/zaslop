//! Local-size fallback for the unavailable Zalo cloud quota. The subtotal
//! describes only loaded conversation messages, never server usage.

use windows_reactor::{FontWeight, StackPanel, TextWrapping, Thickness, View};

use super::views::label;
use crate::chat::Thread;
use crate::gui::winui_bridge::attachment_file_size_bytes;
use crate::message_model::MessageKind;
use crate::winui::util::Palette;

const LOCAL_SAMPLE_LIMIT: usize = 200;

pub(super) fn render(thread: &Thread, palette: &Palette) -> View {
    let local_bytes = thread
        .messages
        .iter()
        .rev()
        .take(LOCAL_SAMPLE_LIMIT)
        .filter(|msg| {
            matches!(
                msg.kind,
                MessageKind::Photo | MessageKind::Video | MessageKind::File | MessageKind::Voice
            )
        })
        .filter_map(attachment_file_size_bytes)
        .fold(0_u64, u64::saturating_add);

    let mut rows: Vec<View> = vec![
        label(
            "Dung lượng lưu trữ",
            15.0,
            palette.primary(),
            FontWeight::SEMI_BOLD,
        )
        .into(),
        label(
            "Dung lượng trên Zalo chưa khả dụng.",
            13.0,
            palette.secondary(),
            FontWeight::NORMAL,
        )
        .text_wrapping(TextWrapping::Wrap)
        .into(),
    ];
    if local_bytes > 0 {
        rows.push(
            label(
                &format!(
                    "Kích thước đã biết trong tin nhắn gần đây: {} (chưa đầy đủ)",
                    crate::chat::format_file_size(local_bytes)
                ),
                12.0,
                palette.secondary(),
                FontWeight::NORMAL,
            )
            .text_wrapping(TextWrapping::Wrap)
            .into(),
        );
    }

    StackPanel::new()
        .spacing(6.0)
        .margin(Thickness::new(14.0, 10.0, 14.0, 10.0))
        .children(rows)
        .into()
}
