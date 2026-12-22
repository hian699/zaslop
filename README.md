# Zaslop

[![Release](https://img.shields.io/github/v/release/hian699/zaslop?label=release)](https://github.com/hian699/zaslop/releases)
[![CI & Release](https://github.com/hian699/zaslop/actions/workflows/ci-release.yml/badge.svg)](https://github.com/hian699/zaslop/actions/workflows/ci-release.yml)
[![Rust](https://img.shields.io/badge/rust-stable-orange.svg)](https://www.rust-lang.org/)
[![Platform](https://img.shields.io/badge/platform-Windows%20%28WinUI%203%29%20%7C%20Linux%20%7C%20macOS-blue.svg)](https://github.com/hian699/zaslop/releases)
[![License: MIT OR Apache-2.0](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue.svg)](LICENSE-MIT)

**Zaslop** là **bản fork cộng đồng không chính thức** từ dự án mã nguồn mở **[ctdozlite](https://github.com/ctdoteam1110/ctdozlite)**. Trên Windows, toàn bộ giao diện được **làm lại bằng WinUI 3** (Windows App SDK) viết trực tiếp bằng **Rust** thông qua **`windows-reactor`** và **`windows-rs` (`windows` / `windows-sys`)**, kết hợp **Direct3D 11 / DXGI / Windows Media Foundation** — **không Electron, không Chromium, không Node.js**.

Giao diện được thiết kế **bám sát bố cục và trải nghiệm của Zalo Desktop bản chính** để người dùng dễ làm quen, nhưng đây **KHÔNG phải ứng dụng chính thức của Zalo / VNG** và cũng **không phải bản phát hành chính thức từ nhóm `ctdozlite`**.

- **Tải bản fork:** [GitHub Releases (zaslop)](https://github.com/hian699/zaslop/releases) · [Hướng dẫn cài đặt](docs/CAI_DAT.md)
- **Dự án gốc (Upstream):** [ctdoteam1110/ctdozlite](https://github.com/ctdoteam1110/ctdozlite)
- **Tài liệu & tra cứu:** [Tính năng & giới hạn](docs/TINH_NANG.md) · [Lỗi đã biết](docs/DA_BIET.md) · [Xử lý sự cố](docs/KHAC_PHUC_SU_CO.md)

![Cảnh báo miễn trừ trách nhiệm & sở hữu trí tuệ](docs/assets/warning-vi.svg)

> [!CAUTION]
> - **Không phải ứng dụng chính thức:** Zaslop là bản fork bên thứ ba, **không liên kết, không được tài trợ và không được xác nhận bởi VNG Corporation / Zalo**, đồng thời **không đại diện cho dự án gốc `ctdozlite`**. Mọi nhãn hiệu, tên gọi và thiết kế nhận diện `Zalo` thuộc quyền sở hữu của VNG Corporation; giao diện tương đồng chỉ nhằm mang lại trải nghiệm quen thuộc khi thử nghiệm bản native.
> - **Phi thương mại & Mục đích nghiên cứu:** Dự án chỉ phục vụ học tập, nghiên cứu kỹ thuật giao diện native và tương thích giao thức (*Educational & Interoperability Research Only*) — hoàn toàn không thu phí, không quảng cáo, không thu thập dữ liệu người dùng.
> - **Người dùng tự chịu trách nhiệm:** Vì là client bên thứ ba không chính thức, phần mềm có thể phát sinh lỗi, thiếu tính năng hoặc gián đoạn khi máy chủ thay đổi giao thức. Xem thêm cam kết phản hồi / gỡ bỏ trong 72 giờ tại mục [Pháp lý & Miễn trừ trách nhiệm](#pháp-lý--miễn-trừ-trách-nhiệm).

![Giao diện Zaslop WinUI 3 trên Windows](docs/assets/demo-windows.png)

---

## Về bản fork này (Zaslop vs. ctdozlite gốc)

Bản fork này giữ lại phần lõi thuần Rust đã được cộng đồng xây dựng ở `ctdozlite`, đồng thời tập trung làm mới hoàn toàn giao diện Windows bằng WinUI 3 và thử nghiệm thêm một số tính năng đồng bộ/bảo mật:

- **Kế thừa lõi thuần Rust từ `ctdozlite`:** Kết nối trực tiếp API & WebSocket Zalo, lưu trữ SQLite WAL đa tài khoản, Dual Sync thuần Rust (iOS Sync V2 / Android Sync V1), gọi thoại/video VoIP thuần Rust (`cpal` + `opus` + OpenH264/H.264), chế độ Terminal (`ratatui`), Local REST/MCP Server, kịch bản Rhai và cầu nối Telegram ↔ Zalo.
- **Làm lại giao diện Windows bằng WinUI 3:** Thay thế giao diện `egui` trên Windows bằng **WinUI 3** (Windows App Runtime 2.x) qua **`windows-reactor`** + **`windows-rs`**, thiết kế **theo chuẩn bố cục Zalo Desktop bản chính** (thanh điều hướng trái, danh sách hội thoại, khung chat, thanh thông tin hội thoại bên phải, cửa sổ xem media riêng, thẻ đính kèm, reaction/sticker/poll, chủ đề Sáng / Tối / Theo hệ thống).
- **Tăng tốc phần cứng & tích hợp native Windows:** Sử dụng **Direct3D 11 + DXGI (`SwapChainPanel`) + Windows Media Foundation** để phát video trực tiếp mượt mà; tích hợp sâu Win32 / DWM / Shell (khay hệ thống System Tray, thông báo native Windows, tự khởi động, mã hóa phiên bằng Windows DPAPI).
- **Mở rộng trong nhánh fork:** Bổ sung thử nghiệm **mã hóa đầu cuối E2EE (Signal Protocol v3)** viết thuần Rust, đồng bộ ghim/bảng tin, đồng bộ xóa tin nhắn, thẻ liên hệ/video và hiển thị media động.
- **Linux & macOS:** Tiếp tục dùng giao diện **`eframe` / `egui`** từ upstream `ctdozlite` (kèm helper Swift trên macOS và StatusNotifierItem/D-Bus trên Linux).

| Nền tảng | Giao diện (UI) | Thành phần native chính | Lõi chung |
| :--- | :--- | :--- | :--- |
| **Windows (x64)** | **WinUI 3** (làm lại theo bố cục Zalo Desktop bản chính) | `windows-reactor`, `windows-rs` (`windows` / `windows-sys`), Direct3D 11, DXGI, Media Foundation, Win32/DWM/Shell, DPAPI | Rust core, `tokio`, `reqwest`, `rusqlite` (WAL), VoIP (`cpal`/`opus`/H.264), Dual Sync, E2EE (thử nghiệm) |
| **Linux** | **`eframe` / `egui`** (kế thừa từ `ctdozlite`) | `ksni` (StatusNotifierItem / D-Bus), X11 / Wayland | Như trên |
| **macOS** | **`eframe` / `egui`** (kế thừa từ `ctdozlite`) | Swift native helpers (`DailyNotifier`, `MediaPreview`, `HistoryCodec`) | Như trên |

---

## Tính năng chính

- **Nhắn tin & Media thời gian thực:** Chat 1-1, Nhóm, Cloud của tôi, trả lời trích dẫn, chuyển tiếp, thả cảm xúc (reaction), ghim/bảng tin, thu hồi/xóa tin nhắn, bình chọn nhóm (Polls), `@mention` chuẩn UTF-16, dán ảnh `Ctrl+V` / `Cmd+V`, sticker/media động, phát video trực tiếp và xem trước nhiều định dạng tài liệu (PDF/SVG/Word/Excel/PPT/CSV/tệp nén/mã nguồn).
- **Giao diện Windows WinUI 3 theo chuẩn Zalo Desktop:** Bố cục quen thuộc với chủ đề Sáng / Tối / Theo hệ thống, cửa sổ xem ảnh/video riêng và thanh thông tin hội thoại bên phải.
- **Mã hóa đầu cuối E2EE (thử nghiệm):** Hỗ trợ thử nghiệm **Signal Protocol v3** viết thuần Rust trong nhánh fork.
- **Đồng bộ lịch sử Dual Sync thuần Rust:** Tự động thử iOS Sync V2 thuần Rust và chuyển sang Android Sync V1 (RSA-2048 + AES-256 + LZMA2) khi cần.
- **Quản lý dữ liệu 3 tầng & Đa tài khoản:** Lưu trữ SQLite WAL tách biệt theo từng tài khoản (`accounts/<uin>_history.db`), phân tách dung lượng **Media / Bộ nhớ đệm / Hệ thống**, dọn dẹp nhanh và đổi thư mục lưu trữ.
- **Khóa PIN 4 số & Khay hệ thống:** Đặt PIN khóa nhanh (`Ctrl+L`), tự khóa khi máy rảnh/ngủ, ẩn nội dung thông báo; hỗ trợ System Tray trên Windows & Linux.
- **Gọi thoại & Video 1-1 thuần Rust:** Báo hiệu cuộc gọi, bắt tay ZRTP, âm thanh `cpal` + `opus` và video H.264 RTP/RTCP không cần `ZaloCall.exe`.
- **Đa chế độ & Tự động hóa:** GUI (WinUI 3 trên Windows / `egui` trên Linux & macOS), TUI (`ratatui`), Local REST/MCP Server, kịch bản Rhai, hẹn giờ gửi tin và cầu nối 2 chiều Telegram ↔ Zalo.

---

## Cài đặt & Sử dụng nhanh

Tải gói dựng sẵn mới nhất tại **[GitHub Releases](https://github.com/hian699/zaslop/releases)** (xem kiểm tra SHA-256 chi tiết ở [`docs/CAI_DAT.md`](docs/CAI_DAT.md)):

| Hệ điều hành | Gói phát hành | Cách dùng |
| :--- | :--- | :--- |
| **Windows (x64)** | Bộ cài `.exe` / Portable `.exe` | Chạy bộ cài hoặc mở trực tiếp `zaslop.exe` |
| **macOS** | `.dmg` (`arm64`, `x86_64`, Universal) | Mở `.dmg`, kéo `Zaslop.app` vào `/Applications` |
| **Linux** | `.deb` (chuẩn & glibc 2.31), `.rpm`, `.AppImage`, `.tar.gz` | Cài qua `apt`/`dnf` hoặc `chmod +x` rồi chạy `.AppImage` |

> [!NOTE]
> Giao diện Windows sử dụng **WinUI 3**. Bộ cài `.exe` sẽ tự thiết lập **Windows App Runtime** nếu máy chưa có bản tương thích. Nếu dùng bản **portable**, hãy cài [Microsoft Windows App Runtime](https://learn.microsoft.com/windows/apps/windows-app-sdk/downloads) **2.6.4 trở lên thuộc dòng 2.x (x64)**. Linux và macOS tiếp tục dùng `egui`.

### Lệnh CLI thường dùng

| Lệnh | Chức năng |
| :--- | :--- |
| `zaslop --gui` | Mở giao diện đồ họa desktop *(mặc định)* |
| `zaslop --tui --qr` | Mở giao diện Terminal (TUI) kèm mã QR đăng nhập |
| `zaslop --data-dir <PATH> --gui` | Chỉ định thư mục riêng lưu session, DB, media & cache |
| `zaslop --gui --dev` | Bật chế độ chẩn đoán & log chi tiết *(Dev Inspector có trong giao diện `egui`)* |
| `zaslop --check-update` | Kiểm tra bản cập nhật mới từ GitHub Releases |
| `zaslop --logout` | Đăng xuất và xóa phiên lưu cục bộ |

<details>
<summary><b>🛠️ Tự biên dịch từ mã nguồn (Windows / Linux / macOS) — Nhấn để mở</b></summary>

Yêu cầu: **Rust stable**, **CMake 3.15+**, trình biên dịch C/C++ (để biên dịch tĩnh `libopus` & `sqlite3`), và `ffmpeg` trong `PATH` *(tùy chọn cho gọi video)*. Với CMake 4.x, đặt `CMAKE_POLICY_VERSION_MINIMUM=3.5`.

```bash
# Linux (Ubuntu/Debian cài phụ thuộc trước):
# sudo apt install -y build-essential cmake pkg-config libasound2-dev libxcb-render0-dev \
#   libxcb-shape0-dev libxcb-xfixes0-dev libxkbcommon-dev libssl-dev libgtk-3-dev zenity xclip wl-clipboard ffmpeg

git clone https://github.com/hian699/zaslop.git
cd zaslop
CMAKE_POLICY_VERSION_MINIMUM=3.5 cargo build --release --locked --bin zaslop
```

Trên Windows PowerShell:

```powershell
git clone https://github.com/hian699/zaslop.git
cd zaslop
$env:CMAKE_POLICY_VERSION_MINIMUM="3.5"
cargo build --release --locked --bin zaslop
```

Đầu ra trên Windows nằm tại `target\release\zaslop.exe`.
</details>

---

## Bảo mật & Quyền riêng tư

![Cảnh báo bảo mật dữ liệu & khóa phiên](docs/assets/security-vi.svg)

> [!CAUTION]
> - **Bảo vệ khóa phiên ([`SESSION_SECURITY.md`](SESSION_SECURITY.md)):** Tệp `session.json` được mã hóa cục bộ qua `session_vault` (DPAPI trên Windows, khóa theo máy/người dùng trên macOS/Linux) chứa thông tin phiên `zpw_sek`, `zpw_enk` và IMEI. Tuyệt đối **không gửi, đính kèm vào Issue hay commit** `session.json`, `*.db`, `app_settings.json`, `*.log`. Nếu lỡ lộ, mở ngay Zalo trên điện thoại (*Cài đặt → Tài khoản và bảo mật → Lịch sử đăng nhập*) để đăng xuất.
> - **Dữ liệu hoàn toàn cục bộ:** Mặc định ứng dụng chỉ kết nối trực tiếp máy chủ Zalo chính thức (giống `chat.zalo.me`), không qua proxy trung gian. Nội dung chat chỉ đi tới bên thứ ba khi chính bạn bật **Trợ lý AI** (endpoint LLM tự chọn) hoặc **Cầu nối Telegram ↔ Zalo**.

---

## Tài liệu dự án

| Tài liệu | Nội dung |
| :--- | :--- |
| [Tính năng & giới hạn](docs/TINH_NANG.md) | Trạng thái hoạt động thực tế của từng tính năng |
| [Hướng dẫn cài đặt](docs/CAI_DAT.md) · [Sử dụng](docs/HUONG_DAN_SU_DUNG.md) | Cài đặt đa nền tảng, kiểm tra SHA-256, phím tắt & cờ CLI |
| [Kiến trúc hệ thống](docs/KIEN_TRUC_HE_THONG.md) · [Giao thức](docs/GIAO_THUC_ZALO.md) | Thiết kế UI/Worker, SQLite WAL, `ParamCipher v2` & `signkey` |
| [Xử lý sự cố](docs/KHAC_PHUC_SU_CO.md) · [Cầu nối Telegram](docs/CAU_TELEGRAM_ZALO.md) | Bảng mã lỗi Zalo thường gặp & thiết lập đồng bộ Telegram |
| [AGENTS.md](AGENTS.md) · [SESSION_SECURITY.md](SESSION_SECURITY.md) | Quy chuẩn bảo mật, đóng góp mã nguồn & cổng kiểm tra tự động |

---

## Ghi công dự án gốc (Upstream) & Đóng góp

**Zaslop** được fork từ dự án mã nguồn mở **[ctdozlite](https://github.com/ctdoteam1110/ctdozlite)**. Xin trân trọng ghi nhận toàn bộ công sức của các tác giả chính **TIPC1110**, **Đỗ Trung Thành** và cộng đồng đóng góp của dự án gốc:

| Thành viên | GitHub | Đóng góp chính (upstream `ctdozlite`) |
| :--- | :--- | :--- |
| **TIPC1110** | [@TIPC1110](https://github.com/TIPC1110) | Kiến trúc lõi, VoIP engine, `egui` shell, Danh bạ/Nhật ký, App Lock, Quản lý dữ liệu 3 tầng & phát hành |
| **Đỗ Trung Thành** | [@thanhdo1110](https://github.com/thanhdo1110) | GUI modular, Atom One Dark, MCP/REST API, Hẹn giờ tin nhắn, Auto-Updater & xử lý 25+ Issues |
| **Thuong Tin** | [@thuongtin](https://github.com/thuongtin) | 10 PRs: `--data-dir`, macOS helpers, atomic session, media cache, updater, định danh tin nhắn & trích dẫn |
| **Đỗ Mạnh Cường** | [@cuongdm75](https://github.com/cuongdm75) | Chọn thư mục tải native, tùy chỉnh UI, trả lời trích dẫn, chuyển tiếp tin nhắn & bảo toàn link card |
| **Trần Đức Thịnh** | [@Fin12n](https://github.com/Fin12n) | Thiết kế lại thẻ tập tin, phát video trực tiếp, cải tiến UI/UX & giải mã Sync V2 protobuf |
| **hoanglong149** | [@hoanglong149](https://github.com/hoanglong149) | Wasmtime Sync V2, chống thu hồi, tối ưu CPU/RAM, TUI + LLM Agent & cầu nối Telegram ↔ Zalo |
| **ngxccc · TraiNguyenVan · ducseul · gr219 · GrootTheDeveloper · minhngoc2512 · Leoaxo098 · ziq3 · NamGTitm · Keinamvy · NguyenThoaizippro · thanhtrieunguyen · teexiii · Trinity030-dev · bangpham9706 · khonloi** | Cộng đồng GitHub | Pure-Rust Sync V2, macOS `Cmd+V`/`NSImage`, đồng bộ tắt thông báo & `download_dir`, zoom xem ảnh, bộ gõ Linux IME, đa tài khoản, album đa tệp, Tray, Twemoji & Polls |

👉 Danh sách vinh danh đầy đủ các thành viên đóng góp của dự án gốc: **[Bảng vàng Contributors (ctdozlite)](https://ctdozlite.ctdo.net/contributors.html)**.

---

## Pháp lý & Miễn trừ trách nhiệm

`Zaslop` trân trọng cảm ơn **VNG Corporation** và đội ngũ **Zalo** đã xây dựng nền tảng nhắn tin phục vụ hàng chục triệu người dùng Việt Nam, đồng thời cảm ơn cộng đồng **[ctdozlite](https://github.com/ctdoteam1110/ctdozlite)** đã tạo ra nền tảng lõi thuần Rust.

- **Không phải sản phẩm chính thức & Không sở hữu thương hiệu:** Toàn bộ ứng dụng là client bên thứ ba viết độc lập bằng Rust từ nghiên cứu tương thích giao thức nhằm mục đích học tập. Chúng tôi không sở hữu thương hiệu, tên gọi hay logo `Zalo` (chỉ dùng ở mức mô tả tương thích) và không đóng gói mã máy hay tài nguyên gốc của Zalo trong bản phát hành.
- **Tài nguyên thử nghiệm bên thứ ba:** Bộ ảnh thử nghiệm `src/assets/ami_fat_cat/` (tác phẩm của họa sĩ gốc) không thuộc quyền sở hữu của dự án và sẽ được **gỡ bỏ ngay lập tức** khi chủ sở hữu yêu cầu. Thư mục `web-bundle/` trước đây đã được gỡ bỏ hoàn toàn khỏi kho mã nguồn.
- **Cam kết phản hồi trong 72 giờ:** Mọi yêu cầu hợp pháp từ VNG Corporation, đại diện Zalo hoặc chủ sở hữu quyền (gỡ bỏ, đổi tên, điều chỉnh nội dung) qua **[GitHub Issues của hian699/zaslop](https://github.com/hian699/zaslop/issues)** đều được phản hồi và thực thi trong vòng **72 giờ**.

## Giấy phép

Phân phối dưới giấy phép kép **[MIT](LICENSE-MIT) OR [Apache-2.0](LICENSE-APACHE)**, kế thừa từ dự án gốc `ctdozlite`, cho mục đích học tập và nghiên cứu kỹ thuật hệ thống.
