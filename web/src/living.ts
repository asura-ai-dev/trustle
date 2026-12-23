import type { Model } from "./diagram";
import { esc } from "./escape";
import type { Difference } from "./options";
import { drawDiagram, compact } from "./living-diagram";
import { playback, type Flow } from "./playback";

type Status = { label: string; detail: string; tone: string };
type Version = {
  v: number;
  title: string;
  date: string;
  summary: string;
  model: Model;
  checkStatus: Status & { passed: boolean };
  proofStatus: Status & { proved: boolean; needsAttention: boolean };
  statesChecked: number;
  provedInThisVersion: boolean;
  verified: string[];
  notVerified: string[];
  diff: Difference | null;
  diffTitle: string;
  diffNotes: string[];
  promises: {
    id: string;
    text: string;
    related_states: string[];
    related_transitions: number[];
  }[];
  flows: Flow[];
};
type Design = {
  id: string;
  slug: string;
  title: string;
  subtitle: string;
  tone: string;
  workingNote: string | null;
  versions: Version[];
};
declare global {
  interface Window {
    __TRUSTLE_LIVING_DATA__: {
      meta: { title: string; repo: string };
      designs: Design[];
    };
  }
}
const { meta, designs } = window.__TRUSTLE_LIVING_DATA__;
const byId = (id: string) => document.getElementById(id)!;
const select = byId("versionSelect") as HTMLSelectElement;
const diff = byId("diffToggle") as HTMLInputElement;
const wrap = byId("svgWrap");
const play = playback();
const tip = byId("floatingTip");
const hideTip = () => tip.classList.remove("visible");
const list = (id: string, items: string[]) =>
  (byId(id).innerHTML = items.map((s) => `<li>${esc(s)}</li>`).join(""));

function initTheme() {
  const key = "trustle-living-theme";
  const button = byId("themeBtn");
  const root = document.documentElement;
  const url = new URL(location.href);
  const valid = (v: string | null) => v === "light" || v === "dark";
  let fixed = valid(url.searchParams.get("theme"));
  try {
    fixed ||= valid(localStorage.getItem(key));
  } catch {}
  function apply(dark: boolean) {
    root.dataset.theme = root.style.colorScheme = dark ? "dark" : "light";
    button.textContent = dark ? "ライト" : "ダーク";
    button.setAttribute("aria-pressed", String(dark));
  }
  apply(root.dataset.theme === "dark");
  matchMedia("(prefers-color-scheme: dark)").addEventListener("change", (e) => {
    if (!fixed) apply(e.matches);
  });
  button.onclick = () => {
    fixed = true;
    apply(root.dataset.theme !== "dark");
    try {
      localStorage.setItem(key, root.dataset.theme!);
    } catch {}
    const current = new URL(location.href);
    if (current.protocol !== "file:" && current.searchParams.has("theme")) {
      current.searchParams.set("theme", root.dataset.theme!);
      history.replaceState(null, "", current);
    }
  };
}

const dot = (tone: string) =>
  `<span class="dot dot-${tone === "ok" ? "ok" : tone === "neutral" ? "muted" : "warn"}" aria-hidden="true"></span>`;
function masthead() {
  const total = designs.length;
  const latest = designs.map((d) => d.versions[0]);
  const passed = latest.filter((v) => v.checkStatus.passed).length;
  const proved = latest.filter((v) => v.proofStatus.proved).length;
  const pending = latest.filter(
    (v) => !v.checkStatus.passed || v.proofStatus.needsAttention,
  ).length;
  const check =
    passed === total
      ? `全 ${total} 設計 抜け道なし`
      : `全 ${total} 設計中 ${passed} 件 抜け道なし`;
  document.title = [meta.title, meta.repo].filter(Boolean).join(" — ");
  document.querySelector(".brand-title")!.textContent = meta.title;
  byId("repo").textContent = meta.repo;
  document.querySelector(".global-status")!.innerHTML = total
    ? `${dot(passed === total ? "ok" : "warn")}<span>${check} · Rattle 証明 ${proved}/${total}${pending ? ` <span class="attention">· 要確認 ${pending}</span>` : ""}</span>`
    : "";
  for (const d of designs) {
    const btn = document.createElement("button");
    btn.className = "tab-item";
    btn.setAttribute("role", "tab");
    btn.title = d.subtitle;
    btn.innerHTML = `${dot(d.tone)}<span>${esc(d.id)} ${esc(d.title)}</span>`;
    btn.onclick = () => show(d);
    byId("designTabs").append(btn);
  }
}

