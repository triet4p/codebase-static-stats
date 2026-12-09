# code-stats — project rules

CLI Rust thống kê tĩnh codebase: LOC theo ngôn ngữ, tín hiệu cấu trúc/sức khỏe, dependency inventory; xuất report HTML (tự mở browser), text và JSON.

## Directory structure

```text
Cargo.toml                 # manifest crate: lib `codebase_stats` + bin `code-stats` (tên bin rút gọn cho người dùng; không đổi tên lib để tránh churn toàn bộ test)
src/
  lib.rs                   # khai báo module công khai; không chứa logic
  main.rs                  # entry point mỏng: gọi cli::run(), map ExitCode
  cli.rs                   # adapter CLI: parse args (nhiều PATH + --github/--github-user), usage, config/diff/fail-on wiring, mở browser theo OS
  config.rs                # parse .code-stats.toml (fallback tên cũ .codebase-stats.toml; subset tay, không thêm TOML dependency)
  collect.rs               # thu thập nguồn: duyệt cây (ignore crate), xử lý file song song (std threads), FileStat/ScanReport (+RepoScan/MultiReport nhiều repo), empty_dirs, exclude từ config/CLI
  languages.rs             # LangDef, bảng ngôn ngữ (extension, comment, fn keyword), phân loại test file
  format.rs                # human_bytes/num/fmt_time, escape HTML/JSON, pct (dùng chung)
  github.rs                # nguồn GitHub: parse spec (owner/repo, URL, git@), liệt kê repo của user (gh CLI → curl fallback, không thêm HTTP dependency), clone --depth 1 bằng git CLI
  analysis/                # phân tích theo năng lực nghiệp vụ
    mod.rs                 # nhóm module phân tích
    lines.rs               # đếm dòng/comment/marker/long lines, EOL/indent/BOM, generated/minified, function spans (+complexity/doc/public), asserts, license header, normalized lines + type2 (đổi tên vẫn trùng)
    manifest.rs            # dependency inventory từ Cargo.toml/package.json/go.mod/requirements.txt/pyproject.toml
    imports.rs             # import graph: trích xuất + resolve nội bộ + fan-in/out + cycles (SCC)
                           #   ngôn ngữ hỗ trợ: Rust, Python, JavaScript, TypeScript, Go, Java, C#, C, C++
    packages.rs            # package của file (manifest gần nhất/top-level), intra/inter-package coupling,
                           #   Ca/Ce/instability, package pairs/matrix/cycles
    git.rs                 # chạy `git log --numstat` + `git blame` (file có marker): churn/contributors/recent/daily, author theo file, tuổi marker
    clones.rs              # clone detection theo khối: shingle 5 dòng chuẩn hoá (type1) + type2 (identifier/literal đã thay placeholder)
    aggregate.rs           # tổng hợp: by_language/dir/extension, duplicates, buckets, git hotspots, oldest markers, ownership/bus-factor,
                           #   test-ratio, functions (+complexity/doc/public), license stats, hygiene mở rộng (generated/minified/BOM/case-collision),
                           #   eol hygiene, dependencies, unused/missing deps cross-check (test gaps ở languages)
    diff.rs                # baseline JSON (parser tay cho JSON tự sinh) + snapshot/diff + fail-on rules
  report/                  # xuất kết quả (presentation)
    mod.rs                 # điều phối render theo format
    text.rs                # report stdout
    md.rs                  # report Markdown (tóm tắt cho PR comment)
    csv.rs                 # report CSV theo từng file
    sarif.rs               # report SARIF 2.1.0 (findings cho code-scanning)
    multi.rs               # điều phối render nhiều repo (text/json/md/csv/sarif) — tái dùng renderer từng repo
    json.rs                # report JSON (tự escape, không serde)
    html/
      mod.rs               # vỏ trang: shell/sidebar tabs, filter/sort bảng bằng JS inline, assembly các section
      charts.rs            # SVG chart (donut/bar/daily flow/treemap) với hue theo ngôn ngữ
      coupling.rs          # card Import coupling cho tab Structure (file + package level)
      history.rs           # tab History: biểu đồ + bảng hoạt động git theo ngày
      dependencies.rs      # tab Dependencies: inventory + cross-check declared-vs-imported
      functions.rs         # tab Functions & tests: complexity/doc/public API/test gaps
      hygiene.rs           # card Hygiene mở rộng (generated/minified/BOM/empty dirs/case collision)
      multi.rs             # vỏ HTML nhiều repo: tab tổng quan gộp + nhóm tab theo từng repo (tái dùng sections_for của từng repo)
      sections.rs          # các tab còn lại: overview, languages, structure, hygiene, files
installer/                 # crate setup một file cho bản release (workspace riêng, detach khỏi root):
  payload/code-stats.exe   #   binary thật do release build copy vào (đã gitignore, không commit)
  src/main.rs              #   nhúng payload bằng include_bytes!, cài vào %LOCALAPPDATA%\Programs\code-stats + thêm PATH user qua PowerShell
tests/
  unit.rs                  # harness khai báo các module test mirror
  unit/
    cli.rs  format.rs  languages.rs
    analysis/              # mirror src/analysis/: lines, manifest, imports, packages, git, clones, aggregate, diff
  scan_cli.rs              # e2e: chạy binary thật trên fixture tree trong repo
  scan_formats.rs          # e2e: csv/sarif, hygiene mở rộng, parallel scan, treemap/filter
  scan_multi.rs            # e2e: quét nhiều repo local + clone từ bare repo local, partial failure, cleanup clone
  scan_quality.rs          # e2e: quality signals (complexity/type2/test-gaps/blame/ownership)
.github/workflows/ci.yml   # change-validation: fmt + clippy -D warnings + cargo test
docs/                      # tài liệu thiết kế + docs/usage.md (tham chiếu option đầy đủ; README chỉ giữ quickstart)
```

