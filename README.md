# codebase-stats

CLI Rust thống kê tĩnh codebase: LOC theo ngôn ngữ, tín hiệu sức khỏe code, và report HTML tự mở trên trình duyệt. Không cần server — một file HTML tự chứa (inline CSS/JS tối thiểu cho tab và chuyển theme, không asset ngoài) theo phong cách Databricks: sidebar dạng tab, theme sáng/tối/system, biểu đồ theo hue riêng từng ngôn ngữ.

## Cài đặt / chạy

```bash
cargo build --release
./target/release/codebase-stats .            # HTML -> ./codebase-stats.html, tự mở browser
./target/release/codebase-stats path/to/repo --format text
./target/release/codebase-stats path/to/repo --format json -o stats.json
./target/release/codebase-stats repoA repoB --format text   # quét nhiều repo/folder cùng lúc
./target/release/codebase-stats --github owner/repo --github-user someuser --github-limit 5
```

## Tính năng

- **Theo ngôn ngữ**: số file, code / comment / blank / total lines, bytes, share — nhận diện theo extension + tên file đặc biệt (`Dockerfile`, `Makefile`, `CMakeLists.txt`, …), tách comment theo cú pháp từng ngôn ngữ (line + block).
- **Theo thư mục gốc + extension**: gom nhóm top-level directory và đuôi file phổ biến.
- **Phân phối**: bucket theo dung lượng file và số dòng/file.
- **Top files**: lớn nhất theo bytes, dài nhất theo code lines.
- **Markers**: tổng hợp `TODO` / `FIXME` / `HACK` / `XXX` (không phân biệt hoa thường) và file chứa nhiều nhất.
- **Health signals**: file rỗng, file ≥ 1000 code lines, thiếu trailing newline, tổng số dòng > 120 ký tự.
- **Duplicate files**: nhóm file giống hệt từng byte (hash + size), tính bytes lãng phí.
- **Thời gian**: file sửa gần nhất / cũ nhất (UTC).
- **Test vs production (0.2.0)**: tỷ lệ test code toàn repo và theo ngôn ngữ; file test nhận diện theo thư mục (`tests/`, `__tests__/`, ...) và tên (`test_*`, `*_test.*`, `*.test.*`, `*.spec.*`).
- **Functions (0.2.0)**: đếm hàm, độ dài hàm (trung bình/trung vị/tối đa, histogram, hàm dài nhất) bằng heuristic theo từ khóa từng ngôn ngữ (kèm arrow-function và khai báo kiểu C).
- **EOL/indent hygiene (0.2.0)**: file CRLF/LF/lẫn EOL, file indent bằng tab hay space; file không phải UTF-8 được đếm riêng khỏi binary.
- **Dependencies (0.2.0)**: inventory từ `Cargo.toml`, `package.json`, `go.mod`, `requirements.txt`, `pyproject.toml` — tách theo hệ sinh thái và loại dependency, không ghi phiên bản.
- **Git history (0.3.0)**: qua `git log --numstat` — commits, contributors, hoạt động 30/90 ngày, churn theo file và hotspots (churn × kích thước); tắt bằng `--no-git`, giới hạn bằng `--git-since <DATE>`.
- **Clone blocks (0.3.0)**: cặp file trùng khối theo shingle 5 dòng đã chuẩn hoá (bỏ blank/comment, gộp khoảng trắng), báo cáo số block chung và containment.
- **Imports & coupling (0.4.0)**: trích xuất cạnh import cho Rust, Python, JavaScript, TypeScript, Go, Java, C#, C, C++ (xem bảng hỗ trợ bên dưới), resolve về file nội bộ; báo cáo fan-in/fan-out từng file, cặp coupled mạnh nhất, external phổ biến và vòng phụ thuộc (cycles).
- **Hoạt động theo ngày (0.5.0)**: từ `git log --numstat` gom theo ngày UTC — commits, dòng thêm/xoá, net, churn, file chạm tới, tác giả, và dòng thêm trong file mới (commit đầu chạm file); xem tab History (biểu đồ + bảng) hoặc `git.daily` trong JSON.
- **Coupling theo package (0.5.0)**: package = thư mục manifest gần nhất (`Cargo.toml`/`package.json`/`go.mod`/`pyproject.toml`), không có thì thư mục top-level; cạnh nội bộ tách intra-package vs inter-package, kèm Ca/Ce/instability từng package, cặp package mạnh nhất, hai chiều và cycles ở mức package.
- **Đối chiếu khai báo vs import (0.5.0)**: với cargo/npm/pip/go, dependency đã khai báo mà không import nào khớp được báo là unused, import ngoài chưa khai báo báo là missing (heuristic — macro/build script/types/CLI/qualified path vẫn có thể dùng dep mà không có `use` trực tiếp; import của chính package trong cây được bỏ qua).
- **Diff vs baseline (0.6.0)**: `--diff <baseline.json>` so lần quét hiện tại với một JSON report đã sinh trước đó — delta của tổng số (files/lines/code/blank/comment/bytes), markers từng loại, clone pairs, file/package cycles, file/hàm dài nhất, code theo ngôn ngữ và churn của hotspots. Hiển thị ở Overview + tab Languages (HTML), cuối text report, `diff` trong JSON và mục riêng trong Markdown. Nên sinh baseline và lần chạy hiện tại với cùng `--top` vì clones/hotspots trong JSON bị giới hạn theo `--top`.
- **Fail-on gates (0.6.0)**: `--fail-on <RULE>` (lặp lại được) — rule số dạng `<metric><op><số>` với metric `files|lines|code|blank|comment|bytes|markers|clones|cycles|package_cycles|max_file_code|max_function_len` và op `>|>=|<|<=|==|!=` (vd `cycles>0`, `markers>100`, `max_file_code>1000`), hoặc rule đặc biệt không tham số `markers_increased|code_increased|code_decreased|cycles_increased|clones_increased` (cần baseline). Rule kích hoạt → in `fail-on: ...` ra stderr và exit code 1 (report vẫn được ghi); rule/số sai hoặc rule đặc biệt thiếu baseline → exit 2.
- **Markdown summary (0.6.0)**: `--format md` xuất bản tóm tắt Markdown (bảng totals/languages, tests/functions, hotspots, coupling, cross-check, diff khi có) để dán vào PR comment.
- **Config file (0.6.0)**: `.codebase-stats.toml` ở thư mục được quét (hoặc `--config <FILE>`) với các khóa `exclude`, `exclude_languages`, `format`, `top`, `max_file_size`, `hidden`, `no_gitignore`, `no_open`, `no_git`, `git_since`, `fail_on`, và `baseline` trong mục `[diff]` (đường dẫn tương đối tính từ thư mục chứa config). CLI ghi đè config (flag boolean trên CLI chỉ bật thêm, không tắt được bằng config). Cũng có `--exclude <PATTERN>` lặp lại trên CLI: tên trần khớp mọi component đường dẫn, `a/b` là prefix, `*` là wildcard.
- **Complexity/doc/public theo hàm (0.7.0)**: độ phức tạp ước lượng xấp xỉ cyclomatic = 1 + token rẽ nhánh (`if/for/while/case/catch`, `&&`, `||`, match arms, `?`) trên các dòng code trong span hàm (không bóc string — heuristic, xem histogram và danh sách hàm phức tạp nhất ở tab Functions), tỷ lệ hàm có comment/doc ngay phía trên, và số hàm public/exported theo file.
- **Clone type-2 (0.7.0)**: ngoài clone chính xác, chuẩn hoá định danh/literal/số thành placeholder (`ID`/`STR`/`NUM`, giữ keyword) rồi mới shingle — bắt được copy-paste đã đổi tên biến. Chỉ liệt kê cặp type-2 chưa được tìm thấy ở dạng chính xác.
- **Test gaps (0.7.0)**: file production chưa có file test ghép cặp theo tên module lõi + đường dẫn cha (bỏ segment `src`/`tests` đầu, hiểu layout mirror `tests/unit/...`; entrypoint `main`/`index`/`mod`/`lib` được miễn), và file test không chứa dòng `assert`/`expect(` nào.
- **Tuổi TODO & ownership (0.7.0)**: `git blame` riêng cho các file có marker — marker cũ nhất kèm tuổi (ngày) và tác giả cuối chạm dòng; ownership/bus factor theo thư mục top-level từ số commit của từng tác giả trên từng file (bus factor 50% = số tác giả lớn nhất cần để phủ 50% commits).
- **License headers (0.7.0)**: đếm file có copyright/license/SPDX trong các dòng không trống đầu tiên, ở tab Hygiene.
- **Quét song song + thư mục rỗng (0.8.0)**: cây từ 32 file được xử lý bằng thread pool thuần `std` (chunk theo số CPU), kết quả sort lại như cũ nên output không đổi; thư mục không chứa file nào bên dưới được liệt kê ở mọi định dạng (`empty_dirs` trong JSON).
- **Nhiều repo/folder cùng lúc (0.9.0)**: truyền nhiều PATH — mỗi repo vẫn có đầy đủ phân tích như quét đơn (tab riêng trong HTML kèm tab tổng quan gộp totals/languages/treemap, mục riêng trong text/Markdown, `repos[].stats` trong JSON, cột `repo` trong CSV, URI tiền tố `<label>/` trong SARIF). Một nguồn lỗi không chặn các nguồn còn lại (mục `failures`); `--fail-on` đánh giá trên từng repo. `--diff` baseline đơn chưa hỗ trợ ở chế độ nhiều repo.
- **Nguồn GitHub (0.9.0)**: `--github owner/repo` (hoặc URL/`git@host:owner/repo`, lặp lại được) clone `--depth 1` bằng `git` CLI vào `.tmp/codebase-stats-clones/` rồi quét và dọn sau khi xong (giữ lại bằng `--keep-clones`, đổi bằng `--clone-dir`); `--github-user <user>` quét mọi repo của user (lọc `--skip-forks`/`--skip-archived`/`--github-limit`), `--list-repos` chỉ liệt kê rồi thoát. Liệt kê qua `gh` CLI khi có, fallback `curl` gọi GitHub API (token từ `GITHUB_TOKEN`) — không thêm HTTP dependency; repo private dùng credential `gh`/`git` sẵn có.
- **CSV & SARIF (0.8.0)**: `--format csv` xuất một dòng mỗi file (kèm cờ hygiene) cho spreadsheet/script; `--format sarif` xuất SARIF 2.1.0 (rules: từng loại marker, file rỗng/quá lớn, hàm dài/phức tạp nhất, import cycles) để GitHub code scanning hiển thị ngay trong PR.
- **Treemap + lọc/sắp xếp bảng HTML (0.8.0)**: tab Structure có treemap 240 file lớn nhất (nhóm theo thư mục top-level, màu hue theo ngôn ngữ); ô "Filter tables" ở đầu trang lọc mọi bảng theo text, click tiêu đề cột để sắp xếp.
- **Hygiene mở rộng (0.8.0)**: file generated (header đầu file), minified-looking (dòng dài + trung bình dài), file có UTF-8 BOM, thư mục rỗng và đường dẫn chỉ khác hoa/thường (va chạm trên filesystem không phân biệt case) — ở tab Hygiene và mọi định dạng text/JSON/Markdown.
- **HTML dạng tab (0.2.0)**: Overview / Languages / Structure / History / Functions & tests / Hygiene / Dependencies / Files trong một file, chuyển theme System/Light/Dark ngay trên trang.
- Tôn trọng `.gitignore` (và `.git/info/exclude`, global gitignore), bỏ qua file binary (chứa NUL / không phải UTF-8) và file quá lớn. File report tự ghi không bao giờ được tính lại vào chính nó.

