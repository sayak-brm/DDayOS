"use strict";
// Dark is the default. The choice is kept by this browser only.
(() => {
  const root = document.documentElement; let saved = null;
  try { saved = localStorage.getItem("ddayos-theme"); } catch {}
  const set = t => { root.dataset.theme = t; document.querySelectorAll("[data-theme-button]").forEach(b => { const n = t === "dark" ? "Light" : "Dark"; (b.querySelector("span") || b).textContent = n; b.setAttribute("aria-label", `Switch to ${n.toLowerCase()} mode`); }); dispatchEvent(new CustomEvent("themechange", { detail: t })); };
  root.dataset.theme = saved === "light" ? "light" : "dark";
  addEventListener("DOMContentLoaded", () => {
    set(root.dataset.theme);
    document.querySelectorAll("[data-theme-button]").forEach(b => b.addEventListener("click", () => { const t = root.dataset.theme === "dark" ? "light" : "dark"; try { localStorage.setItem("ddayos-theme", t); } catch {} set(t); }));
  });
})();