Quy tắc tổ chức:

- Một crate duy nhất (lib + bin): phạm vi hiện tại chưa cần tách workspace crates; nhóm module trong `src/` theo năng lực nghiệp vụ (thu thập `collect` → phân tích `analysis/` → xuất `report/`) thay vì dựng layer trừu tượng thừa.
- `src/lib.rs` + `src/main.rs` tách bạch: mọi logic nằm trong lib để `tests/unit/` import được; `main.rs` chỉ nối dây.
- Một concern/file; file mới phải dưới soft cap ~800 dòng (hiện tất cả ≤ ~450). Thêm tính năng mới → cân nhắc file/module mới thay vì phình file cũ.
- Không thêm dependency khi std/third-party hiện có làm được (hiện chỉ có crate `ignore`); thêm dependency phải nêu lý do trong commit body.
- Tên file/identifier không chứa phase/sprint ID; lịch sử nằm ở `CHANGELOG.md`.
- Nhiều repo là lớp bao ngoài quanh `collect::scan` từng repo (không gộp file trước khi phân tích): coupling/clones/git tính trong từng repo như cũ; phần gộp chỉ gồm totals/languages/treemap overview và danh sách repo. `--diff` một baseline đơn chưa hỗ trợ ở chế độ nhiều repo (báo lỗi rõ ràng); `--fail-on` đánh giá trên từng repo. Nguồn GitHub đi qua `git clone` của git CLI (depth 1, vào thư mục scratch, dọn sau khi quét trừ khi `--keep-clones`) và API liệt kê repo qua `gh` rồi fallback `curl` — cố ý không thêm HTTP/TLS dependency.

## Testing (theo tester skill + testing discipline)

Ba tầng, đặt tại narrowest stage bao được hành vi thật:

