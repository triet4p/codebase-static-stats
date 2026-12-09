# codebase-stats

CLI Rust thống kê tĩnh codebase: LOC theo ngôn ngữ, tín hiệu sức khỏe code, và report HTML tự mở trên trình duyệt. Không cần server — một file HTML tự chứa (inline CSS, không JS, không asset ngoài).

## Cài đặt / chạy

```bash
cargo build --release
./target/release/codebase-stats .            # HTML -> ./codebase-stats.html, tự mở browser
./target/release/codebase-stats path/to/repo --format text
./target/release/codebase-stats path/to/repo --format json -o stats.json
```

## Tính năng 0.1.0

- **Theo ngôn ngữ**: số file, code / comment / blank / total lines, bytes, share — nhận diện theo extension + tên file đặc biệt (`Dockerfile`, `Makefile`, `CMakeLists.txt`, …), tách comment theo cú pháp từng ngôn ngữ (line + block).
- **Theo thư mục gốc + extension**: gom nhóm top-level directory và đuôi file phổ biến.
- **Phân phối**: bucket theo dung lượng file và số dòng/file.
- **Top files**: lớn nhất theo bytes, dài nhất theo code lines.
- **Markers**: tổng hợp `TODO` / `FIXME` / `HACK` / `XXX` (không phân biệt hoa thường) và file chứa nhiều nhất.
- **Health signals**: file rỗng, file ≥ 1000 code lines, thiếu trailing newline, tổng số dòng > 120 ký tự.
- **Duplicate files**: nhóm file giống hệt từng byte (hash + size), tính bytes lãng phí.
- **Thời gian**: file sửa gần nhất / cũ nhất (UTC).
- Tôn trọng `.gitignore` (và `.git/info/exclude`, global gitignore), bỏ qua file binary (chứa NUL / không phải UTF-8) và file quá lớn. File report tự ghi không bao giờ được tính lại vào chính nó.

### CLI

```text
codebase-stats [PATH] [OPTIONS]
  -o, --output <FILE>      File report (mặc định: codebase-stats.html / .json)
      --format <FMT>       html (mặc định) | json | text (ra stdout)
      --no-open            Không tự mở browser
      --hidden             Bao gồm file/thư mục ẩn
      --no-gitignore       Bỏ qua .gitignore khi duyệt cây thư mục
      --max-file-size <S>  Bỏ qua file lớn hơn S (vd 5MB, 500KB, 1048576)
      --top <N>            Số dòng trong các bảng top (mặc định: 20)
  -h, --help               Hiện trợ giúp
  -V, --version            Hiện phiên bản
```

## Đề xuất tính năng "static" cho các bản sau

Đã làm ở 0.1.0: các mục ở trên.

Chưa làm — hợp lý để thêm vì đều suy ra tĩnh từ source (không cần chạy code):

| Tính năng | Ý tưởng | Ghi chú |
|---|---|---|
| Đếm hàm / độ dài hàm | Regex theo ngôn ngữ (`fn`, `func`, `def`, …), histogram độ dài hàm | Ước lượng, rẻ; rủi ro false-positive trong string/comment |
| Tỷ lệ test/code | Nhận diện file test theo tên/thư mục (`test_*`, `*_test.*`, `tests/`) rồi tính LOC test vs prod theo ngôn ngữ | Heuristic theo convention từng hệ sinh thái |
| Quét secrets | Mẫu regex cho API key / private key / mật khẩu hard-code | Chỉ là tín hiệu, không thay thế secret scanner chuyên dụng |
| Thống kê git | Số commit, contributors, churn theo file/thư mục qua `git log` | Phong phú nhất nhưng phụ thuộc repo git; nên làm optional |
| Clone detection nhẹ | Hash từng khối N dòng (shingle) thay vì cả file | Phát hiện copy-paste từng đoạn, không chỉ trùng nguyên file |
| Dependency inventory | Đọc `Cargo.toml`, `package.json`, `requirements.txt`, `go.mod`… liệt kê deps + số lượng | Mỗi hệ một bộ parse tối thiểu |
| Import/coupling | Đếm import theo module nội bộ, vẽ cặp phụ thuộc mạnh nhất | Cần hiểu quy tắc import từng ngôn ngữ |
| Encoding & EOL | File lẫn CRLF/LF, file không UTF-8, mixed tabs/spaces | Thống kê rẻ từ bytes thô |

## Giới hạn đã biết

- Đếm comment là heuristic theo dòng (tiền tố comment của từng ngôn ngữ), không phân tích string literal: một chuỗi chứa `//` có thể bị đếm lệch. Đủ dùng cho thống kê tổng quan, không dùng để kết luận chính xác từng file.
- File > 5 MB mặc định bị bỏ qua (đổi bằng `--max-file-size`).
- Symlink không được đi theo.

## Phát triển

```bash
cargo test   # unit tests (đếm dòng, comment, format) + integration test CLI
```

Cấu trúc: `src/main.rs` (CLI + mở browser), `src/scan.rs` (duyệt cây + tổng hợp), `src/lang.rs` (nhận diện ngôn ngữ), `src/html.rs` (report HTML), `src/plain.rs` (text/JSON), `src/format.rs` (size/ngày tháng/escape).