### Ngôn ngữ hỗ trợ trích xuất import (0.4.0)

| Ngôn ngữ | Cú pháp được trích xuất | Resolve về file nội bộ |
|---|---|---|
| Rust | `use ...;`, `pub use ...;`, `mod name;`, `extern crate name;` | `crate::`, `self::`, `super::` và khai báo `mod` (thử rút ngắn dần các đoạn cuối của đường dẫn, vì `use` thường chỉ tên item) |
| Python | `import a.b`, `from a.b import ...`, import tương đối `from . import ...` | module → `a/b.py` hoặc `a/b/__init__.py` |
| JavaScript / TypeScript | `import ... from`, `export ... from`, `require()`, `import()` động | đường dẫn tương đối `./`, `../` (thử các đuôi file và `index`), alias `@/`; specifier trần (vd `react`) là external |
| Go | `import "path"` và block `import (...)` | khớp thư mục theo hậu tố đường dẫn import |
| Java | `import a.b.C;` kể cả `import static ...` | hậu tố `a/b/C.java` |
| C# | `using A.B;`, `using Alias = A.B;` | khớp tên file `.cs` theo đoạn cuối của namespace |
| C / C++ | `#include "..."` (chỉ dạng ngoặc kép) | đường dẫn tương đối theo thư mục file chứa `#include`, rồi hậu tố đường dẫn |