function show(d: Design, v = d.versions[0], navigate = true) {
  if (navigate && location.protocol !== "file:") {
    const path =
      "/d/" +
      encodeURIComponent(d.slug) +
      (v === d.versions[0] ? "" : "/v/" + v.v);
    history.replaceState(null, "", path + location.search);
  }
  document.querySelectorAll<HTMLElement>(".tab-item").forEach((btn, i) => {
    btn.setAttribute("aria-selected", String(d === designs[i]));
    if (d === designs[i]) {
      const nav = byId("designTabs");
      nav.scrollLeft =
        btn.offsetLeft -
        nav.offsetLeft -
        (nav.clientWidth - btn.offsetWidth) / 2;
    }
  });
  byId("pastBanner").classList.toggle("visible", v !== d.versions[0]);
  byId("pastBannerText").textContent =
    `過去版 v${v.v}（${v.date}）を表示しています。最新版は v${d.versions[0].v} です。`;
  byId("backLatestBtn").onclick = () => show(d);
  byId("designTitle").textContent = v.title;
  byId("designMeta").innerHTML = `
    <span class="meta-unit">${dot(v.checkStatus.tone)}${v.checkStatus.passed ? "検査合格" : esc(v.checkStatus.label)}</span>
    <span class="meta-unit">${dot(v.proofStatus.tone)}${v.proofStatus.label === "未証明" ? "Rattle 未証明" : esc(v.proofStatus.label)}</span>
    <span class="meta-unit">${esc(String(v.statesChecked))} 通り確認</span>
    ${d.workingNote ? `<span class="attention">${esc(d.workingNote)}</span>` : ""}`;
  select.replaceChildren(
    ...d.versions.map(
      (it, i) =>
        new Option(`v${it.v}（${i ? "過去版" : "最新"}）`, String(it.v)),
    ),
  );
  select.value = String(v.v);
  select.onchange = () => show(d, d.versions[select.selectedIndex]);
  diff.disabled = !v.diff;
  diff.checked = false;
  byId("diffToggleWrap").classList.toggle("disabled", !v.diff);
  byId("diffLabel").textContent = v.diff
    ? "前回との違いを重ねる"
    : "最初の版（差分なし）";
  byId("diffNotesTitle").textContent =
    v.diffTitle + "（太線は追加・変更、破線は廃止）";
  list("diffNotesList", v.diffNotes);
  list("verifiedList", [
    ...v.verified,
    ...(v.checkStatus.passed ? [] : [v.checkStatus.detail]),
    v.proofStatus.detail,
  ]);
  list("unverifiedList", v.notVerified);
  list(
    "reachableList",
    v.model.reachables.map((r) => r.label),
  );
  byId("historyList").innerHTML = d.versions
    .map(
      (it) => `
    <div class="ed-history-row">
      <button class="ed-ver-link">v${it.v}</button>
      <span style="color:var(--ink-3)">${esc(it.date)}</span>
      <span>${esc(it.summary ?? "")}${it === v ? "（表示中）" : ""}</span>
      ${it.provedInThisVersion ? "<span>この版で証明済み</span>" : ""}
    </div>`,
    )
    .join("");
  document
    .querySelectorAll<HTMLButtonElement>(".ed-ver-link")
    .forEach((btn, i) => (btn.onclick = () => show(d, d.versions[i])));
  byId("promiseCount").textContent =
    `${v.promises.length} 条${v.checkStatus.passed ? "すべて確認済" : ""} · 触れると図の該当箇所が光ります`;
  byId("promiseList").innerHTML = v.promises
    .map(
      (p, i) => `
    <li class="article-item">
      <button type="button" class="promise-btn" aria-pressed="false">
        <span class="article-index">${i + 1}.</span>
        <span>${esc(p.text)}</span>
        <span class="promise-cue">図で見る</span>
      </button>
    </li>`,
    )
    .join("");
  compact.onchange = diff.onchange = () => renderPlate(d, v);
  renderPlate(d, v);
}

