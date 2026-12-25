// This badge contains no page data, analytics, or external requests.
(() => {
  if (window.top !== window || !/^https?:$/.test(location.protocol)) return;

  const mount = () => {
    if (document.getElementById("servo-rust-browser-credit")) return;
    const host = document.createElement("div");
    host.id = "servo-rust-browser-credit";
    host.style.cssText =
      "all:initial!important;position:fixed!important;right:10px!important;" +
      "bottom:10px!important;z-index:2147483647!important;pointer-events:none!important;";
    const shadow = host.attachShadow({ mode: "closed" });
    shadow.innerHTML = `<style>
      .badge {
        padding: 6px 9px;
        border-radius: 8px;
        background: rgba(17, 24, 39, .88);
        color: #fff;
        font: 600 11px/1.3 system-ui, sans-serif;
        white-space: nowrap;
      }
    </style>
    <div class="badge" aria-label="Project by: Vinicius Fattobene">Project by: Vinicius Fattobene</div>`;
    document.documentElement.appendChild(host);
  };

  if (document.readyState === "loading") {
    document.addEventListener("DOMContentLoaded", mount, { once: true });
  } else {
    mount();
  }
})();
