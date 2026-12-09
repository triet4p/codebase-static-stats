# Changelog

Mọi thay đổi đáng chú ý của project được ghi vào đây, theo [Keep a Changelog](https://keepachangelog.com/en/1.1.0/) và [Semantic Versioning](https://semver.org/).

## [0.1.0] - 2026-12-09

### Added

- CLI `codebase-stats` quét cây thư mục, tôn trọng `.gitignore`, bỏ qua file binary và file quá lớn.
- Thống kê theo ngôn ngữ: file, code/comment/blank lines, bytes, share; nhận diện theo extension và tên file đặc biệt.
- Report HTML tự chứa (inline CSS, không JS / asset ngoài) và tự mở trên trình duyệt mặc định.
- Tín hiệu tĩnh bổ sung: marker `TODO`/`FIXME`/`HACK`/`XXX`, dòng dài > 120 ký tự, file rỗng, file ≥ 1000 code lines, thiếu trailing newline, file trùng lặp nguyên nội dung, phân phối dung lượng/số dòng, file sửa gần nhất/cũ nhất.
- Định dạng xuất `text` (stdout) và `json` qua `--format`; các tùy chọn `--output`, `--no-open`, `--hidden`, `--no-gitignore`, `--max-file-size`, `--top`.