function renderPlate(d: Design, v: Version) {
  hideTip();
  const compare = diff.checked ? v.diff : null;
  byId("diffNotes").classList.toggle("visible", !!compare);
  byId("plateTitle").textContent = compare
    ? `前回（v${v.v - 1}）との違いを重ねた流れ図`
    : "状態の移り変わり";
  const states = drawDiagram(
    wrap,
    v.model,
    compare,
    d.versions.find((it) => it.v === v.v - 1)?.model,
  );
  const svg = byId("diagramSvg");
  const buttons = document.querySelectorAll<HTMLButtonElement>(".promise-btn");
  let pinned: number | null = null;
  let active: SVGGElement | null = null;
  const inspector = byId("inspectorLine");
  function inspect(s?: Model["states"][number]) {
    if (!s) {
      inspector.textContent =
        "状態の箱を選ぶと、対応するファイル名と補足がここに表示されます。";
      return;
    }
    const file = s.files?.length
      ? s.files.join(" ・ ")
      : `${d.subtitle}:${s.span.line}`;
    const note =
      s.note ||
      (s.terminal
        ? "終了状態"
        : s.id === v.model.initial
          ? "開始状態"
          : "途中の状態");
    byId("tipTitle").textContent = s.label;
    byId("tipFile").textContent = file;
    byId("tipNote").textContent = note;
    inspector.innerHTML = `<span class="fn-state">${esc(s.label)}</span><span class="fn-file">${esc(file)}</span><span>${esc(note)}</span>`;
  }
  inspect();
  svg.querySelectorAll<SVGGElement>(".svg-node").forEach((g, i) => {
    const showTip = () => {
      inspect(states[i]);
      tip.classList.add("visible");
      const r = g.getBoundingClientRect();
      tip.style.left =
        Math.max(
          10,
          Math.min(
            innerWidth - tip.offsetWidth - 10,
            r.left + (r.width - tip.offsetWidth) / 2,
          ),
        ) + "px";
      tip.style.top =
        Math.max(
          10,
          r.bottom + tip.offsetHeight + 20 < innerHeight
            ? r.bottom + 10
            : r.top - tip.offsetHeight - 10,
        ) + "px";
    };
    g.onpointerenter = (e) => {
      if (e.pointerType !== "touch") showTip();
    };
    g.onpointerleave = (e) => {
      if (e.pointerType !== "touch") hideTip();
    };
    g.onfocus = showTip;
    g.onblur = hideTip;
    const choose = () => {
      if (play.pause()) {
        showTip();
        return;
      }
      active?.classList.remove("is-active");
      active = active === g ? null : g;
      if (active) {
        active.classList.add("is-active");
        showTip();
      } else {
        hideTip();
        inspect();
      }
    };
    g.onclick = choose;
    g.onkeydown = (e) => {
      if (e.key === "Enter" || e.key === " ") {
        e.preventDefault();
        choose();
      }
    };
  });

  function highlight(index: number | null) {
    const p = index === null ? null : v.promises[index];
    buttons.forEach((btn, i) => {
      btn.classList.toggle("is-active", i === index);
      btn.setAttribute("aria-pressed", String(i === pinned));
    });
    const common =
      p && !p.related_states.length && !p.related_transitions.length;
    byId("highlightStatus").classList.toggle("visible", !!p);
    byId("highlightStatusText").textContent =
      index === null
        ? ""
        : common
          ? "全状態で共通の約束です"
          : `約束 ${index + 1} に関係する箇所を表示中`;
    byId("highlightClearBtn").hidden = pinned === null;
    byId("plateHint").hidden = !!p;
    svg.classList.toggle("is-highlighting", !!p && !common);
    svg
      .querySelectorAll<SVGGElement>(".svg-node,.svg-edge,.svg-caption")
      .forEach((g) => {
        const linked =
          !!p &&
          (g.dataset.node !== undefined
            ? p.related_states.includes(g.dataset.node)
            : p.related_transitions.includes(Number(g.dataset.edge)));
        g.classList.toggle("is-linked", linked);
        g.classList.toggle("is-dimmed", !!p && !common && !linked);
      });
    play.hold(!!p);
  }
  const clear = () => {
    pinned = null;
    highlight(null);
  };
  buttons.forEach((btn, i) => {
    btn.onpointerenter = (e) => {
      if (e.pointerType !== "touch") highlight(i);
    };
    btn.onpointerleave = (e) => {
      if (e.pointerType !== "touch") highlight(pinned);
    };
    btn.onfocus = () => highlight(i);
    btn.onblur = () => highlight(pinned);
    btn.onclick = () => {
      play.end();
      pinned = pinned === i ? null : i;
      highlight(pinned);
      if (pinned !== null && matchMedia("(pointer: coarse)").matches)
        byId("plateTitle")
          .closest("figure")!
          .scrollIntoView({ block: "nearest" });
    };
  });
  byId("highlightClearBtn").onclick = clear;
  play.reset(v.flows, () => {
    clear();
    active?.classList.remove("is-active");
    active = null;
    hideTip();
    inspect();
    if (diff.checked) {
      diff.checked = false;
      renderPlate(d, v);
    }
  });
  clear();
}

initTheme();
masthead();
document.addEventListener("click", (e) => {
  if (!(e.target instanceof Element && e.target.closest(".svg-node")))
    hideTip();
});
document.addEventListener("scroll", hideTip, true);
document.addEventListener("keydown", (e) => {
  if (e.key === "Escape") {
    hideTip();
    byId("highlightClearBtn").click();
  }
});
if (designs.length) {
  const route = location.pathname.split("/");
  const design =
    designs.find((d) => encodeURIComponent(d.slug) === route[2]) ?? designs[0];
  show(
    design,
    design.versions.find((v) => v.v === Number(route[4])),
    false,
  );
} else
  document.querySelector("main")!.textContent =
    "確定した設計はまだありません。";
