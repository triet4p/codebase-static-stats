# code-stats — tài liệu sử dụng đầy đủ

CLI thống kê tĩnh codebase: LOC theo ngôn ngữ, tín hiệu sức khỏe code, import coupling, clone detection, git history/hotspots và health signals. Mọi con số đều suy ra tĩnh từ source (không chạy code trong repo được quét), trừ lịch sử git đọc qua `git log`/`git blame` khi thư mục là git repo.

Bản cơ bản và cài đặt nhanh nằm ở [README](../README.md) mục Quickstart. Tài liệu này là tham chiếu đầy đủ về cách chạy.

## Cài đặt

Windows: tải `code-stats-setup.exe` từ trang Releases và chạy. Setup sẽ

- cài file chạy thật `code-stats.exe` vào `%LOCALAPPDATA%\Programs\code-stats`,
- thêm thư mục đó vào PATH của user hiện tại (mở terminal mới để nhận PATH mới).

Chạy lại setup để cập nhật bản mới hơn (ghi đè file cũ; hãy đóng mọi tiến trình `code-stats` đang chạy trước). Tuỳ chọn:

- `--dir <DIR>` — đổi thư mục cài đặt.
- `--no-path` — chỉ cài file, không đụng PATH.

Từ source: `cargo build --release`, binary nằm ở `target/release/code-stats.exe` (Windows) hoặc `target/release/code-stats`.

## Cách chạy cơ bản

```text
code-stats [PATH]... [OPTIONS]
```

- Không truyền PATH: quét thư mục hiện tại.
- Một PATH: quét một repo/folder, xuất report đơn (định dạng mặc định HTML, tự mở browser).
- Nhiều PATH: quét nhiều repo/folder trong một lần chạy (xem mục Nhiều repo bên dưới).
- `--github`/`--github-user`: nhập thêm nguồn GitHub (xem mục Nguồn GitHub).

`code-stats --help` hiện tóm tắt option trên terminal; `code-stats --version` hiện phiên bản.

## Định dạng xuất (`--format`, `-o`)

| Định dạng | Giá trị `--format` | Mặc định ghi ra | Ghi chú |
|---|---|---|---|
| HTML | `html` (mặc định) | `code-stats.html` | Một file tự chứa, tab theo chuyên mục, theme Sáng/Tối/Hệ thống ngay trên trang; tự mở browser trừ khi `--no-open` |
| Text | `text` | stdout | Đọc nhanh trên terminal, phân trang được bằng pipe |
| JSON | `json` | `code-stats.json` | Đầy đủ nhất cho script; dùng làm baseline cho `--diff` |
| Markdown | `md` | `code-stats.md` | Bảng tóm tắt để dán vào PR comment |
| CSV | `csv` | `code-stats.csv` | Một dòng mỗi file, nạp spreadsheet/script |
| SARIF | `sarif` | `code-stats.sarif` | SARIF 2.1.0 cho GitHub code scanning (markers, file rỗng/quá lớn, hàm dài/phức tạp, import cycles) |

`-o, --output <FILE>` đổi đường dẫn xuất. Với `text`, `-o` ghi report vào file thay vì stdout. File report tự ghi không bao giờ bị tính vào chính lần quét đó.

## Option quét

| Option | Ý nghĩa |
|---|---|
| `--no-open` | Không tự mở browser với HTML |
| `--hidden` | Bao gồm file/thư mục ẩn (mặc định bỏ qua) |
| `--no-gitignore` | Bỏ qua `.gitignore` khi duyệt cây (mặc định tôn trọng `.gitignore`, `.git/info/exclude` và global gitignore) |
| `--max-file-size <S>` | Bỏ qua file lớn hơn S, ví dụ `5MB`, `500KB`, `1048576` (mặc định 5 MB) |
| `--top <N>` | Số dòng trong các bảng top (mặc định 20) |
| `--no-git` | Tắt phân tích git history (hotspots, contributors, daily, blame) |
| `--git-since <DATE>` | Chỉ đếm git history từ DATE (định dạng ngày của git, ví dụ `2026-01-01`) |

File binary (chứa NUL hoặc không phải UTF-8 hợp lệ) và file quá lớn được bỏ qua và đếm riêng trong footer/JSON. Symlink không được đi theo.

## Loại trừ file/thư mục

- `--exclude <PATTERN>` (lặp lại được): tên trần khớp mọi component đường dẫn, `a/b` là prefix đường dẫn, `*` là wildcard. Ví dụ `--exclude vendor --exclude "src/generated/*"`.
- Config file cũng có khóa `exclude` và `exclude_languages` (xem mục Config).

## Config file

Đặt `.code-stats.toml` ở thư mục được quét đầu tiên (tên cũ `.codebase-stats.toml` vẫn được nhận khi tên mới không tồn tại), hoặc chỉ định bằng `--config <FILE>`. Parser là subset TOML viết tay, không thêm dependency.

```toml
exclude = ["vendor", "generated"]
exclude_languages = ["JSON"]
format = "text"
top = 10
max_file_size = "2MB"
hidden = false
no_gitignore = false
no_git = false
no_open = true
git_since = "2026-01-01"
fail_on = ["cycles>0"]

[diff]
baseline = "baseline.json"
```

