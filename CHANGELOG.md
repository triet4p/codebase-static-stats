# Changelog

Mọi thay đổi đáng chú ý của project được ghi vào đây, theo [Keep a Changelog](https://keepachangelog.com/en/1.1.0/) và [Semantic Versioning](https://semver.org/).

## [1.0.0] - 2026-12-09

### Changed

- Đổi tên CLI từ `codebase-stats` thành `code-stats`: tên binary, tên file report mặc định (`code-stats.html` / `.json` / `.md` / `.csv` / `.sarif`), brand trong HTML/text/Markdown/SARIF và thư mục clone tạm (`.tmp/code-stats-clones/`). Crate thư viện trong Cargo vẫn giữ tên nội bộ cũ, chỉ tên binary đổi.
- Config đổi tên chính thành `.code-stats.toml`; tên cũ `.codebase-stats.toml` vẫn được nhận khi tên mới không tồn tại.
- README cấu trúc lại: Quickstart (cài đặt + lệnh cơ bản) ở đầu trang; tham chiếu đầy đủ mọi option chuyển sang `docs/usage.md`.

### Added

- Installer một file cho bản release Windows: `code-stats-setup.exe` nhúng sẵn binary `code-stats`, khi chạy sẽ cài vào `%LOCALAPPDATA%\Programs\code-stats` và thêm thư mục đó vào PATH của user hiện tại (qua PowerShell `[Environment]::SetEnvironmentVariable`, có broadcast thay đổi môi trường); tuỳ chọn `--dir <DIR>` và `--no-path`. Từ bản này, GitHub Release chỉ đính kèm asset setup này thay cho binary trần.

## [0.9.0] - 2026-12-09

### Added

- Quét nhiều repo/folder trong một lần chạy: nhiều PATH trên CLI (`codebase-stats repoA repoB`). Mỗi repo giữ nguyên phân tích của quét đơn (coupling, clones, git, dependencies tính trong từng repo); phần gộp gồm totals/languages/treemap và danh sách repo. Mọi định dạng đều có biến thể nhiều repo: text (tổng gộp + mục từng repo), JSON (`repos[].label/source/stats`, `totals`, `failures`), Markdown (bảng repo + mục từng repo), CSV (cột `repo`), SARIF (URI tiền tố `<label>/`), HTML (tab tổng quan gộp + nhóm tab theo từng repo).
- Nguồn GitHub: `--github <spec>` (lặp lại được) nhận `owner/repo`, URL https/ssh hoặc `git@host:owner/repo`, clone `--depth 1` bằng `git` CLI vào thư mục scratch (`.tmp/codebase-stats-clones/`, đổi bằng `--clone-dir`), quét xong thì dọn trừ khi `--keep-clones`. `--github-user <user>` liệt kê và quét mọi repo của một user (lọc `--skip-forks`, `--skip-archived`, giới hạn `--github-limit`); `--list-repos` chỉ in danh sách rồi thoát. Liệt kê dùng `gh` khi có, fallback `curl` gọi GitHub API (token từ `GITHUB_TOKEN`) — không thêm HTTP/TLS dependency nào.
- Một nguồn lỗi (clone fail) không chặn các nguồn còn lại: failures được liệt kê trong mọi định dạng, report vẫn xuất khi còn ít nhất một repo quét thành công; tất cả đều fail thì thoát 1. `--fail-on` đánh giá trên từng repo (stderr ghi `[label]`).

### Changed

- `--diff` một baseline đơn chưa hỗ trợ khi quét nhiều repo — báo lỗi thoát 2 thay vì âm thầm so sai repo.
- `html::sections_for` tách việc dựng 8 tab chuẩn khỏi vỏ trang để vỏ nhiều repo tái dùng; `sarif::sarif_parts` thêm tiền tố URI theo repo.

## [0.8.0] - 2026-12-09

### Added

- Quét song song: xử lý file bằng thread pool (`std::thread::scope`, chunk theo số CPU) khi cây quét có từ 32 file; kết quả giữ nguyên thứ tự đã sort nên output không đổi. Thêm danh sách thư mục rỗng (không chứa file nào bên dưới) vào `ScanReport`, hiển thị ở mọi định dạng.
- Định dạng `--format csv`: một dòng mỗi file (path, ngôn ngữ, bytes/lines/code/comment/blank, markers, is_test, cờ hygiene, số hàm, dòng dài, modified) để nạp spreadsheet/script; trường chứa `,`/`"`/xuống dòng được trích quote theo RFC 4180.
- Định dạng `--format sarif`: SARIF 2.1.0 cho GitHub code scanning — rules cho marker (theo từng loại TODO/FIXME/...), file rỗng/quá lớn, hàm dài/phức tạp (top N) và import cycles (mỗi SCC một result).
- HTML: treemap kích thước ở tab Structure (240 file lớn nhất theo bytes, nhóm theo thư mục top-level, màu theo hue ngôn ngữ, hover xem path + bytes); ô lọc "Filter tables" lọc mọi bảng theo text và click tiêu đề cột để sắp xếp tăng/giảm dần (JS thuần, không framework).
- Hygiene mở rộng: phát hiện file generated (header `@generated`/`do not edit`/`code generated` ở các dòng đầu), file minified-looking (≥3 dòng code, dòng dài nhất ≥500 và độ dài trung bình ≥200), file có UTF-8 BOM, thư mục rỗng và đường dẫn va chạm hoa/thường (chỉ khác chữ hoa/thường — xung đột trên filesystem không phân biệt hoa thường). Hiển thị ở tab Hygiene (HTML), text, JSON (`generated_files`/`minified_files`/`bom_files`/`empty_dirs`/`case_collisions`) và Markdown.

### Changed

- `FileStat` thêm `is_generated`/`is_minified`/`has_bom`; `ScanReport` thêm `empty_dirs`; `collect::scan` xử lý file qua helper thuần `process_file` chạy song song có giới hạn.
- E2E csv/sarif/hygiene/parallel tách thành `tests/scan_formats.rs` để `tests/scan_cli.rs` giữ dưới budget kích thước file.

## [0.7.0] - 2026-12-09

### Added

- Độ phức tạp ước lượng theo hàm (1 + token rẽ nhánh trên dòng code của span): trung bình/tối đa/số hàm > 10, histogram theo bucket, danh sách hàm phức tạp nhất. Kèm theo: tỷ lệ hàm có doc/comment ngay phía trên khai báo, và số hàm public/exported theo file.
- Clone type-2: chuẩn hoá định danh/literal/số thành placeholder trước khi shingle, bắt copy-paste đã đổi tên biến; report chỉ liệt kê cặp type-2 chưa tìm thấy ở dạng chính xác (HTML Hygiene, text, `clones_type2` trong JSON, Markdown).
- Test gaps: file production không có file test ghép cặp (theo tên module lõi + đường dẫn cha, hiểu layout mirror `tests/unit/...`; entrypoint được miễn) và file test không chứa dòng assert/expect nào.
- Tuổi TODO/FIXME qua `git blame` (chỉ chạy blame cho file có marker): marker cũ nhất kèm tuổi theo ngày, tác giả và ngày chạm cuối.
- Ownership/bus factor theo thư mục top-level từ commit của từng tác giả trên từng file: top author, tỷ trọng top và số tác giả cần để phủ 50% commits.
- License headers: đếm file có copyright/license/SPDX ở các dòng đầu tiên.

### Changed

- `FnSpan` thêm `complexity`/`has_doc`/`is_public`; `FileStat` thêm `clone_shingles_type2`/`asserts`/`has_license`; `GitFile` thêm số commit theo tác giả.
- Test-gaps nằm ở `languages.rs` (cạnh quy ước nhận diện test file); tab Functions & tests tách thành `html/functions.rs`; e2e quality signals tách thành `tests/scan_quality.rs` để giữ budget kích thước file.

## [0.6.0] - 2026-12-09

### Added

- `--diff <baseline.json>`: so lần quét với JSON report trước đó — delta tổng số, markers từng loại, clone pairs, file/package cycles, file và hàm dài nhất, code theo ngôn ngữ, churn hotspots. Hiển thị ở thẻ Diff vs baseline (Overview) và Code change by language (Languages) trong HTML, cuối text report, trường `diff` trong JSON, và mục Diff vs baseline trong Markdown.
- `--fail-on <RULE>` (lặp lại): rule ngưỡng trên metric hiện tại (`cycles>0`, `markers>100`, `max_file_code>1000`, ...) hoặc rule tăng/giảm cần baseline (`markers_increased`, `code_decreased`, ...). Rule kích hoạt thì report vẫn được ghi, in `fail-on: ...` ra stderr và thoát 1; rule không hợp lệ hoặc rule đặc biệt thiếu baseline thoát 2.
- Định dạng `--format md`: bản tóm tắt Markdown cho PR comment (totals, languages, tests/functions, hygiene, git hotspots, clones, coupling, cross-check, largest files, diff khi có).
- Config file `.codebase-stats.toml` (tự tìm ở thư mục quét, hoặc `--config <FILE>`): `exclude`/`exclude_languages`, mặc định `format`/`top`/`max_file_size`/`hidden`/`no_gitignore`/`no_open`/`no_git`/`git_since`, `fail_on`, và `baseline` trong `[diff]`. CLI ghi đè config; parser viết tay không thêm dependency.
- `--exclude <PATTERN>` trên CLI (lặp lại): tên trần khớp mọi component, `a/b` là prefix, `*` là wildcard.

### Changed

- `ScanOptions` nhận thêm `exclude_paths`/`exclude_languages`; các renderer nhận thêm tham số diff tùy chọn.

## [0.5.0] - 2026-12-09

### Added

- Hoạt động git theo ngày (UTC): commits, dòng thêm/xoá, net, churn, số file chạm tới, số tác giả và dòng thêm trong file mới theo ngày, từ `git log --numstat` hiện có. Tab History trong HTML (thẻ KPI, biểu đồ additions/deletions 90 ngày hoạt động gần nhất, bảng 30 ngày), mục Daily activity trong text và trường `git.daily` trong JSON.
- Coupling theo package: mỗi file thuộc package theo thư mục manifest gần nhất (`Cargo.toml`, `package.json`, `go.mod`, `pyproject.toml`) hoặc thư mục top-level; cạnh import nội bộ tách intra-package/inter-package kèm inter-ratio, bảng Ca/Ce/instability từng package, cặp package mạnh nhất, cặp hai chiều, ma trận package và vòng phụ thuộc ở mức package.
- Đối chiếu dependency khai báo vs đã import cho cargo/npm/pip/go: dependency khai báo không có import khớp báo unused, import ngoài chưa khai báo báo missing; import của chính các package trong cây được bỏ qua. Hiển thị ở tab Dependencies, mục text Dependencies và `dependency_crosscheck` trong JSON.

### Changed

- Module package coupling tách riêng thành `analysis/packages.rs`; tab History (`history.rs`) và Dependencies (`dependencies.rs`) tách khỏi `sections.rs` để giữ ngân sách kích thước file.

## [0.4.0] - 2026-12-09

### Added

- Import/coupling graph: trích xuất cạnh import cho Rust, Python, JavaScript, TypeScript, Go, Java, C#, C và C++ (chỉ `#include "..."`), resolve về file nội bộ trong cây quét, và tính là external khi không resolve được.
- Số liệu coupling: cạnh nội bộ/external, external phổ biến nhất, fan-in/fan-out theo file, cặp file coupled mạnh nhất, và vòng phụ thuộc (cycles) phát hiện bằng thành phần liên thông mạnh.
- Mục Imports & coupling trong report text, khối `imports` trong JSON, card Import coupling ở tab Structure của HTML (cycles hiển thị dạng cảnh báo) và card Import statements ở Overview.

### Changed

- Tổ chức lại `src/` theo năng lực nghiệp vụ trong một crate duy nhất: `collect` (thu thập nguồn), `analysis/` (`lines`, `manifest`, `imports`, `git`, `clones`, `aggregate`), `report/` (xuất kết quả); module test mirror theo `tests/unit/analysis/`.

## [0.3.0] - 2026-12-09

### Added

- Lịch sử git: đếm commit, contributors, hoạt động 30/90 ngày và churn theo file qua `git log --numstat` (tự động khi quét trong git repo; `--no-git` để tắt, `--git-since <DATE>` giới hạn khoảng thời gian theo định dạng ngày của git).
- Hotspots: xếp hạng file theo churn × kích thước, kèm số commit, số dòng code hiện tại và thời điểm commit gần nhất.
- Clone detection theo khối: chuẩn hoá dòng (bỏ blank/comment, gộp khoảng trắng), hash shingle 5 dòng, báo cáo cặp file trùng lặp theo số block chung và containment (ngưỡng tối thiểu 2 block, 10%).
- Mục Git history/Clone blocks trong report text, khối `git`/`clones` trong JSON, và card Git hotspots/Clone pairs ở tab Hygiene của HTML kèm card Git commits ở Overview.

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
