# Changelog

Mọi thay đổi đáng chú ý của project được ghi vào đây, theo [Keep a Changelog](https://keepachangelog.com/en/1.1.0/) và [Semantic Versioning](https://semver.org/).

## [0.2.0] - 2026-12-09

### Added

- Tỷ lệ test/code: phân loại file test theo thư mục (`tests/`, `__tests__/`, ...) và tên (`test_*`, `*_test.*`, `*.test.*`, `*.spec.*`), tổng hợp toàn repo và theo ngôn ngữ.
- Đếm hàm và độ dài hàm (heuristic theo từ khóa từng ngôn ngữ, arrow-function và khai báo kiểu C): tổng số, trung bình/trung vị/tối đa, histogram độ dài và danh sách hàm dài nhất.
- Thống kê EOL/indent: file CRLF, LF, lẫn EOL, file indent bằng tab/space; file không phải UTF-8 được đếm riêng thay vì gộp vào binary.
- Dependency inventory: đọc `Cargo.toml`, `package.json`, `go.mod`, `requirements.txt`, `pyproject.toml` — gom theo hệ sinh thái với loại dependency (chính/dev/build/peer/optional), không ghi phiên bản.
- Report HTML dạng tab theo phong cách Databricks (sidebar Overview/Languages/Structure/Functions & tests/Hygiene/Dependencies/Files), theme sáng/tối/system với nút chuyển đổi, biểu đồ tròn và thanh theo hue riêng từng ngôn ngữ.
- CI workflow (fmt, clippy `-D warnings`, test) và tài liệu rule dự án `AGENTS.md`.

### Changed

- Tổ chức lại `src/` thành library (`src/lib.rs`) + entry point mỏng, tách module theo concern (`cli`, `text`, `aggregate`, `manifest`, `lang_test`, `report/html/*`); unit test chuyển sang `tests/unit/` mirror cấu trúc `src/`.
- Phiên bản CLI lấy từ `CARGO_PKG_VERSION`; crate khai báo `rust-version = "1.87"`.

## [0.1.0] - 2026-12-09

### Added

- CLI `codebase-stats` quét cây thư mục, tôn trọng `.gitignore`, bỏ qua file binary và file quá lớn.
- Thống kê theo ngôn ngữ: file, code/comment/blank lines, bytes, share; nhận diện theo extension và tên file đặc biệt.
- Report HTML tự chứa (inline CSS, không JS / asset ngoài) và tự mở trên trình duyệt mặc định.
- Tín hiệu tĩnh bổ sung: marker `TODO`/`FIXME`/`HACK`/`XXX`, dòng dài > 120 ký tự, file rỗng, file ≥ 1000 code lines, thiếu trailing newline, file trùng lặp nguyên nội dung, phân phối dung lượng/số dòng, file sửa gần nhất/cũ nhất.
- Định dạng xuất `text` (stdout) và `json` qua `--format`; các tùy chọn `--output`, `--no-open`, `--hidden`, `--no-gitignore`, `--max-file-size`, `--top`.
