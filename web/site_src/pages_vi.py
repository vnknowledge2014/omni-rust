"""All 12 Vietnamese documentation pages for the Omni-Rust portal."""
from __future__ import annotations

from .diagrams import (
    svg_cal_rings,
    svg_four_rings,
    svg_mental_model,
    svg_synergy_chains,
    svg_verify_silicon,
)
from .render import callout, code_block, data_table, icon, toggletip


def _home_hero_vi() -> str:
    return f"""<section class="ts-hero ts-hero-cinema" aria-label="Omni-Rust">
  <header class="ts-hero-bar">
    <a class="ts-brand-mini" href="index.html">Omni-Rust</a>
    <nav class="ts-tr" aria-label="Chính">
      <a href="#feature-demo">Demo</a>
      <a href="getting-started/install.html">Cài đặt</a>
      <a href="concepts/compiler-cal.html">Khái niệm</a>
      <a href="learn/tour.html">Tour</a>
      <a href="wiki/index.html">Wiki</a>
      <a href="../index.html" aria-label="EN: Switch to English">EN</a>
      <button type="button" id="theme-toggle" class="ts-icon-link theme-toggle" aria-label="Đổi giao diện"><span class="icon-sun">{icon("sun")}</span><span class="icon-moon">{icon("moon")}</span></button>
      <button type="button" id="search-open" class="ts-icon-link" aria-label="Tìm tài liệu">{icon("search")}</button>
      <button type="button" id="drawer-open" class="ts-icon-link ts-menu-only" aria-label="Mở menu điều hướng" aria-expanded="false" aria-controls="mobile-drawer">{icon("menu")}</button>
    </nav>
  </header>
  <div class="ts-hero-stage">
    <div class="ts-hero-copy">
      <h1 class="ts-wordmark-cinema ts-wordmark-scale">Omni-Rust</h1>
      <p class="ts-hero-desc">Hệ sinh thái Rust cho AI Agent, bọc trực tiếp rustup, rustc và rust-analyzer thật.</p>
      <div class="ts-hero-actions">
        <button type="button" class="ts-btn-primary" id="open-launch-film">Xem video ra mắt</button>
        <a class="ts-btn-ghost" href="learn/playground.html">Mở sân chơi</a>
      </div>
    </div>
    <figure class="ts-cinema-box">
      <video id="launch-film-video" class="ts-cinema-video" src="../assets/media/omni-rust-launch.mp4" poster="../assets/media/omni-rust-launch-poster.jpg" width="1920" height="1080" autoplay muted loop playsinline preload="metadata" aria-label="Video quảng cáo Omni-Rust 27 giây"></video>
      <div class="ts-cinema-bar">
        <span class="ts-cinema-label">Video ra mắt · 0:27 · 1080p · 120 BPM</span>
        <div class="ts-cinema-ctrls">
          <button type="button" class="ts-ctrl-btn" id="hero-play-toggle" aria-pressed="false">Tạm dừng</button>
          <button type="button" class="ts-ctrl-btn" id="hero-sound-toggle" aria-pressed="false">Bật tiếng</button>
        </div>
      </div>
    </figure>
  </div>
</section>

<dialog id="film-lightbox" class="ts-lightbox" aria-label="Rạp video Omni-Rust">
  <div class="ts-lb-head">
    <div class="ts-lb-tabs" role="tablist" aria-label="Chọn video">
      <button type="button" class="ts-lb-tab is-active" data-lb-src="../assets/media/omni-rust-launch.mp4" data-lb-poster="../assets/media/omni-rust-launch-poster.jpg">Video ra mắt · 0:27</button>
      <button type="button" class="ts-lb-tab" data-lb-src="../assets/media/omni-rust-demo.mp4" data-lb-poster="../assets/media/omni-rust-demo-poster.jpg">Demo tính năng · 0:34</button>
    </div>
    <button type="button" id="lb-close" class="icon-btn" aria-label="Đóng video">{icon("close")}</button>
  </div>
  <video id="lightbox-video" class="ts-lb-video" controls playsinline preload="none" width="1920" height="1080"></video>
</dialog>

<section id="keynote-scene" class="scene ts-keynote-scene" data-scene="keynote-reveal" data-options='{{"hold":2.2}}' aria-label="Điểm nổi bật kiến trúc Omni-Rust">
  <div class="scene-stage ts-kn-stage">
    <div class="ts-kn-frame">
      <h2 class="ts-h2 ts-kn-head">Xây từ sự thật trình biên dịch</h2>
      <div class="ts-kn-beats">
        <div class="ts-kn-beat" data-move>
          <strong class="ts-kn-stat">13/13 crate root</strong>
          <span class="ts-kn-cap">Không unsafe trên toàn bộ control plane 4 vòng bọc rustup, rustc và rust-analyzer chính chủ.</span>
        </div>
        <div class="ts-kn-beat" data-move>
          <strong class="ts-kn-stat">500 seed DST</strong>
          <span class="ts-kn-cap">Lint AST OR001 đến OR010 (10/10 TPR, 0/10 FPR) kèm replay BLAKE3 khớp bit-exact.</span>
        </div>
        <div class="ts-kn-beat" data-move>
          <strong class="ts-kn-stat">Nhanh 83.01×</strong>
          <span class="ts-kn-cap">Mô hình hóa skylake và apple-m3 bằng llvm-mca với 0 lần cấp phát heap ở đường nóng.</span>
        </div>
      </div>
      <div class="ts-kn-progress" aria-hidden="true">
        <span class="ts-kn-track"><span class="ts-kn-bar"></span></span>
        <span class="ts-kn-track"><span class="ts-kn-bar"></span></span>
        <span class="ts-kn-track"><span class="ts-kn-bar"></span></span>
      </div>
    </div>
  </div>
</section>

<section class="ts-section ts-demo-section" id="feature-demo" aria-labelledby="ts-demo-h">
  <div class="ts-demo-head">
    <div>
      <h2 id="ts-demo-h" class="ts-h2 ts-reveal">Sáu phòng lab trong 34 giây</h2>
      <p class="ts-demo-sub">Chọn từng chương để tua thẳng tới màn demo thực tế kèm lệnh CLI tương ứng.</p>
    </div>
    <a class="ts-btn-primary" href="learn/playground.html" id="demo-open-lab">Mở lab trực tiếp</a>
  </div>
  <figure class="ts-demo-frame">
    <video id="demo-video" class="ts-demo-video" src="../assets/media/omni-rust-demo.mp4" poster="../assets/media/omni-rust-demo-poster.jpg" controls playsinline preload="metadata" width="1920" height="1080" aria-label="Video demo tính năng Omni-Rust 34 giây qua sáu phòng lab"></video>
  </figure>
  <div id="demo-chapters" class="ts-chapters" role="group" aria-label="Các chương video demo">
    <button type="button" class="ts-chap-btn is-active" data-seek="0" data-end="6" data-cmd="omni-rustc borrow diag.json --source src/lib.rs --json" data-lab="learn/playground.html#borrow">Đồ thị borrow</button>
    <button type="button" class="ts-chap-btn" data-seek="6" data-end="12" data-cmd="omni-rust lint . --json" data-lab="learn/playground.html#xray">X-Ray OR001-010</button>
    <button type="button" class="ts-chap-btn" data-seek="12" data-end="17.5" data-cmd="omni-rustc layout --file src/types.rs --types Header,Frame --json" data-lab="learn/playground.html#layout">Layout &amp; ddmin</button>
    <button type="button" class="ts-chap-btn" data-seek="17.5" data-end="23" data-cmd="omni-rust dst --seeds 500 --json" data-lab="learn/playground.html#dst">Replay DST</button>
    <button type="button" class="ts-chap-btn" data-seek="23" data-end="28.5" data-cmd="omni-rust silicon spike --warmup 100 --samples 500 --json" data-lab="learn/playground.html#silicon">Silicon twin</button>
    <button type="button" class="ts-chap-btn" data-seek="28.5" data-end="34" data-cmd="omni-rust receipt verify self-receipt.vc.json --pubkey self-pubkey.pem" data-lab="learn/playground.html#trust">Trust &amp; Cedar</button>
  </div>
  <pre class="ts-demo-cli"><code id="demo-cli-code">$ omni-rustc borrow diag.json --source src/lib.rs --json</code></pre>
</section>"""