Ngôn ngữ khác (Ruby, PHP, Shell, Haskell, ...): **không** trích xuất import — các file đó vẫn được thống kê LOC bình thường nhưng không có cạnh trong đồ thị coupling. `#include <...>` của C/C++ (header hệ thống) cũng không được tính. Import không resolve được file nào trong cây quét được tính là external.

### CLI

```text
codebase-stats [PATH]... [OPTIONS]
  -o, --output <FILE>      File report (mặc định: codebase-stats.html / .json / .md / .csv / .sarif)
      --format <FMT>       html (mặc định) | json | text (ra stdout) | md | csv | sarif
      --no-open            Không tự mở browser
      --hidden             Bao gồm file/thư mục ẩn
      --no-gitignore       Bỏ qua .gitignore khi duyệt cây thư mục
      --max-file-size <S>  Bỏ qua file lớn hơn S (vd 5MB, 500KB, 1048576)
      --top <N>            Số dòng trong các bảng top (mặc định: 20)
      --config <FILE>      File cấu hình (mặc định: <PATH>/.codebase-stats.toml nếu có)
      --diff <BASELINE>    So với JSON report trước đó và hiển thị delta
      --fail-on <RULE>     Thoát 1 khi rule kích hoạt (vd cycles>0; lặp lại được)
      --exclude <PATTERN>  Loại trừ đường dẫn theo mẫu (lặp lại được)
      --github <SPEC>      Quét thêm repo GitHub (owner/repo, URL, git@...) — lặp lại được
      --github-user <USER> Quét mọi repo của user GitHub này
      --skip-forks         Bỏ qua fork (chỉ dùng với --github-user)
      --skip-archived      Bỏ qua repo archived (chỉ dùng với --github-user)
      --github-limit <N>   Quét tối đa N repo của user (chỉ dùng với --github-user)
      --list-repos         Chỉ liệt kê repo của user rồi thoát (cần --github-user)
      --clone-dir <DIR>    Thư mục chứa bản clone tạm (mặc định: .tmp/codebase-stats-clones)
      --keep-clones        Giữ lại bản clone sau khi quét
  -h, --help               Hiện trợ giúp
  -V, --version            Hiện phiên bản
```

