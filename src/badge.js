// This badge contains no page data, analytics, or external requests.
(() => {
  if (window.top !== window || !/^https?:$/.test(location.protocol)) return;

  const mount = () => {
    if (document.getElementById("servo-rust-browser-credit")) return;
    const host = document.createElement("div");
    host.id = "servo-rust-browser-credit";
    host.style.cssText =
      "all:initial!important;position:fixed!important;right:16px!important;" +
      "bottom:16px!important;z-index:2147483647!important;pointer-events:none!important;";
    const shadow = host.attachShadow({ mode: "closed" });
    shadow.innerHTML = `
      <style>
        .badge {
          display: flex;
          align-items: center;
          gap: 10px;
          padding: 9px 13px;
          border: 1px solid rgba(255,255,255,.16);
          border-radius: 12px;
          background: #111827;
          box-shadow: 0 6px 22px rgba(0,0,0,.24);
          color: #f9fafb;
          font: 600 12px/1.35 system-ui, sans-serif;
          letter-spacing: .01em;
        }
        .mark {
          width: 9px;
          height: 9px;
          border-radius: 50%;
          background: #f59e0b;
          box-shadow: 0 0 0 3px rgba(245,158,11,.16);
        }
        small { display: block; color: #a9b5c5; font: 500 10px/1.3 system-ui, sans-serif; }
      </style>
      <div class="badge" aria-label="Project by: Vinicius Fattobene">
        <span class="mark"></span>
        <span>Servo Rust Browser<small>Project by: Vinicius Fattobene</small></span>
      </div>`;
    document.documentElement.appendChild(host);
  };

  if (document.readyState === "loading") {
    document.addEventListener("DOMContentLoaded", mount, { once: true });
  } else {
    mount();
  }
})();
