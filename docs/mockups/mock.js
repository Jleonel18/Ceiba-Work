// Mockup chrome only: switch the states of a screen from the bar at the
// foot, or with ?s=<state> in the address (for screenshots).
const SPIN = '<svg class="spin" viewBox="0 0 14 14" fill="none" stroke="#fff" stroke-width="2" aria-hidden="true"><path d="M7 1.5a5.5 5.5 0 1 1-5.5 5.5"/></svg>';
function mock(render) {
  const bar = document.querySelector(".mock");
  const show = (s) => {
    for (const b of bar.querySelectorAll("button")) b.setAttribute("aria-pressed", String(b.dataset.s === s));
    render(s);
  };
  bar.addEventListener("click", (e) => { if (e.target.dataset.s) show(e.target.dataset.s); });
  const params = new URLSearchParams(location.search);
  if (params.has("shot")) document.body.classList.add("shot");
  show(params.get("s") || bar.querySelector("button").dataset.s);
}
// A notice into #notice (or `where`): [dot, title, detail] or null.
function notice(n, where = "notice") {
  const box = document.getElementById(where);
  box.innerHTML = n ? `<div class="notice" role="alert"><i class="dot ${n[0]}"></i><span><b>${n[1]}</b>${n[2]}</span></div>` : "";
}
// The main button of the screen (#submit) while a request is on its way.
function sending(on, label, id = "submit") {
  const b = document.getElementById(id);
  if (!b.dataset.idle) b.dataset.idle = b.innerHTML;
  if (on) { b.setAttribute("aria-disabled", "true"); b.innerHTML = SPIN + label; }
  else { b.removeAttribute("aria-disabled"); b.innerHTML = b.dataset.idle; }
}