CLI ghi đè config; flag boolean trên CLI chỉ bật thêm chứ không tắt được bằng config. Đường dẫn `baseline` tương đối tính từ thư mục chứa config file.

## Diff với baseline và fail-on gates

- `--diff <baseline.json>`: so lần quét hiện tại với một JSON report đã sinh trước đó — delta của tổng số (files/lines/code/comment/blank/bytes), markers từng loại, clone pairs, file/package cycles, file/hàm dài nhất, code theo ngôn ngữ và churn của hotspots. Hiển thị ở Overview + tab Languages (HTML), cuối text report, trường `diff` trong JSON và mục riêng trong Markdown. Nên sinh baseline và lần chạy hiện tại với cùng `--top` vì một số danh sách bị giới hạn theo `--top`. Chưa hỗ trợ `--diff` khi quét nhiều repo (báo lỗi thoát 2).
- `--fail-on <RULE>` (lặp lại được): rule ngưỡng dạng `<metric><op><số>` với metric `files|lines|code|blank|comment|bytes|markers|clones|cycles|package_cycles|max_file_code|max_function_len` và op `>|>=|<|<=|==|!=` (ví dụ `cycles>0`, `markers>100`, `max_file_code>1000`), hoặc rule không tham số `markers_increased`, `code_increased`, `code_decreased`, `cycles_increased`, `clones_increased` (cần baseline). Rule kích hoạt thì report vẫn được ghi, in `fail-on: ...` ra stderr và thoát 1; rule không hợp lệ hoặc rule tăng/giảm thiếu baseline thoát 2. Ở chế độ nhiều repo, fail-on đánh giá trên từng repo (stderr ghi `[label]`).

## Nhiều repo/folder

```text
code-stats repoA repoB repoC --format json -o stats.json
```

Mỗi repo vẫn giữ đầy đủ phân tích như khi quét đơn (tab riêng trong HTML kèm tab tổng quan gộp, mục riêng trong text/Markdown, `repos[].stats` trong JSON, cột `repo` trong CSV, URI tiền tố `<label>/` trong SARIF). Phần gộp chỉ gồm totals, ngôn ngữ theo tổng và treemap theo repo. Nhãn repo suy từ tên thư mục cuối (hoặc `owner/repo` với GitHub) và được khử trùng bằng hậu tố `(2)`, `(3)` khi trùng.

Một nguồn lỗi (ví dụ clone fail) không chặn các nguồn còn lại: lỗi nằm trong mục `failures` của mọi định dạng, report vẫn xuất khi còn ít nhất một repo quét thành công; tất cả đều fail thì thoát 1.

## Nguồn GitHub

```text
code-stats --github owner/repo
code-stats --github https://github.com/owner/repo.git --github git@github.com:owner/repo
code-stats --github-user <user>                  # quét mọi repo của user
code-stats --github-user <user> --skip-forks --skip-archived --github-limit 5
code-stats --github-user <user> --list-repos     # chỉ liệt kê, không quét
```

- `--github <SPEC>` (lặp lại được): `owner/repo`, URL git https/ssh, dạng `git@host:owner/repo`, hoặc bất kỳ URL/đường dẫn nào `git clone` nhận được.
- Repo được clone nông (`--depth 1`, một nhánh) bằng `git` CLI vào thư mục scratch `.tmp/codebase-stats-clones/` tính từ thư mục hiện tại, quét xong tự dọn. Đổi thư mục bằng `--clone-dir <DIR>`; giữ lại bản clone bằng `--keep-clones`.
- `--github-user <user>`: liệt kê mọi repo của user rồi clone+quét. Liệt kê qua `gh` CLI khi có, fallback `curl` gọi GitHub API (đọc token từ biến môi trường `GITHUB_TOKEN` nếu có; không token thì bị rate-limit 60 req/giờ). `--list-repos` chỉ in danh sách `owner/repo` rồi thoát 0.
- Repo private: dùng credential `gh`/`git` đã cấu hình sẵn trên máy (credential helper, SSH key). Nếu thư mục quét local là `.` thì thư mục clone tạm tự động bị loại khỏi lần quét.

## Giới hạn đã biết

- Đếm hàm (span từ điểm bắt đầu hàm này tới trước điểm bắt đầu hàm kế tiếp), độ phức tạp ước lượng, và phân loại test file đều là heuristic theo convention: tên hàm trong string/comment có thể bị đếm thừa, file đặt tên lệch convention có thể bị xếp sai nhóm.
- Đếm comment là heuristic theo dòng (tiền tố comment của từng ngôn ngữ), không phân tích string literal: một chuỗi chứa `//` có thể bị lệch.
- Clone detection, import resolve và test-gaps là heuristic tĩnh; kết quả ở mức tín hiệu để xem xét tiếp, không phải kết luận tuyệt đối.
- File lớn hơn 5 MB mặc định bị bỏ qua (đổi bằng `--max-file-size`).