## Hướng tiếp theo

Đã làm ở 0.9.0: quét nhiều repo/folder cùng lúc, nguồn GitHub (`--github`/`--github-user`). Các mục 0.8.0 trở xuống cũng đã xong.

Chưa làm — hợp lý để thêm vì đều suy ra tĩnh từ source (không cần chạy code):

| Tính năng | Ý tưởng | Ghi chú |
|---|---|---|
| Quét secrets | Mẫu cho API key / private key hard-code | Chỉ là tín hiệu yếu, không thay thế secret scanner chuyên dụng |

## Giới hạn đã biết

- Đếm hàm (span từ điểm bắt đầu hàm này tới trước điểm bắt đầu hàm kế tiếp) và phân loại test file đều là heuristic theo convention: tên hàm trong string/comment có thể bị đếm thừa, file đặt tên lệch convention có thể bị xếp sai nhóm.
- Đếm comment là heuristic theo dòng (tiền tố comment của từng ngôn ngữ), không phân tích string literal: một chuỗi chứa `//` có thể bị đếm lệch. Đủ dùng cho thống kê tổng quan, không dùng để kết luận chính xác từng file.
- File > 5 MB mặc định bị bỏ qua (đổi bằng `--max-file-size`).
- Symlink không được đi theo.

## Phát triển

```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo test --workspace   # unit (tests/unit/ mirror src/) + e2e CLI trên fixture tree
python <tester-skill-dir>/check_repo.py all --root .
```

Cấu trúc thư mục, quy tắc code/test/git và lệnh kiểm tra chuẩn: xem `AGENTS.md`. Tóm tắt: `src/lib.rs` + `src/main.rs` mỏng; `collect.rs` thu thập nguồn, `analysis/` phân tích theo năng lực (lines, manifest, imports, packages, git, clones, aggregate), `report/` xuất text/JSON/HTML.