def _home_bento_and_router_vi() -> str:
    return f"""<section class="ts-section ts-showcase" aria-labelledby="ts-show-h">
  <h2 id="ts-show-h" class="ts-micro-h">Hỏi thẳng Omni-Rust</h2>
  <div class="ts-type-wrap" data-ui>
    <label for="ts-intent-input" class="sr-only">Nhập vấn đề Rust bạn đang gặp</label>
    <input id="ts-intent-input" class="ts-type-input" type="text" value="sửa E0502 không clone" autocomplete="off" spellcheck="false">
    <div id="ts-intent-output" class="ts-intent-output" aria-live="polite"></div>
    <div class="ts-intent-examples">
      <button type="button" class="ts-ex-btn" data-intent="sửa E0502 không clone">sửa E0502 không clone</button>
      <button type="button" class="ts-ex-btn" data-intent="chặn fs blocking trong async">chặn fs blocking trong async</button>
      <button type="button" class="ts-ex-btn" data-intent="tối ưu cache line 64B">tối ưu cache line 64B</button>
      <button type="button" class="ts-ex-btn" data-intent="replay crash 500 seed">replay crash 500 seed</button>
    </div>
  </div>
</section>

<section class="ts-section ts-field-grey ts-stages" aria-labelledby="ts-stage-h">
  <h2 id="ts-stage-h" class="ts-h2 ts-reveal">Tốc độ kiểm chứng đo thật</h2>
  <div class="ts-stage-bar ts-reveal" data-ui>
    <div class="ts-seg ts-seg-ink" style="flex-grow: 14">
      <span class="ts-seg-time">14 ms</span>
      <span class="ts-seg-note">Trước tiên, lint AST và borrow graph kiểm tra cấu trúc trước khi biên dịch.</span>
    </div>
    <div class="ts-seg ts-seg-orange" style="flex-grow: 26">
      <span class="ts-seg-time">26 ms</span>
      <span class="ts-seg-note">Tiếp theo, 500 seed tất định tái lập mất điện, cắt mạng và ghi rách đĩa.</span>
    </div>
    <div class="ts-seg ts-seg-mint" style="flex-grow: 48">
      <span class="ts-seg-time">1.4 s</span>
      <span class="ts-seg-note">Sau đó, llvm-mca đo trực tiếp pipeline skylake và apple-m3.</span>
    </div>
    <div class="ts-seg ts-seg-white" style="flex-grow: 13">
      <span class="ts-seg-time">13 ms</span>
      <span class="ts-seg-note">Cuối cùng, Ed25519 niêm phong kết quả thành W3C receipt xác minh offline.</span>
    </div>
  </div>
</section>

<section class="ts-section ts-gallery" id="visual-labs" aria-labelledby="ts-labs-h">
  <h2 id="ts-labs-h" class="ts-h2 ts-reveal">Sáu phòng lab trực quan</h2>
  <div class="ts-slab-grid">
    <a class="ts-slab ts-slab-orange ts-reveal" href="learn/playground.html#borrow">
      <div class="ts-slab-frame"><img src="../assets/lab-borrow.png" width="1280" height="720" loading="lazy" alt="Sơ đồ BorrowLoanGraph so sánh sửa cấu trúc cost 10 với CloneFallback cost 95"></div>
      <div class="ts-slab-meta"><strong>Đồ thị borrow</strong><span>Sửa cấu trúc đứng trước thói quen clone lười trên stack và heap.</span></div>
    </a>
    <a class="ts-slab ts-slab-mint ts-reveal" href="learn/playground.html#xray">
      <div class="ts-slab-frame"><img src="../assets/lab-xray.png" width="1280" height="720" loading="lazy" alt="X-Ray OR001 đến OR010 hiển thị 9 cảnh báo kiến trúc trực tiếp"></div>
      <div class="ts-slab-meta"><strong>X-Ray OR001 đến OR010</strong><span>Dán mã Rust để bắt sống lệnh blocking, rò tầng và unsafe ngoài vùng cách ly.</span></div>
    </a>
    <a class="ts-slab ts-slab-grey ts-reveal" href="learn/playground.html#dst">
      <div class="ts-slab-frame"><img src="../assets/lab-dst.png" width="1280" height="720" loading="lazy" alt="Ma trận 500 seed DST và sơ đồ tua ngược sập WAL"></div>
      <div class="ts-slab-meta"><strong>Tua ngược DST 500 seed</strong><span>Tua từng nanosecond vụ sập WAL và xác nhận BLAKE3 khớp bit-exact.</span></div>
    </a>
    <a class="ts-slab ts-slab-dark ts-reveal" href="learn/playground.html#silicon">
      <div class="ts-slab-frame"><img src="../assets/lab-silicon.png" width="1280" height="720" loading="lazy" alt="Đối sánh skylake và apple-m3 cùng đường đua SoA 83.01x"></div>
      <div class="ts-slab-meta"><strong>Silicon twin và đua 83.01x</strong><span>Xem thông lượng assembly thật và loại bỏ 66.048 lần cấp phát heap.</span></div>
    </a>
  </div>
</section>

<section class="ts-split-feature" aria-labelledby="ts-feat-h">
  <div class="ts-split-light ts-reveal">
    <h2 id="ts-feat-h" class="ts-zigzag">
      <span class="ts-z-l">Giữ rustup.</span>
      <span class="ts-z-r">Chứng minh thật.</span>
    </h2>
    <div class="ts-split-foot">
      <p>Omni-Rust giữ nguyên crates.io, LLVM đa kiến trúc và tri thức LLM, biến sự thật từ compiler thành JSON chuẩn cho cả agent lẫn người học.</p>
      <a class="ts-btn-ink" href="getting-started/architecture.html">Xem kiến trúc</a>
    </div>
  </div>
  <div class="ts-split-dark">
    <div class="ts-dark-row ts-reveal">
      <h3>CAL 3 vòng compiler</h3>
      <p>Hạ cấp êm qua stable, public MIR và shim nội bộ giúp workflow không gãy khi Rust đổi phiên bản.</p>
      <span>rust-analyzer, typed hole, 0 orphan</span>
    </div>
    <div class="ts-dark-row ts-alt ts-reveal">
      <h3>Design-as-Lints</h3>
      <p>Kiểm tra AST ép phân tầng, backpressure, độ thuần khiết và căn lề struct trước khi commit.</p>
      <span>10/10 TPR, 0/10 FPR, 0 cảnh báo</span>
    </div>
    <div class="ts-dark-row ts-reveal">
      <h3>Mô phỏng tất định DST</h3>
      <p>Đồng hồ ảo, cắt mạng và ghi rách đĩa bắt lỗi hiếm chỉ từ một seed u64 duy nhất.</p>
      <span>477/500 lỗi đĩa, 497/500 đảo gói, 0/500 bản sửa</span>
    </div>
    <div class="ts-dark-row ts-alt ts-reveal">
      <h3>Silicon twin</h3>
      <p>Assembly thật chạy qua llvm-mca cho skylake và apple-m3 kèm đấu trường đếm cấp phát.</p>
      <span>0 alloc, 220 ns p50, nhanh hơn 83.01x</span>
    </div>
    <div class="ts-dark-row ts-reveal">
      <h3>Quản trị và receipt</h3>
      <p>MCP gọn nhẹ, Cedar policy và chữ ký Ed25519 offline chặn cứng hành vi submit tự động.</p>
      <span>6 tool MCP, ~600 token, khóa exit 3</span>
    </div>
  </div>
</section>

<section class="ts-section ts-proof-crates" aria-label="Mười hai crate workspace đã kiểm chứng">
  <p class="ts-crate-sentence ts-reveal" id="ts-proof-crates">Cấu thành từ mười hai crate Rust: <span class="ts-crate-item is-lit">omni-rust-core</span>, <span class="ts-crate-item">omni-rust-ports</span>, <span class="ts-crate-item">omni-rust-architect</span>, <span class="ts-crate-item">omni-rust-borrow</span>, <span class="ts-crate-item">omni-rust-dst</span>, <span class="ts-crate-item">omni-rust-alloc-gate</span>, <span class="ts-crate-item">omni-rust-up</span>, <span class="ts-crate-item">omni-rust-compiler</span>, <span class="ts-crate-item">omni-rust-silicon</span>, <span class="ts-crate-item">omni-rust-verify</span>, <span class="ts-crate-item">omni-rust-protocol</span>, <span class="ts-crate-item">omni-rust-cli</span>.</p>
</section>

<section class="ts-section ts-router-band" id="router-calc" aria-labelledby="ts-router-h">
  <div class="ts-router-inner ts-reveal">
    <div class="ts-router-top">
      <h2 id="ts-router-h" class="ts-h2">Bộ định tuyến kiến trúc 8 trục</h2>
      <span id="router-mode-badge" class="badge badge-acc">Mẫu: Hiệu năng</span>
    </div>
    <div class="ts-router-fragment" data-ui>
    <div class="chip-row mb-0 mt-0" id="router-presets">
      <button type="button" class="chip is-active" data-preset="performance">Hiệu năng</button>
      <button type="button" class="chip" data-preset="security">Bảo mật</button>
      <button type="button" class="chip" data-preset="distributed">Phân tán</button>
      <button type="button" class="chip" data-preset="legacy-migration">Di trú Legacy</button>
      <button type="button" class="chip" data-preset="mega-repo">Mega-Repo</button>
    </div>
    <div class="router-grid" id="router-controls">
      <div class="router-field"><label for="ax-ext">Chiều mở rộng</label><select class="router-select" id="ax-ext" name="ax-ext"><option value="fixed" selected>Tập biến thể cố định, nhiều phép toán</option><option value="open">Kiểu mở, phép toán cố định</option></select></div>
      <div class="router-field"><label for="ax-own">Đồ thị sở hữu</label><select class="router-select" id="ax-own" name="ax-own"><option value="tree">Cây / DAG</option><option value="cyclic" selected>Đồ thị vòng tròn / chia sẻ</option></select></div>
      <div class="router-field"><label for="ax-hot">Nhiệt độ đường chạy</label><select class="router-select" id="ax-hot" name="ax-hot"><option value="hot" selected>Hot path</option><option value="cold">Cold path</option></select></div>
      <div class="router-field"><label for="ax-share">Kiểu chia sẻ</label><select class="router-select" id="ax-share" name="ax-share"><option value="pure" selected>Biến đổi thuần</option><option value="read">Đọc nhiều ghi ít</option><option value="multi">Nhiều luồng ghi</option></select></div>
      <div class="router-field"><label for="ax-trust">Biên tin cậy</label><select class="router-select" id="ax-trust" name="ax-trust"><option value="untrusted">Dữ liệu ngoài chưa xác thực</option><option value="internal" selected>Lõi nội bộ đã xác thực</option></select></div>
      <div class="router-field"><label for="ax-exec">Chế độ thực thi</label><select class="router-select" id="ax-exec" name="ax-exec"><option value="cpu" selected>CPU-bound</option><option value="io">I/O-bound</option><option value="rt">Hard real-time</option></select></div>
      <div class="router-field"><label for="ax-life">Vòng đời</label><select class="router-select" id="ax-life" name="ax-life"><option value="compile" selected>Thứ tự biết lúc compile</option><option value="runtime">Sự kiện giao thức runtime</option></select></div>
      <div class="router-field"><label for="ax-rep">Chi phí lặp</label><select class="router-select" id="ax-rep" name="ax-rep"><option value="behavior" selected>Trừu tượng hành vi</option><option value="schema">Lặp cú pháp / schema</option></select></div>
    </div>
    <div class="router-output" id="router-output" aria-live="polite"></div>
    </div>
  </div>
</section>

<section class="ts-section ts-gates-band" id="gates" aria-labelledby="ts-gates-h">
  <h2 id="ts-gates-h" class="ts-h2 ts-reveal">Kiểm chứng khoa học G0 đến G7</h2>
  <div class="ts-reveal">
  {data_table(
      ["Gate", "Giả thuyết", "Trạng thái", "Số liệu đo thực tế"],
      [
          ["G0", "Toàn vẹn workspace", "PASS", "`clippy -D warnings`: 0 cảnh báo code & manifest, 90/91 full + 88/88 fast (`gap 2.2.0` + `gap doctor` đã xác minh), `forbid(unsafe)`: 13/13 root"],
          ["G1 / H1", "Cách ly toolchain", "PASS", "Bắt sống PATH shadowing, `1.98.1`/`stable` chuẩn rustup, 9 tool LLVM, `ddmin` `E0308`: 40 xuống 4 dòng"],
          ["G2 / H2", "Sửa borrow & LSP", "PASS", "12/12 lỗi borrow thật xếp sửa cấu trúc #1, `rust-analyzer`: `let x: Vec<String>` + 248 completions, 0 orphan"],
          ["G3 / H3", "Design-as-Lints", "PASS", "`OR001`-`OR010`: 10/10 TP (TPR=1.0), 0/10 FP (FPR=0.0), dogfood 0 lỗi / 0 cảnh báo"],
          ["G4 / H4", "DST tất định", "PASS", "500 seed không thiên lệch: `skip_fsync` 477/500, `unordered_net` 497/500, replay bit-exact `BLAKE3`, `fixed` 0/500"],
          ["G5 / H5", "Silicon twin & spike", "PASS", "`skylake` + `apple-m3` `llvm-mca`. Micro-spike 0 vs 66,048 allocs, 220ns vs 18,263ns (nhanh hơn 83.01x)"],
          ["G6 / H6", "Oracle port & VC", "PASS", "`rust-anything 5.1.1` selftest 4/4 bắt lỗi, parity 8/8 vs mutant 6/8, sửa 1 byte VC bị từ chối"],
          ["G7", "GAP NGC, MCP & receipt", "PASS", "NGC 4 branch (UDS `0700`/`0600`, submit bị chặn `-32003`), MCP 6 tool (2402 B / ~600 tok), 11 Cedar policy"],
      ],
      label="Kết quả Kiểm chứng Khoa học G0-G7",
  )}
  </div>
</section>

<a class="ts-cta-band" href="learn/playground.html">
  <div class="ts-cta-top">
    <span class="ts-cta-copy">Chạy ngay sáu phòng lab trên trình duyệt hoặc nối trực tiếp với binary cục bộ.</span>
    <svg viewBox="0 0 48 48" width="48" height="48" aria-hidden="true" fill="none" stroke="currentColor" stroke-width="3.5" stroke-linecap="square"><path d="M12 36 36 12M16 12h20v20"/></svg>
  </div>
  <span class="ts-cta-word">Mở Lab</span>
</a>

<footer class="ts-footer">
  <div class="ts-footer-top">
    <div>
      <p class="ts-footer-invite">Xây dựng từ sự thật<br>của trình biên dịch.</p>
      <a class="ts-btn-mint" href="https://github.com/vnknowledge2014/omni-rust/releases/tag/v0.2.0" target="_blank" rel="noopener noreferrer">Tải v0.2.0</a>
    </div>
    <nav class="ts-footer-links" aria-label="Liên kết chân trang">
      <a href="getting-started/install.html">Cài đặt</a>
      <a href="learn/playground.html">Sân chơi</a>
      <a href="agents/agent-skill.html">Agent skill</a>
      <a href="wiki/index.html">Deep-Wiki</a>
      <a href="https://github.com/vnknowledge2014/omni-rust" target="_blank" rel="noopener noreferrer">GitHub</a>
    </nav>
  </div>
  <div class="ts-footer-legal">
    <span>Omni-Rust v0.2.0 · Apache-2.0 · 13/13 crate root không unsafe</span>
    <span><a href="../llms.txt">llms.txt</a> · <a href="../DESIGN.md">DESIGN.md</a> · <a href="../index.html" aria-label="English">English</a></span>
  </div>
  <div class="ts-footer-wordmark ts-wordmark-scale" aria-hidden="true">Omni-Rust</div>
</footer>"""