| Tầng | Vị trí | Nội dung | Chạy khi |
|---|---|---|---|
| Unit | `tests/unit/<module>.rs` mirror `src/<module>.rs` | Rule thuần: đếm dòng/comment, nhận diện ngôn ngữ/test file, hàm-span + complexity/doc/public, asserts/license/generated/minified/BOM, EOL, parse manifest + own package name, parse git log/blame + daily, clone shingle/containment/type2, import extraction/resolve/cycles/package coupling, unused/missing deps cross-check, test gaps, case-collision, ownership, config parse, baseline/diff/fail-on, format/escape, parse CLI args, parse spec GitHub + JSON liệt kê repo, gộp totals nhiều repo | Mọi thay đổi; CI bắt buộc |
| E2E | `tests/scan_cli.rs` (+ `tests/scan_formats.rs`, `tests/scan_multi.rs`) | Binary thật trên fixture tree (tạo dưới `.tmp-test-*/` trong repo, tự dọn): text/JSON/HTML/Markdown/CSV/SARIF output, gitignore, trùng lặp, git repo thật + dated commits, --diff/--fail-on exit code, config file, complexity/type2/test-gaps/blame, empty dirs/generated/minified, nhiều repo local, clone từ bare repo local + cleanup, một nguồn lỗi vẫn xuất report; liệt kê/clone GitHub thật chỉ kiểm chứng thủ công (CI không gọi mạng ngoài) | Khi chạm CLI/scan/report |
| UI contract | `node <skill>/scripts/check-ui-contract.mjs <theme>` khi sửa CSS | Kiểm tra token/contract của theme HTML | Khi sửa `report/html/theme.rs` |

Lệnh chuẩn (cũng là CI gate):

```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo test --workspace
python <tester-skill-dir>/check_repo.py all --root .   # meaningful|mirror|portability|phase-ids|budget|ci
```

Kỷ luật test:

- Test phải chứng minh hành vi quan sát được và fail được khi có regression hợp lý; cấm test wiring/số lượng/độ dài output thuần túy.
- Test fail = hành vi đã đổi: quyết định rõ rồi mới sửa test trong cùng phạm vi; không sửa yếu/del âm thầm một regression test còn đúng.
- Fixture phải nằm trong workspace (`.tmp-test-<tên>/`, đã gitignore), không dùng đường dẫn máy/thư mục tạm ngoài hệ thống; mỗi test một thư mục riêng để chạy song song an toàn.
- Đổi output của một hàm/report → tìm mọi test của caller khẳng định output cũ và cập nhật cùng lượt.

## Code conventions

- Boring/safe first: không alloc/copy thừa, không tính nếu tránh được; đường nóng (quét file) tránh clone nội dung không cần thiết.
- Đếm dòng/comment, độ dài hàm, test-file đều là heuristic — ghi rõ trong report/README, không khẳng định chính xác tuyệt đối.
- Mọi đường dẫn trong code/test/config là tương đối với repo root, argv hoặc env; không hardcode đường dẫn máy.
- HTML report: một file tự chứa duy nhất, inline CSS/JS tối thiểu cho tab + theme; không asset ngoài, không framework. Màu nền/chữ đi qua token theo `[data-theme]` và `prefers-color-scheme` (light/dark/system); chart dùng hue theo ngôn ngữ nhưng ý nghĩa không bao giờ chỉ dựa vào màu.

## Git & release

- Conventional Commits `<type>(<scope>): <mô tả lowercase, không dấu chấm cuối>`, một thay đổi logic/commit, soft cap ~800 dòng và ~10 files/commit; stage theo tên file/scoped porcelain, không `git add .`.
- Solo project: commit thẳng `main`. Đẩy `main` lên `origin` trước khi tag.
- Release: bump `version` trong `Cargo.toml` + `installer/Cargo.toml` + mục `CHANGELOG.md` (Keep a Changelog, SemVer) cùng đợt tính năng; chạy `cargo build --release` ở root, copy `target/release/code-stats.exe` vào `installer/payload/`, chạy `cargo build --release --manifest-path installer/Cargo.toml`; đẩy `main` lên `origin`, chờ CI xanh, tag annotated `vX.Y.Z`, tạo GitHub Release với notes viết tay (không `--generate-notes` thuần), đính kèm duy nhất asset `code-stats-setup.exe` (Windows x86_64) kèm SHA-256 trong notes. Test của installer crate chạy tay bằng `cargo test --manifest-path installer/Cargo.toml` (cần payload tồn tại), không nằm trong CI gate của root.
