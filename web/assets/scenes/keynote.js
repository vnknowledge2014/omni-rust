/* Omni-Rust Sticky Keynote Scroll Scene (GSAP 3.15 + ScrollTrigger + Stage.js) */
(() => {
  "use strict";
  window.Scenes = window.Scenes || {};

  window.Scenes["keynote-reveal"] = (root, opts = {}) => {
    const hold = typeof opts.hold === "number" ? opts.hold : 2.2;
    if (!window.Stage) return null;
    return window.Stage.scene(root, {
      hold,
      scrub: 0.4,
      beats: 3,
      phone: "rest",
      build(tl, ctx) {
        const frame = root.querySelector(".ts-kn-frame");
        const beats = ctx.q(".ts-kn-beat");
        const bars = ctx.q(".ts-kn-bar");
        if (frame) {
          tl.fromTo(
            frame,
            { scale: 0.92, opacity: 0.94 },
            { scale: 1, opacity: 1, duration: 0.28, ease: "power2.out" },
            0
          );
        }
        if (beats[0]) {
          tl.fromTo(beats[0], { opacity: 1, y: 0 }, { opacity: 0, y: -18, duration: 0.1 }, 0.23);
        }
        if (beats[1]) {
          tl.fromTo(beats[1], { opacity: 0, y: 18 }, { opacity: 1, y: 0, duration: 0.1 }, 0.34);
          tl.to(beats[1], { opacity: 0, y: -18, duration: 0.1 }, 0.59);
        }
        if (beats[2]) {
          tl.fromTo(beats[2], { opacity: 0, y: 18 }, { opacity: 1, y: 0, duration: 0.1 }, 0.70);
        }
        if (bars.length === 3) {
          tl.fromTo(bars[0], { scaleX: 0.3 }, { scaleX: 1, duration: 0.3 }, 0);
          tl.fromTo(bars[1], { scaleX: 0 }, { scaleX: 1, duration: 0.32 }, 0.33);
          tl.fromTo(bars[2], { scaleX: 0 }, { scaleX: 1, duration: 0.34 }, 0.66);
        }
      },
      rest(ctx) {
        ctx.q(".ts-kn-beat").forEach((el) => {
          el.style.opacity = "1";
          el.style.transform = "none";
        });
      },
    });
  };
})();