def build_pages_vi() -> dict[str, dict]:
    return {
        "home": {"custom_html": _home_hero_vi() + _home_bento_and_router_vi()},
        "install": {
            "learn_bullets": [
                "Cài đặt `omni-rust`, `omni-rustup` và `omni-rustc` chạy song song cùng `rustup` chính chủ.",
                "Triệt tiêu lỗi PATH shadowing (ví dụ Homebrew `rustc` che `~/.cargo/bin`).",
                "Mở khóa tùy chọn `beta`, `nightly` + `miri` và `kani` mà không làm nghẽn L0/L1.",
                "Kết nối Omni-Rust vào GAP v2.2.0, MCP tĩnh hoặc thư mục skill của agent.",
            ],
            "sections": [
                {
                    "id": "build-install",
                    "title": "Biên dịch và cài đặt 3 binary",
                    "html": (
                        "<p>Omni-Rust không fork <code>rustc</code>. Cài 3 binary release vào <code>~/.cargo/bin</code> bằng toolchain <code>rustup</code> chính chủ (MSRV <code>1.88.0</code>, Edition <code>2024</code>).</p>"
                        + code_block(
                            """# 1. Đưa rustup lên trước Homebrew/system rustc
export PATH="$HOME/.cargo/bin:$PATH"

# 2. Clone và cài từ source (sinh omni-rust, omni-rustup, omni-rustc)
git clone git@github.com:vnknowledge2014/omni-rust.git
cd omni-rust
cargo install --path crates/omni-rust-cli --locked --force

# 3. Kiểm tra host (CPU/SIMD, PATH shadowing, LLVM, companion tools)
omni-rustup doctor --json""",
                            "bash",
                            "Sao chép",
                        )
                    ),
                },
                {
                    "id": "optional-provers",
                    "title": "Mở khóa tùy chọn Watchdog & Formal Provers",
                    "html": (
                        "<p>Các công cụ tùy chọn chưa cài sẽ không bao giờ pass ảo: <code>omni-rust verify</code> ghi rõ trạng thái <code>SkippedToolMissing</code> hoặc <code>RequiresNightly</code> kèm hướng dẫn cài.</p>"
                        + code_block(
                            """# Mở khóa Beta Watchdog (cảnh báo sớm 6 tuần) & Miri (L2)
rustup toolchain install beta
rustup toolchain install nightly --component miri,rust-src

# Mở khóa Kani & Mutation testing (L3)
cargo install --locked kani-verifier && cargo kani setup
cargo install --locked cargo-mutants""",
                            "bash",
                            "Sao chép",
                        )
                    ),
                },
                {
                    "id": "wire-agents",
                    "title": "Gắn vào GAP v2.2.0 hoặc MCP độc lập",
                    "html": (
                        "<p>Mount 4 nhánh NGC qua <code>gap.toml</code> để dùng Cedar policy và schema 651 token, hoặc khai báo trực tiếp <code>omni-rust serve-mcp</code> (~600 token cho 6 tool tổng hợp).</p>"
                        + code_block(
                            """{
  "mcpServers": {
    "omni-rust": {
      "command": "omni-rust",
      "args": ["serve-mcp"]
    }
  }
}""",
                            "json",
                            "Sao chép",
                        )
                        + callout("Cập nhật SHA-256 sau khi rebuild", "Mỗi khi rebuild `target/release/omni-rust`, cập nhật lại trường `sha256` trong `gap.toml` bằng `shasum -a 256 target/release/omni-rust` rồi chạy `gap config check gap.toml`.", "warn")
                    ),
                },
            ],
        },
        "architecture": {
            "learn_bullets": [
                "Hiểu cách Omni-Rust tự áp dụng kiến trúc 4 vòng đồng tâm cho chính mình.",
                "Nắm quy tắc phụ thuộc một chiều do luật `OR009` kiểm soát.",
                "Khám phá toàn bộ 12 crate và vùng cách ly `unsafe` duy nhất (`omni-rust-alloc-gate`).",
            ],
            "sections": [
                {
                    "id": "four-rings",
                    "title": "4 Vòng Đồng tâm + Vùng Cách ly Unsafe",
                    "html": svg_four_rings("vi")
                    + callout("Control Plane không unsafe", "13/13 file gốc của cả 11 crate control plane bật `#![forbid(unsafe_code)]`, `#![warn(missing_docs)]` và `#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)]`.", "ok"),
                },
                {
                    "id": "ring-explorer",
                    "title": "Trình khám phá 12 Crate theo Vòng",
                    "html": """<div class="widget-panel" id="ring-explorer">
  <div class="chip-row" id="ring-chips">
    <button type="button" class="chip is-active" data-ring="all">Tất cả (12)</button>
    <button type="button" class="chip" data-ring="0">Ring 0</button>
    <button type="button" class="chip" data-ring="1">Ring 1</button>
    <button type="button" class="chip" data-ring="2">Ring 2</button>
    <button type="button" class="chip" data-ring="3">Ring 3</button>
    <button type="button" class="chip" data-ring="4">Ring 4</button>
    <button type="button" class="chip" data-ring="Q">Quarantine</button>
  </div>
  <div class="wiki-grid" id="ring-crates-grid"></div>
</div>""",
                },
            ],
        },
        "compiler-cal": {
            "learn_bullets": [
                "Tách agent khỏi biến động nội bộ `rustc_private` bằng lớp CAL 3 vòng.",
                "Ưu tiên sửa borrow theo cấu trúc thay vì `.clone()` trên 12/12 lỗi thật.",
                "Dùng `rust-analyzer` typed hole, speculative overlay, layout probe và blast-radius impact.",
            ],
            "sections": [
                {
                    "id": "cal-degradation",
                    "title": "Hạ cấp êm CAL 3 vòng",
                    "html": "<p>Agent không bao giờ đọc trực tiếp <code>TyCtxt</code> dễ vỡ. Omni-Rust xuất schema chuẩn <code>v1.0.0</code> và tự hạ cấp từ Ring 3 private shim xuống Ring 2 <code>rustc_public</code> MIR rồi Ring 1 <code>rust-analyzer</code> + JSON diagnostics.</p>"
                    + svg_cal_rings("vi"),
                },
                {
                    "id": "borrow-repairs",
                    "title": "BorrowLoanGraph & Xếp hạng Sửa không .clone()",
                    "html": data_table(
                        ["Hạng", "Chiến lược sửa", "Chi phí idiom", "Phạt"],
                        [
                            ["1", "`ScopeNarrowing` (thu hẹp NLL / reborrow)", "10", "Không"],
                            ["2", "`SplitFieldBorrow` (tách field rời rạc)", "20", "Không"],
                            ["3", "`ReturnOwnedOrTake` (`mem::take` / out-param)", "30", "Không"],
                            ["4", "`ArenaOrIndexHandle` (chỉ số / slotmap)", "40", "Không"],
                            ["5", "`CowBorrow` (sở hữu có điều kiện)", "50", "Không"],
                            ["6", "`CloneFallback` (`.clone()` chống cháy)", "95", "Bị phạt (`idiom_penalty: true`)"],
                        ],
                    )
                    + "<p>Kiểm chứng trên 12 lỗi <code>rustc 1.95.0</code> thực tế (<code>E0382</code> x2, <code>E0499</code> x2, <code>E0502</code> x2, <code>E0505</code>, <code>E0506</code>, <code>E0507</code>, <code>E0515</code>, <code>E0597</code>, <code>E0106</code>): <strong>12/12 (100%)</strong> xếp sửa cấu trúc lên trước.</p>",
                },
                {
                    "id": "lsp-speculate-layout",
                    "title": "Typed-Hole, Speculative Overlay, Layout & Impact",
                    "html": (
                        "<ul>"
                        "<li><strong>Typed-Hole Daemon:</strong> Bọc <code>rust-analyzer</code> trong RAII guard (<code>shutdown</code>/<code>exit</code> + <code>kill</code>/<code>wait</code>). Audit G2 thật trả <code>let x: Vec&lt;String&gt;</code> cùng <strong>248 completions</strong>, 0 tiến trình mồ côi.</li>"
                        "<li><strong>Speculative Overlays:</strong> Kiểm tra patch ứng viên trong thư mục tạm dùng chung <code>CARGO_TARGET_DIR</code>; <code>structural_patch</code> thắng <code>clone_patch</code> và <code>bad_patch</code> mà không sửa file gốc.</li>"
                        "<li><strong>Layout &amp; Padding:</strong> Probe <code>offset_of!</code> ổn định đo <code>Padded</code> (<code>24 B</code>, <code>14 B</code> padding) so với <code>Packed</code> (<code>16 B</code>, <code>6 B</code> padding).</li>"
                        "<li><strong>Blast-Radius Impact:</strong> BFS ngược trên <code>cargo metadata</code> khoanh vùng sửa <code>crates/omni-rust-borrow/src/lib.rs</code> xuống đúng 5 crate phụ thuộc.</li>"
                        "</ul>"
                    ),
                },
            ],
        },
        "paradigms-and-dsa": {
            "learn_bullets": [
                "Dùng vector 8 trục và ma trận phản chứng để chọn paradigm có cơ sở.",
                "Áp dụng 5 Chuỗi Luận Lý Vàng và tránh 5 Cặp Xung Khắc chết người.",
                "Khóa kiến trúc bằng luật AST `OR001`-`OR010`.",
            ],
            "sections": [
                {
                    "id": "synergy-chains",
                    "title": "Định tuyến Paradigm đa tầng",
                    "html": "<p>Hệ thống Rust mạnh không tôn giáo hóa 1 paradigm duy nhất: đặt OOP/Typestate + Capability Traits ở biên ngoài, FP + ADT + Sans-IO ở lõi nghiệp vụ, DOD + SoA + Arena ở đường nóng, và Generics + derive ở lớp keo nối.</p>"
                    + svg_synergy_chains("vi"),
                },
                {
                    "id": "anti-synergies",
                    "title": "5 Cặp Xung Khắc Chết Người bị Router chặn",
                    "html": data_table(
                        ["ID", "Tổ hợp bị cấm", "Rủi ro", "Giải pháp chuẩn Rust"],
                        [
                            ["1", "Đồ thị con trỏ OOP (`Rc<RefCell>`) x Hot path/SIMD", "Cache miss, panic borrow, chặn vector hóa", "`Vec` phẳng / SoA / Arena chỉ số"],
                            ["2", "Async executor x blocking I/O hoặc `std::sync::Mutex` qua `.await`", "Tắc worker thread, p99 tăng vọt", "Sans-IO + `spawn_blocking` / actor bounded"],
                            ["3", "Proc-macro DSL nặng x Verifier / agent loop", "Che mờ MIR/span, compile chậm", "Generics/Traits > `derive` > `macro_rules!`"],
                            ["4", "FP đệ quy sâu x Data plane thông lượng cao", "Không đảm bảo TCO, bão cấp phát", "State machine lặp + `&mut` tại chỗ"],
                            ["5", "`unsafe` rải rác x Multi-agent sinh code", "Mất bảo đảm an toàn bộ nhớ", "`#![forbid(unsafe_code)]` + crate quarantine"],
                        ],
                    ),
                },
                {
                    "id": "lint-rules",
                    "title": "Design-as-Lints (OR001-OR010): 10/10 TP, 0/10 FP",
                    "html": data_table(
                        ["Luật", "Kiểm soát", "Bắt lỗi thật (TP)", "Báo nhầm (FP)"],
                        [
                            ["`OR001`", "Cấm gọi blocking (`std::fs`, `sleep`, sync `lock`) trong `async`", "3", "0"],
                            ["`OR002`", "Cảnh báo `LinkedList`; ưu tiên `Vec` / `VecDeque` / `SmallVec`", "2", "0"],
                            ["`OR003`", "Yêu cầu bounded channel cho backpressure", "3", "0"],
                            ["`OR004`", "Bắt `.clone()` dày / `Rc<RefCell>` / `Arc<Mutex>` ở hot path", "2", "0"],
                            ["`OR005`", "Cấm `unsafe` ngoài crate quarantine", "2", "0"],
                            ["`OR006`", "Cấm `.unwrap()` / `.expect()` / `panic!()` trong code production", "3", "0"],
                            ["`OR007`", "Cấm I/O trực tiếp trong crate `*-core`", "2", "0"],
                            ["`OR008`", "Kiểm tra tương thích MSRV & Edition", "5", "0"],
                            ["`OR009`", "Khóa phân tầng phụ thuộc 4 vòng", "3", "0"],
                            ["`OR010`", "Bắt enum lớn chưa box & lãng phí padding struct", "2", "0"],
                        ],
                    )
                    + callout("Kết quả tự kiểm chứng", "Sau khi dồn `clone_penalty` và `passed` xuống cuối `SpeculativeCandidateV1`, `omni-rust lint .` đạt **0 lỗi, 0 cảnh báo, 0 info** trên cả 12 crate.", "ok"),
                },
            ],
        },
        "verification-and-silicon": {
            "learn_bullets": [
                "Vận hành thang kiểm chứng L0-L3 trung thực, không pass ảo.",
                "Bắt lỗi mất dữ liệu/đảo gói bằng DST 500 seed và replay bit-exact.",
                "Đo `llvm-mca` đa kiến trúc và tăng tốc `83.01x` không cấp phát heap.",
            ],
            "sections": [
                {
                    "id": "ladder-overview",
                    "title": "Thang L0-L3 & Chứng chỉ mật mã",
                    "html": svg_verify_silicon("vi"),
                },
                {
                    "id": "dst-audit",
                    "title": "DST 500 Seed không thiên lệch (G4)",
                    "html": "<p><code>omni-rust-dst</code> điều khiển đồng hồ ảo (<code>SimClock</code>), rớt/đảo gói/cắt mạng (<code>SimNet</code>) và mất điện/torn write (<code>SimFs</code>) từ 1 seed <code>u64</code> duy nhất. Harness hoàn toàn mù với cờ lỗi:</p>"
                    + data_table(
                        ["Kịch bản (500 seed)", "Lỗi bắt được", "Seed đầu tiên", "Kiểm chứng"],
                        [
                            ["`bug_skip_fsync_before_ack`", "477 / 500", "`1`", "Replay bit-exact BLAKE3 `1cfd5b25...de0`"],
                            ["`bug_unordered_net_apply`", "497 / 500", "`1`", "Cùng lịch anti-entropy không mất gói"],
                            ["WAL đã sửa", "0 / 500", "—", "Suite BLAKE3 `dbb5f015...d71`"],
                        ],
                    ),
                },
                {
                    "id": "silicon-twin",
                    "title": "Silicon Twin llvm-mca đa CPU & Micro-Spike 83.01x (G5)",
                    "html": data_table(
                        ["Mục tiêu / Biến thể", "Thông số đo thật"],
                        [
                            ["`x86_64-apple-darwin` / `skylake`", "`900` insns · `2000` uOps · `rthroughput 3.333` · `IPC 2.169` · SIMD `4/9`"],
                            ["`aarch64-apple-darwin` / `apple-m3`", "`800` insns · `1100` uOps · `rthroughput 2.000` · `IPC 1.309` · SIMD `7/8`"],
                            ["Biến thể A: `alloc_aos_vec`", "`66,048` allocs (`3,670,016 B`) · `type_size 48 B` · `p50 18,263 ns`"],
                            ["Biến thể B: `zero_alloc_soa_static`", "`0` allocs (`0 B`) · `type_size 9 B` · `p50 220 ns` (**nhanh hơn `83.01x`**)"],
                        ],
                    )
                    + "<p>Kiểm chứng oracle port (<strong>G6</strong>): <code>rust-anything 5.1.1</code> selftest bắt <strong>4/4</strong> lỗi cài sẵn (<code>0</code> known gap); parity Python-vs-Rust pass <strong>8/8</strong> bản sạch, từ chối <strong>6/8</strong> bản mutant (<code>9201</code> vs <code>9742</code>); receipt W3C VC v2.0 từ chối sửa 1 byte ở cả <code>credentialSubject</code> lẫn <code>proofValue</code>.</p>",
                },
            ],
        },
        "gap-and-upstream": {
            "learn_bullets": [
                "Giữ Omni-Rust gọn nhẹ qua GAP NGC không gắn chặt (`stdio://` và `0700`/`0600` `unix://`).",
                "Khóa vùng `unsafe-quarantine` và submit upstream bằng 11 Cedar policy.",
                "Đồng hành với chu kỳ 6 tuần của Rust và tuân thủ chính sách AI tháng 8/2026.",
            ],
            "sections": [
                {
                    "id": "gap-ngc-mcp",
                    "title": "GAP v2.2.0 NGC không gắn chặt & MCP tĩnh ~600 token",
                    "html": data_table(
                        ["Giao diện", "Truyền tải / Bảo mật", "Endpoint"],
                        [
                            ["GAP NGC (`gap-ngc/2.1`)", "`stdio://` (ghim SHA-256) hoặc `unix://` (`0700`/`0600`, từ chối symlink, giới hạn `16 MiB`)", "`omni_rustc`, `omni_rust_verify`, `omni_rust_silicon`, `omni_rust_upstream`"],
                            ["MCP tĩnh (`2024-11-05`)", "NDJSON stdio · **`2402 B` (~`600` token)** cố định", "`omni_rust_{toolchain,architect,compiler,verify,silicon,upstream}`"],
                            ["Cedar Policy (`11` luật)", "Default-deny · Duyệt kép cho `unsafe-quarantine` · Chặn cứng auto-PR", "`policies/omni-rust.cedar`"],
                        ],
                    ),
                },
                {
                    "id": "upstream-policy",
                    "title": "Watchdog đồng tiến hóa & Chính sách AI Rust 8/2026",
                    "html": (
                        "<p><code>omni-rustup</code> chạy kiểm tra tương thích đa toolchain (<code>matrix</code>) và gợi ý migration theo phiên bản (<code>watch --from 1.80.0 --to 1.88.0</code> → 6 công thức) mà không ghi đè tri thức MSRV cũ. "
                        "Khi gặp lỗi compiler/ICE, bộ thu gọn <code>ddmin</code> rút file <code>E0308</code> từ 40 dòng xuống còn <strong>4 dòng</strong> sau 76 vòng lặp vào <code>.omni-rust/upstream-inbox/</code>.</p>"
                        + callout("Khóa cứng con người duyệt", "Tự động mở PR/issue lên upstream bị cấm tuyệt đối (`AUTO_SUBMIT_FORBIDDEN = true`, CLI exit `3`, NGC `-32003`, MCP `isError: true`, Cedar forbid) đúng chính sách AI của rust-lang/rust (tháng 8/2026).", "warn")
                    ),
                },
            ],
        },
        "playground": {
            "custom_html": (
                '<div class="pg-workbench" id="pg-workbench">'
                '<div class="sr-only" aria-hidden="true">'
                '<span id="borrow"></span><span id="xray"></span><span id="layout"></span>'
                '<span id="dst"></span><span id="silicon"></span><span id="trust"></span>'
                '</div>'
                '<header class="pg-hero">'
                '<h1>Sân chơi Trực quan Omni-Rust</h1>'
                '<p class="pg-lead mb-0">Xem đồ thị borrow, lint AST trực tiếp, thước byte 64B, DST 500 seed, llvm-mca và chữ ký W3C.</p>'
                '</header>'
                '<div id="pg-engine-bar" class="pg-engine-bar" aria-live="polite"></div>'
                '<div id="pg-tablist" class="tablist pg-tablist" role="tablist" aria-label="6 Phòng Lab Trực quan Omni-Rust"></div>'
                '<section id="pg-stage" class="pg-stage" aria-live="polite"></section>'
                '</div>'
            ),
        },
        "primers": {
            "learn_bullets": [
                "Đi từng bước qua 4 mô phỏng SVG: sửa borrow, tái lập DST 500 seed, `llvm-mca` đa CPU và chặn giả mạo VC.",
                "Bấm vào từng node trên sơ đồ để xem JSON và bằng chứng wire thực tế.",
            ],
            "sections": [
                {
                    "id": "primer-stage",
                    "title": "4 Mô phỏng Trực quan Tương tác",
                    "html": '<div id="primer-stage-root" class="primer-stage widget-panel"></div>',
                },
            ],
        },
        "tour": {
            "learn_bullets": [
                "Thực hành 8 bài học từ `omni-rustup doctor` tới xác minh receipt offline.",
                "So sánh `JSON Phản hồi`, `Dấu vết thực thi` và `Kết quả kiểm tra` qua các tab WAI-ARIA.",
            ],
            "sections": [
                {
                    "id": "tour-sandbox",
                    "title": "Sandbox Tour Tương tác 8 Bài",
                    "html": '<div id="tour-workspace" class="tour-workspace"></div>',
                },
            ],
        },
        "agent-skill": {
            "learn_bullets": [
                "Tải gói `omni-rust.zip` tương thích `agentskills.io`.",
                "Xem trực tiếp `SKILL.md` và copy lệnh cài đặt vào agent của bạn.",
            ],
            "sections": [
                {
                    "id": "skill-hub",
                    "title": "Tải & Cài Omni-Rust Skill",
                    "html": """<div id="skill-download-hub" class="skill-hub-box">
  <div class="skill-hub-stats">
    <div class="kpi-item"><span class="kpi-val">1 + 4</span><span class="kpi-label">SKILL.md + playbooks</span></div>
    <div class="kpi-item"><span class="kpi-val">10/10</span><span class="kpi-label">OR001-OR010 TPR</span></div>
    <div class="kpi-item"><span class="kpi-val">~600 tok</span><span class="kpi-label">Ngân sách MCP</span></div>
    <div class="kpi-item"><span class="kpi-val">Apache-2.0</span><span class="kpi-label">Mã nguồn mở</span></div>
  </div>
  <div class="cta-row mb-0">
    <a class="btn btn-primary" href="../../skills/omni-rust.zip" download>Tải omni-rust.zip</a>
    <a class="btn" href="../../skills/omni-rust/SKILL.md">Mở raw SKILL.md</a>
  </div>
</div>"""
                    + code_block(
                        """mkdir -p ~/.agents/skills
unzip -o omni-rust.zip -d ~/.agents/skills/
# Hoặc copy thẳng từ repo:
cp -R skills/omni-rust ~/.agents/skills/omni-rust""",
                        "bash",
                        "Sao chép",
                    ),
                },
                {
                    "id": "skill-preview",
                    "title": "Xem trước SKILL.md",
                    "html": '<div id="skill-md-preview" class="code-wrap"><div class="code-head"><span>skills/omni-rust/SKILL.md</span><button type="button" class="copy-btn" data-copy>Sao chép</button></div><pre class="code-pre-capped"><code>__SKILL_MD_PREVIEW__</code></pre></div>',
                },
            ],
        },
        "wiki": {
            "learn_bullets": [
                "Lọc nhanh 12 crate, 10 luật `OR001`-`OR010`, 19 tính năng Rust theo phiên bản và 8 gate kiểm chứng.",
                "Bấm node trên đồ thị tri thức SVG để thu hẹp danh sách ngay lập tức.",
            ],
            "sections": [
                {
                    "id": "knowledge-graph",
                    "title": "Đồ thị Tri thức & Tra cứu Tương tác",
                    "html": """<div class="widget-panel">
  <div class="diagram-scroll">
    <svg id="wiki-graph-svg" viewBox="0 0 820 120" width="820" height="120" role="img" aria-label="Bộ lọc chủ đề Deep-Wiki Omni-Rust" font-family="Geist, system-ui, sans-serif">
      <title>Bộ lọc chủ đề Wiki Omni-Rust</title>
      <desc>Các node tương tác lọc crate, luật lint, catalog phiên bản và gate audit.</desc>
      <line x1="120" y1="60" x2="700" y2="60" stroke="var(--border)" stroke-width="2"/>
      <g class="wiki-node" data-wiki-topic="all" tabindex="0" role="button" aria-label="Hiện tất cả" style="cursor:pointer"><rect x="20" y="34" width="120" height="52" rx="8" fill="var(--accent-soft)" stroke="var(--accent)" stroke-width="2"/><text x="80" y="65" text-anchor="middle" fill="var(--accent)" font-size="12.5" font-weight="700">Tất cả (49)</text></g>
      <g class="wiki-node" data-wiki-topic="crate" tabindex="0" role="button" aria-label="Lọc crate" style="cursor:pointer"><rect x="175" y="34" width="130" height="52" rx="8" fill="var(--surface-alt)" stroke="var(--border)" stroke-width="1.5"/><text x="240" y="65" text-anchor="middle" fill="var(--text)" font-size="12.5" font-weight="700">Crates (12)</text></g>
      <g class="wiki-node" data-wiki-topic="lint" tabindex="0" role="button" aria-label="Lọc lint" style="cursor:pointer"><rect x="340" y="34" width="130" height="52" rx="8" fill="var(--surface-alt)" stroke="var(--border)" stroke-width="1.5"/><text x="405" y="65" text-anchor="middle" fill="var(--text)" font-size="12.5" font-weight="700">Lints (10)</text></g>
      <g class="wiki-node" data-wiki-topic="version" tabindex="0" role="button" aria-label="Lọc phiên bản Rust" style="cursor:pointer"><rect x="505" y="34" width="140" height="52" rx="8" fill="var(--surface-alt)" stroke="var(--border)" stroke-width="1.5"/><text x="575" y="65" text-anchor="middle" fill="var(--text)" font-size="12.5" font-weight="700">Catalog (19)</text></g>
      <g class="wiki-node" data-wiki-topic="gate" tabindex="0" role="button" aria-label="Lọc gate kiểm chứng" style="cursor:pointer"><rect x="680" y="34" width="120" height="52" rx="8" fill="var(--surface-alt)" stroke="var(--border)" stroke-width="1.5"/><text x="740" y="65" text-anchor="middle" fill="var(--text)" font-size="12.5" font-weight="700">Gates (8)</text></g>
    </svg>
  </div>
  <div class="chip-row" id="wiki-topic-chips" aria-label="Lọc danh mục wiki">
    <button type="button" class="chip is-active" data-wiki-topic="all">Tất cả (49)</button>
    <button type="button" class="chip" data-wiki-topic="crate">Crates (12)</button>
    <button type="button" class="chip" data-wiki-topic="lint">Lints (10)</button>
    <button type="button" class="chip" data-wiki-topic="version">Catalog (19)</button>
    <button type="button" class="chip" data-wiki-topic="gate">Gates (8)</button>
  </div>
  <div class="wiki-toolbar">
    <label for="wiki-filter-input" class="sr-only">Lọc mục wiki</label>
    <input id="wiki-filter-input" class="filter-input" type="search" placeholder="Lọc crate, OR001-OR010, MSRV 1.80, G5, llvm-mca...">
    <span id="wiki-count" class="badge" aria-live="polite">49 / 49</span>
  </div>
  <div id="wiki-concept-grid" class="wiki-grid"></div>
</div>""",
                },
            ],
        },
        "cli-and-audit": {
            "learn_bullets": [
                "Tra cứu toàn bộ lệnh con của `omni-rust`, `omni-rustup` và `omni-rustc`.",
                "Tái lập toàn bộ audit khoa học `G0`-`G7` bằng một lệnh duy nhất.",
            ],
            "sections": [
                {
                    "id": "cli-matrix",
                    "title": "Bảng lệnh 3 binary",
                    "html": data_table(
                        ["Binary", "Lệnh con", "Đầu ra"],
                        [
                            ["`omni-rustup`", "`doctor`, `resolve [--msrv|--channel]`, `matrix`, `watch --from --to`, `upstream {draft,submit}`", "Hỗ trợ `--json`; `submit` luôn exit `3`"],
                            ["`omni-rustc`", "`check`, `borrow`, `hole`, `speculate`, `mir`, `layout`, `impact`", "`--json` chuẩn `v1.0.0`"],
                            ["`omni-rust`", "Toàn bộ lệnh trên + `arch`, `lint`, `verify`, `dst`, `silicon {inspect,spike}`, `port {selftest,branches}`, `receipt verify`, `serve-ngc`, `serve-mcp`", "Exit `0` ok / `3` bị chặn policy"],
                        ],
                    ),
                },
                {
                    "id": "reproduce-audit",
                    "title": "Tái lập Gate G0-G7 trên máy của bạn",
                    "html": code_block(
                        """# Audit nhanh (88/88 nextest + clippy + quét safety + GAP check + verify receipt)
./scripts/run_full_audit.sh --fast

# Audit đầy đủ (91 test gồm cả rust-anything, rust-analyzer, llvm-mca spike thật)
./scripts/run_full_audit.sh --full

# Kiểm tra GAP mount & 11 Cedar policy
gap config check gap.toml
gap doctor --config gap.toml
gap policy check --schema ../GraphProtocol/policies/schema.cedarschema --policy policies/omni-rust.cedar""",
                        "bash",
                        "Sao chép",
                    ),
                },
            ],
        },
    }
