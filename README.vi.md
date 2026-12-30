# Omni-Rust — Hệ Sinh Thái Rust & Rustup Dành Cho AI Agent

[![CI](https://github.com/vnknowledge2014/omni-rust/actions/workflows/ci.yml/badge.svg)](https://github.com/vnknowledge2014/omni-rust/actions/workflows/ci.yml)
[![Pages](https://github.com/vnknowledge2014/omni-rust/actions/workflows/pages.yml/badge.svg)](https://github.com/vnknowledge2014/omni-rust/actions/workflows/pages.yml)
[![Release](https://github.com/vnknowledge2014/omni-rust/actions/workflows/release.yml/badge.svg)](https://github.com/vnknowledge2014/omni-rust/actions/workflows/release.yml)

> **Ngôn ngữ:** [English (README.md)](README.md) · **Tiếng Việt**

**Omni-Rust (`v0.2.0`)** là hệ sinh thái Rust & `rustup` mã nguồn mở (Apache-2.0) theo hướng **kiến trúc trước, tích hợp trực tiếp trình biên dịch/LSP, nhận thức phần cứng và chứng thực bằng mật mã** dành cho AI Agent và LLM. Thay vì fork `rustc`, Omni-Rust bọc trực tiếp `rustup`, `rustc` và `rust-analyzer` chính chủ bên trong **kiến trúc 4 vòng đồng tâm** cưỡng chế `#![forbid(unsafe_code)]` trên **`13/13` crate root thuộc control plane** (`11/12` crate workspace; chỉ `omni-rust-alloc-gate` cô lập bộ đếm `GlobalAlloc` cho test), hợp nhất **CAL 3 vòng** (`Ring 3 → Ring 2 rustc_public → Ring 1 Stable`), **bộ định tuyến System Design / DSA / Paradigm 8 trục** cùng **`OR001`–`OR010` AST Design-as-Lints** (`10/10` TPR, `0/10` FPR), **kiểm thử mô phỏng tất định (DST) 500 seed không thiên lệch**, **Silicon Twin `llvm-mca` đa kiến trúc & đấu trường Micro-Spike release** (nhanh hơn **`83.01×`** không cấp phát heap), **oracle đối chứng `rust-anything 5.1.1` / nhánh tĩnh (`REA`)**, **receipt W3C VC v2.0 `Ed25519` + `BLAKE3`** xác minh offline, **GAP v2.2.0 NGC (`stdio://` & `0700`/`0600` `unix://`)** + **MCP tĩnh 6 tool (`~600` token)** + **`11` Cedar policy**, **sân chơi trực quan 6 phòng lab** (chạy tĩnh trên GitHub Pages hoặc nối binary thật qua `web/serve.py`), và **Upstream Inbox** khóa cứng theo **Chính sách đóng góp AI/LLM tháng 8/2026 của `rust-lang/rust`**.

**Trạng thái (`v0.2.0` · `2026-12-30`):** Cả **`8` cổng kiểm chứng khoa học (`G0`–`G7`) đều PASS** ([`docs/audit/evidence/`](docs/audit/evidence/)), **`CI` / `Pages` / `Release` xanh toàn bộ trên Linux (`x86_64` + `aarch64`), macOS (`x86_64` + `aarch64` + Universal `lipo`) và Windows (`x86_64-pc-windows-msvc`)** kèm **`16` artifact phát hành** ([Release `v0.2.0`](https://github.com/vnknowledge2014/omni-rust/releases/tag/v0.2.0)): `G0` `clippy -D warnings` `0` cảnh báo code & manifest, `90/91` full + `88/88` fast (`gap 2.2.0` + `gap doctor` `23 ok, 0 warn, 0 fail`), `13/13` `#![forbid(unsafe_code)]`; `G1` bắt sống PATH shadowing, `3` toolchain, `9` công cụ LLVM, `ddmin` `E0308` `40 → 4` dòng (`76` vòng); `G2` `12/12` lỗi borrow thật xếp sửa cấu trúc `#1`, `rust-analyzer` hover `let x: Vec<String>` + `248` completions (`0` orphan); `G3` `OR001`–`OR010` `10/10` TP (`TPR = 1.0`), `0/10` FP (`FPR = 0.0`); `G4` DST `500` seed không thiên lệch `skip_fsync` `477/500`, `unordered_net` `497/500`, replay bit-exact `BLAKE3`, bản đã sửa `0/500`; `G5` `skylake` (`IPC 2.17`, `SIMD 4/9`) + `apple-m3` (`IPC 1.31`, `SIMD 7/8`) `llvm-mca` thật, spike `0` vs `66,048` allocs, `220ns` vs `18,263ns` (**`83.01×`**); `G6` `rust-anything 5.1.1` bắt `4/4` lỗi cài sẵn, parity `8/8` sạch vs `6/8` mutant, từ chối sửa 1 byte VC; `G7` NGC `4` branch (`0700`/`0600` UDS, chặn submit `-32003`), MCP tĩnh `6` tool (`2402 B` / `~600 tok`), `11` Cedar policy. Cổng tài liệu song ngữ (VI / EN, **26 trang**, thiết kế lại với Taste-Skill v2.1.5 × Primer-Craft v3.1.0): [Tài liệu Tiếng Việt](https://vnknowledge2014.github.io/omni-rust/vi/) · [English Docs](https://vnknowledge2014.github.io/omni-rust/) · [Sân chơi 6 phòng lab](https://vnknowledge2014.github.io/omni-rust/vi/learn/playground.html) · [Mô phỏng trực quan](https://vnknowledge2014.github.io/omni-rust/vi/learn/primers.html) · [Tour 8 bài](https://vnknowledge2014.github.io/omni-rust/vi/learn/tour.html) · [Deep-Wiki](https://vnknowledge2014.github.io/omni-rust/vi/wiki/) · [Tải Agent Skill (`omni-rust.zip`)](https://vnknowledge2014.github.io/omni-rust/vi/agents/agent-skill.html) · [`/llms.txt`](https://vnknowledge2014.github.io/omni-rust/llms.txt) · [`DESIGN.md`](DESIGN.md) · [`CHANGELOG.md`](CHANGELOG.md).

---

## Cài đặt Nhanh (Binary Dựng Sẵn, Cargo CLI, Rust Crate & Agent Skill)

Omni-Rust yêu cầu **Rust `1.88.0+`** (`edition = "2024"`, `resolver = "3"`, đã kiểm chứng tới `1.100.0+`).

```bash
# 1. Đưa proxy rustup lên trước Homebrew/system rustc
export PATH="$HOME/.cargo/bin:$PATH"

# 2. Cài trực tiếp 3 binary (omni-rust, omni-rustup, omni-rustc) từ Git
cargo install --git https://github.com/vnknowledge2014/omni-rust omni-rust-cli --locked
omni-rust --version && omni-rustup doctor --json

# 3. Hoặc tải binary dựng sẵn đa nền tảng (Linux x86_64/ARM64, macOS x86_64/ARM64/Universal, Windows x86_64):
#    https://github.com/vnknowledge2014/omni-rust/releases/tag/v0.2.0

# 4. Cài đặt Omni-Rust Agent Skill (chuẩn agentskills.io)
mkdir -p ~/.agents/skills && cp -R skills/omni-rust ~/.agents/skills/omni-rust
```

Nhúng trực tiếp các crate thư viện Omni-Rust vào dự án Rust khác trong `Cargo.toml`:

```toml
[dependencies]
omni-rust-core = { git = "https://github.com/vnknowledge2014/omni-rust", branch = "main" }
omni-rust-ports = { git = "https://github.com/vnknowledge2014/omni-rust", branch = "main" }
omni-rust-architect = { git = "https://github.com/vnknowledge2014/omni-rust", branch = "main" }
omni-rust-borrow = { git = "https://github.com/vnknowledge2014/omni-rust", branch = "main" }
omni-rust-dst = { git = "https://github.com/vnknowledge2014/omni-rust", branch = "main" }
omni-rust-up = { git = "https://github.com/vnknowledge2014/omni-rust", branch = "main" }
omni-rust-compiler = { git = "https://github.com/vnknowledge2014/omni-rust", branch = "main" }
omni-rust-silicon = { git = "https://github.com/vnknowledge2014/omni-rust", branch = "main" }
omni-rust-verify = { git = "https://github.com/vnknowledge2014/omni-rust", branch = "main" }
omni-rust-protocol = { git = "https://github.com/vnknowledge2014/omni-rust", branch = "main" }
```

---

## Những Gì Có Trong Omni-Rust `v0.2.0`

1. **Wrapper Toolchain miễn nhiễm PATH shadowing (`omni-rust-up`):** Phát hiện `rustc` hệ thống/Homebrew che `rustup`, giải quyết đúng MSRV/channel qua `rustup`, dò trung thực `9` công cụ LLVM và `13` công cụ phụ trợ, chạy ma trận tương thích đa toolchain không ghi vào workspace (`matrix`), gợi ý migration theo phiên bản (`watch --from 1.80.0 --to 1.88.0 → 6` công thức), rút gọn reproducer lỗi bằng `ddmin` (`40 → 4` dòng sau `76` vòng), và đóng gói bản nháp cho người duyệt trong `.omni-rust/upstream-inbox/`.
2. **Tích hợp Compiler CAL 3 vòng, Sửa Borrow & Live LSP (`omni-rust-compiler`, `omni-rust-borrow`):** Xuất schema chuẩn `v1.0.0` tự hạ cấp êm qua `Ring 3 → Ring 2 rustc_public → Ring 1 Stable`; phân tích `12/12` lỗi borrow thật (`E0382`–`E0621`) và xếp sửa cấu trúc trước `.clone()` (`cost 95`); bọc `rust-analyzer` với RAII `Drop` (`0` tiến trình mồ côi); thử nghiệm patch trên speculative overlay cô lập; đo padding struct bằng `offset_of!`; và khoanh vùng ảnh hưởng qua BFS ngược trên `cargo metadata`.
3. **Bộ định tuyến Paradigm/DSA 8 trục & Design-as-Lints `OR001`–`OR010` (`omni-rust-architect`):** Định tuyến theo 8 trục ràng buộc trước khi sinh code (chặn 5 cặp xung khắc nguy hiểm, gắn 5 Chuỗi Luận Lý Vàng và 10 playbook), cưỡng chế 10 luật AST `syn` 2.x + phân tầng Cargo đạt **`10/10` TP (`TPR = 1.0`)**, **`0/10` FP (`FPR = 0.0`)** và `0` lỗi/cảnh báo khi tự quét workspace.
4. **DST 500 Seed không thiên lệch & Silicon Twin đa kiến trúc (`omni-rust-dst`, `omni-rust-silicon`, `omni-rust-alloc-gate`):** Điều khiển `SimClock`, `SimNet` và `SimFs` mô phỏng mất điện/torn write từ 1 seed `ChaCha8Rng` `u64` với replay bit-exact `BLAKE3`; mô hình hóa assembly do `rustup` sinh ra trên `x86_64 skylake` và `aarch64 apple-m3` qua `llvm-mca`; và benchmark release qua vùng cách ly `GlobalAlloc` duy nhất (`zero_alloc_soa_static` vs `alloc_aos_vec`: nhanh hơn **`83.01×`**, `0` vs `66,048` allocs).
5. **Oracle đối chứng Port & Receipt W3C VC v2.0 (`omni-rust-verify`, `omni-rust-core`):** Chạy `rust-anything 5.1.1` selftest (`4/4` lỗi cài sẵn bị bắt) và đối chiếu nhánh tĩnh (`REA`) (`8/8` sạch vs `6/8` mutant), ghi trung thực công cụ thiếu (`SkippedToolMissing`), và ký chứng chỉ W3C VC v2.0 `ed25519-blake3-jcs-2026` kiểm chứng offline (chặn đứng sửa 1 byte ở cả `credentialSubject` lẫn `proofValue`).
6. **GAP v2.2.0 NGC không gắn chặt, MCP tĩnh, Video Launch kiểu Apple & Sân chơi 6 phòng lab (`omni-rust-protocol`, `web/`, `video/`):** Mount `4` nhánh NGC ghim SHA-256 (`stdio://` + `unix://` `0700`/`0600`, từ chối symlink, trần khung `16 MiB`), cấp schema MCP tĩnh `6` tool (`2402 B` / `~600` token), biên dịch `11` Cedar policy (`policies/omni-rust.cedar`), và cung cấp **portal EN/VI 26 trang** theo **Taste-Skill v2.1.5 × Primer-Craft v3.1.0** tích hợp **video quảng cáo kiểu Apple 27s 1080p** ([`omni-rust-launch.mp4`](web/assets/media/omni-rust-launch.mp4)), **video demo 6 lab 34s có nút tua chương** ([`omni-rust-demo.mp4`](web/assets/media/omni-rust-demo.mp4)), project **HyperFrames** chỉnh sửa trực tiếp ([`video/`](video/README.md)) kèm nhạc CC0 120 BPM (`IskakovDamir/apple-motion`), sticky scroll scene **GSAP 3.15 + ScrollTrigger + Lenis 1.3.26** tự host, **sân chơi trực quan 6 phòng lab** (nối binary cục bộ qua `web/serve.py` khóa CSRF + hỗ trợ HTTP `206` byte-range), router 8 trục tương tác, 4 primer SVG, tour 8 bài, Deep-Wiki 49 mục và `omni-rust.zip`.

---

## Kiến Trúc 4 Vòng Đồng Tâm

```text
Ring 0 (Pure Core)        omni-rust-core          Schema v1, catalog phần cứng & phiên bản Rust (1.70–1.100+),
                                                  receipt W3C VC v2.0 (Ed25519 + BLAKE3 canonical JSON)
Ring 1 (Capabilities)     omni-rust-ports         Clock, Fs, Process (argv trực tiếp + timeout + cap), Rng
                          omni-rust-alloc-gate    Crate DUY NHẤT chứa `unsafe` (GlobalAlloc CountingAllocator)
Ring 2 (Pure Engines)     omni-rust-architect     Router ADR 8 trục, 10 playbook, lint AST OR001–OR010
                          omni-rust-borrow        Đồ thị borrow (E0382–E0621), xếp hạng sửa cấu trúc, MIR
                          omni-rust-dst           ChaCha8 SimClock / SimNet / SimFs + WAL replay BLAKE3
Ring 3 (Adapters)         omni-rust-up            Resolver chống PATH shadowing, doctor, matrix, ddmin,
                                                  Upstream Inbox khóa cứng policy
                          omni-rust-compiler      CAL 3 vòng, LSP rust-analyzer, speculative overlay,
                                                  probe layout & reverse-BFS impact planner
                          omni-rust-silicon       Mô hình `llvm-mca` đa kiến trúc & Micro-Spike Arena
                          omni-rust-verify        Thang L0–L3, oracle rust-anything/REA, bộ ký receipt
Ring 4 (Edge & CLIs)      omni-rust-protocol      GAP NGC JSON-RPC 2.0 (stdio:// & 0700/0600 unix://) +
                                                  MCP tĩnh 6 tool gọn nhẹ (trần khung 16 MiB)
                          omni-rust-cli           3 binary hợp nhất: `omni-rust`, `omni-rustup`, `omni-rustc`
```

---

## Kết Quả Kiểm Chứng Khoa Học (`G0`–`G7`)

Toàn bộ số liệu dưới đây được trích trực tiếp từ tệp bằng chứng tại [`docs/audit/evidence/`](docs/audit/evidence/):

| Gate | Tệp bằng chứng | Kết quả đo thực tế |
| :--- | :--- | :--- |
| **G0 — Toàn vẹn Workspace** | [`g0_workspace.json`](docs/audit/evidence/g0_workspace.json) | `clippy --workspace --all-targets -- -D warnings`: `0` cảnh báo code & manifest; `nextest`: `90/91` full + `88/88` fast (`gap 2.2.0` + `gap doctor` `23 ok, 0 warn, 0 fail`); `13/13` control-plane root bật `#![forbid(unsafe_code)]`. |
| **G1 — Toolchain & Host** | [`g1_toolchain_host.json`](docs/audit/evidence/g1_toolchain_host.json) | `path_shadowing_detected: true` được xử lý qua `rustup`; **3** toolchain (`stable`, `1.95.0`, `1.98.1`), **9** tool LLVM, **12** target đã cài, **13** tool phụ trợ ghi nhận trung thực; `ddmin` `E0308` `40 → 4` dòng sau `76` vòng; delta `1.80 → 1.88` trả `6` công thức. |
| **G2 — Borrow, CAL & LSP** | [`g2_borrow_lsp.json`](docs/audit/evidence/g2_borrow_lsp.json) | **12/12** lỗi borrow được phân tích & xếp sửa cấu trúc trước `.clone()` (`cost 95`); `rust-analyzer` hover thật (`let x: Vec<String>`) & completion (`248` mục), tắt sạch (`0` orphan); impact planner (`crates/omni-rust-borrow/src/lib.rs → 5` crate phụ thuộc). |
| **G3 — Design-as-Lints** | [`g3_lint_sensitivity.json`](docs/audit/evidence/g3_lint_sensitivity.json) | **10/10** luật (`OR001`–`OR010`): `TPR = 1.0`, `FPR = 0.0`, kiểm chứng suppression, **10** playbook, `0` lỗi & `0` cảnh báo khi tự quét workspace. |
| **G4 — DST 500 Seed** | [`g4_dst_500seeds.json`](docs/audit/evidence/g4_dst_500seeds.json) | Lỗi `skip_fsync`: bắt **477/500** seed; lỗi `unordered_net`: bắt **497/500** seed; replay **bit-exact** `BLAKE3` (`1cfd5b25...de0`); WAL đã sửa: **0/500** lỗi (`dbb5f015...d71`). |
| **G5 — Silicon & Micro-Spike** | [`g5_silicon_mca_spike.json`](docs/audit/evidence/g5_silicon_mca_spike.json) | `llvm-mca` đa kiến trúc trên `axpy_f32_8`: `skylake` (`IPC 2.17`, `SIMD 4/9`) & `apple-m3` (`IPC 1.31`, `SIMD 7/8`). Release spike `zero_alloc_soa_static` vs `alloc_aos_vec`: nhanh hơn **83.01×** (`p50 220ns` vs `18263ns`), **`0` allocs (`0 B`)** vs `66,048` allocs (`3,670,016 B`), `9 B` vs `48 B`. |
| **G6 — Oracle Port & Receipt** | [`g6_port_receipt.json`](docs/audit/evidence/g6_port_receipt.json) | `rust-anything 5.1.1` selftest: bắt **4/4** lỗi cài sẵn (`0` known gap); parity đối chứng sạch **8/8 (100%)**, từ chối mutant (**2/8** lệch); thang L0–L3 ghi trung thực công cụ thiếu (`SkippedToolMissing`); receipt W3C VC v2.0 `ed25519-blake3-jcs-2026` xác minh offline (PEM + hex) và từ chối sửa 1 byte ở subject & proof. |
| **G7 — GAP NGC & MCP** | [`g7_gap_mcp_dogfood.json`](docs/audit/evidence/g7_gap_mcp_dogfood.json) | NGC `gap-ngc/2.1`: **4** nhánh (`omni_rustc`, `omni_rust_verify`, `omni_rust_silicon`, `omni_rust_upstream`), UDS `0700`/`0600` round-trip ok, chặn symlink, từ chối vượt `16 MiB`, chặn `omni_rust_upstream.submit` (`-32003`), `lint_omni_rust_core_active_warns: 0`. MCP tĩnh: **6** tool, `tools/list` = **`2402` byte (~`600` token)**. |
| **Self-Dogfood Receipt** | [`self-receipt.vc.json`](docs/audit/evidence/self-receipt.vc.json) | `omni-rust verify --path . --tier L1 --skip-cargo-check` PASS (`0` lỗi, `0` cảnh báo trên `OR001`–`OR010`), ký bằng seed Ed25519 từ OS `/dev/urandom` (pubkey [`self-pubkey.pem`](docs/audit/evidence/self-pubkey.pem), fingerprint `366263186ccc29d6`, digest `80ad5b0aabf717cbc10450106441f4015f634dfa930010cb6a2a892f570ccb29`), xác minh offline bằng `omni-rust receipt verify`. |

---

## Tham Chiếu Nhanh CLI

```bash
# 1. Khám host & toolchain (miễn nhiễm PATH shadowing)
omni-rust doctor --json
omni-rustup resolve --msrv 1.88.0 --json
omni-rustup watch --from 1.80.0 --to 1.88.0 --json
omni-rustup matrix --path . --json

# 2. Định tuyến kiến trúc & Design-as-Lints (OR001–OR010)
omni-rust arch --preset security --msrv 1.88.0 --edition 2024 --json
omni-rust lint . --json

# 3. Compiler, đồ thị borrow, LSP hole, layout & impact
omni-rustc check . --json
omni-rustc borrow diagnostics.json --source src/lib.rs --json
omni-rustc hole src/lib.rs 12 8 --workspace . --json
omni-rustc layout --file src/types.rs --types Header,Frame --json
omni-rustc impact crates/omni-rust-borrow/src/lib.rs --workspace . --json
omni-rustc mir src/hot.rs --json
omni-rustc speculate --workspace . --proposals proposals.json --json

# 4. DST, mô hình hóa silicon & oracle đối chứng port
omni-rust dst --seeds 500 --json
omni-rust silicon inspect --symbol axpy_f32_8 --targets x86_64-apple-darwin:skylake,aarch64-apple-darwin:apple-m3 --json
omni-rust silicon spike --warmup 100 --samples 500 --json
omni-rust port selftest --json
omni-rust port branches src/lib.rs --json

# 5. Thang kiểm chứng & xác minh offline receipt W3C VC v2.0
omni-rust verify --path . --tier L1 --skip-cargo-check \
  --receipt docs/audit/evidence/self-receipt.vc.json \
  --pubkey docs/audit/evidence/self-pubkey.pem
omni-rust receipt verify docs/audit/evidence/self-receipt.vc.json \
  --pubkey docs/audit/evidence/self-pubkey.pem

# 6. Server (GAP NGC & MCP tĩnh 6 tool)
omni-rust serve-ngc                          # NDJSON JSON-RPC 2.0 qua stdio://
omni-rust serve-ngc --unix /tmp/rb/ngc.sock  # unix:// chỉ chủ sở hữu (0700 dir, 0600 socket)
omni-rust serve-mcp                          # MCP tĩnh 6 tool qua stdio
```

---

## Tích Hợp GAP v2.2.0 NGC, MCP Tĩnh & Quản Trị Cedar

[`gap.toml`](gap.toml) gắn `4` nhánh ghim hash:
- `omni_rust` (`protocol = "peer"`, `transport = "stdio"`, `args = ["serve-ngc"]`, ghim `sha256`)
- `rust_lsp` (`protocol = "lsp"`, ghim `rust-analyzer` không phải symlink)
- `code` (`protocol = "code"`, `retrieval_mode = "vectorless"`, `repo_id = "omni-rust"`)
- `docs` (`protocol = "docs"`, `root_dir = "skills/omni-rust"`, `retrieval_mode = "vectorless"`)

Cedar policy đi kèm: [`policies/omni-rust.cedar`](policies/omni-rust.cedar) (`11` luật biên dịch sẵn cưỡng chế default-deny, duyệt kép cho `unsafe-quarantine`, và cấm tuyệt đối `upstream.submit` / auto-PR).

```bash
gap config check gap.toml
gap doctor --config gap.toml
gap policy check \
  --schema ../GraphProtocol/policies/schema.cedarschema \
  --policy policies/omni-rust.cedar
```

> **Lưu ý:** Sau khi rebuild `omni-rust` (ví dụ tại `target/release/omni-rust`), hãy cập nhật `endpoint` và `sha256` (`shasum -a 256 <binary>`) trong `gap.toml`.

---

## Khóa Cứng Chính Sách AI/LLM Tháng 8/2026 Của Rust

> **KHÓA CHÍNH SÁCH CỨNG (`rust-lang/rust LLM/AI Contribution Policy (August 2026)`):**
>
> Tự động gửi PR, issue hoặc báo lỗi lên các kho `rust-lang` bị **cấm tuyệt đối** ở mọi lớp:
> - `omni-rust-up`: `AUTO_SUBMIT_FORBIDDEN = true`, `UpstreamDraftV1.auto_submit_allowed` luôn là `false`, `human_signoff_required` luôn là `true`.
> - `omni-rust-protocol`: `Mutate omni_rust_upstream.submit` (NGC) trả mã JSON-RPC `-32003`; MCP `omni_rust_upstream` `op: "submit"` trả `isError: true`.
> - `omni-rust-cli`: `omni-rust upstream submit` và `omni-rustup upstream submit` luôn thoát với mã `3`.
> - `policies/omni-rust.cedar`: luật `forbid` vô điều kiện `forbid-omni-rust-upstream-submit-always`.
>
> Sử dụng `omni-rust upstream draft` / `omni-rustup upstream draft` để đóng gói bản nháp chỉ dành cho người duyệt (`REPORT.md`, `mcve.rs`, `metadata.json`, `ai_policy_checklist.md`) trong Upstream Inbox cục bộ (`.omni-rust/upstream-inbox`).
