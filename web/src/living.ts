import { t, preferences, count } from "./i18n";
import { scope, diagnostic } from "./report";
import type { Diagnostic } from "./transport";
import type { Model } from "./diagram";
import { esc } from "./escape";
import type { Difference } from "./options";
import { drawDiagram, compact } from "./living-diagram";
import { playback, type Flow } from "./playback";

type Status = { status: string; label: string; detail: string; tone: string };
type Version = {
  v: number;
  title: string;
  date: string;
  summary: string;
  note?: string;
  model: Model;
  checkStatus: Status & { passed: boolean; diagnostics: Diagnostic[] };
  proofStatus: Status & {
    proved: boolean;
    lastVersion?: number;
    needsAttention: boolean;
  };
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
  working: string;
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

function proofText(v: Version) {
  switch (v.proofStatus.status) {
    case "past":
      return [
        "Previous version",
        "See version history for the proof record at that time.",
      ];
    case "proved":
      return ["Proved by Rattle", `Rattle proved the invariants for v${v.v}.`];
    case "stale":
      return [
        "New proof needed",
        `The design has changed since the proof for v${v.proofStatus.lastVersion}.`,
      ];
    case "failed":
      return ["Proof failed", "Review the invariants."];
    case "simulated":
      return [
        "Simulation only",
        "The simulation did not prove the invariants.",
      ];
    default:
      return ["No Rattle proof", "No proof is on record for this design."];
  }
}
function checkText(v: Version) {
  return v.checkStatus.passed
    ? t("検査合格", "Passed")
    : t(
        v.checkStatus.label,
        v.checkStatus.status === "warning" ? "Warnings" : "Incomplete check",
      );
}
let current: Design, version: Version;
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
  const checkJa =
    passed === total
      ? `全 ${total} 設計 抜け道なし`
      : `全 ${total} 設計中 ${passed} 件 抜け道なし`;
  const check = t(
    checkJa,
    passed === total
      ? total === 1
        ? "1 design passed"
        : `All ${total} designs passed`
      : `${passed} of ${count(total, "design")} passed`,
  );
  const title =
    meta.title === "Trustle 設計手帖"
      ? t(meta.title, "Trustle Notebook")
      : meta.title;
  document.title = [title, meta.repo].filter(Boolean).join(" — ");
  document.querySelector(".brand-title")!.textContent = title;
  byId("repo").textContent = meta.repo;
  document.querySelector(".global-status")!.innerHTML = total
    ? `${dot(passed === total ? "ok" : "warn")}<span>${check} · ${t("Rattle 証明", "Rattle proved")} ${proved}/${total}${pending ? ` <span class="attention">· ${t(`要確認 ${pending}`, `${pending} to review`)}</span>` : ""}</span>`
    : "";
  byId("designTabs").replaceChildren();
  for (const d of designs) {
    const btn = document.createElement("button");
    btn.className = "tab-item";
    btn.setAttribute("role", "tab");
    btn.title = t(
      d.subtitle,
      [d.subtitle, checkText(d.versions[0]), proofText(d.versions[0])[0]].join(
        " · ",
      ),
    );
    btn.innerHTML = `${dot(d.tone)}<span>${esc(d.id)} ${esc(d.title)}</span>`;
    btn.onclick = () => show(d);
    byId("designTabs").append(btn);
  }
}

function show(d: Design, v = d.versions[0], navigate = true) {
  current = d;
  version = v;
  const [proofLabel, detail] = proofText(v);
  const working =
    d.working === "missing"
      ? "File missing"
      : d.working === "pending"
        ? "Pending review"
        : "Unpublished changes";
  const checked = scope(
    v.statesChecked,
    v.promises.length,
    v.checkStatus.diagnostics ?? [],
    v.checkStatus.status,
    v.proofStatus.proved,
  );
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
  byId("pastBannerText").textContent = t(
    `過去版 v${v.v}（${v.date}）を表示しています。最新版は v${d.versions[0].v} です。`,
    `Viewing v${v.v} (${v.date}). The latest version is v${d.versions[0].v}.`,
  );
  byId("backLatestBtn").onclick = () => show(d);
  byId("designTitle").textContent = v.title;
  byId("designMeta").innerHTML = `
    <span class="meta-unit">${dot(v.checkStatus.tone)}${esc(checkText(v))}</span>
    <span class="meta-unit">${dot(v.proofStatus.tone)}${esc(t(v.proofStatus.label === "未証明" ? "Rattle 未証明" : v.proofStatus.label, proofLabel))}</span>
    <span class="meta-unit">${esc(t(`${v.statesChecked} 通り確認`, `${count(v.statesChecked, "combination")} checked`))}</span>
    ${d.workingNote ? `<span class="attention">${esc(t(d.workingNote, working))}</span>` : ""}`;
  select.replaceChildren(
    ...d.versions.map(
      (it, i) =>
        new Option(
          t(
            `v${it.v}（${i ? "過去版" : "最新"}）`,
            `v${it.v} (${i ? "Previous version" : "Latest"})`,
          ),
          String(it.v),
        ),
    ),
  );
  select.value = String(v.v);
  select.onchange = () => show(d, d.versions[select.selectedIndex]);
  diff.disabled = !v.diff;
  diff.checked = false;
  byId("diffToggleWrap").classList.toggle("disabled", !v.diff);
  byId("diffLabel").textContent = v.diff
    ? t("前回との違いを重ねる", "Overlay diff")
    : t("最初の版（差分なし）", "First version (no diff)");
  byId("diffNotesTitle").textContent = t(
    v.diffTitle + "（太線は追加・変更、破線は廃止）",
    `Changes from v${v.v - 1} to v${v.v} · Bold lines show additions and changes. Dashed lines show removals.`,
  );
  list("diffNotesList", t(v.diffNotes, v.diff?.summary_en ?? []));
  list(
    "verifiedList",
    t(
      [
        ...v.verified,
        ...(v.checkStatus.passed ? [] : [v.checkStatus.detail]),
        v.proofStatus.detail,
      ],
      [
        ...checked.verified,
        ...(v.checkStatus.diagnostics ?? []).map(diagnostic),
        detail,
      ],
    ),
  );
  list("unverifiedList", t(v.notVerified, checked.pending));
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
      <span>${esc(t(it.summary ?? "", it.note ?? it.diff?.summary_en[0] ?? "First version"))}${it === v ? t("（表示中）", " (viewing)") : ""}</span>
      ${it.provedInThisVersion ? t("<span>この版で証明済み</span>", "<span>Proved in this version</span>") : ""}
    </div>`,
    )
    .join("");
  document
    .querySelectorAll<HTMLButtonElement>(".ed-ver-link")
    .forEach((btn, i) => (btn.onclick = () => show(d, d.versions[i])));
  byId("promiseCount").textContent = t(
    `${v.promises.length} 条${v.checkStatus.passed ? "すべて確認済" : ""} · 触れると図の該当箇所が光ります`,
    `${count(v.promises.length, "invariant")}${v.checkStatus.passed ? " checked" : ""} · Select one to highlight it in the diagram`,
  );
  byId("promiseList").innerHTML = v.promises
    .map(
      (p, i) => `
    <li class="article-item">
      <button type="button" class="promise-btn" aria-pressed="false">
        <span class="article-index">${i + 1}.</span>
        <span>${esc(p.text)}</span>
        <span class="promise-cue">${t(`図で見る`, `Show in diagram`)}</span>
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
    ? t(
        `前回（v${v.v - 1}）との違いを重ねた流れ図`,
        `Changes since v${v.v - 1}`,
      )
    : t("状態の移り変わり", "State transitions");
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
      inspector.textContent = t(
        "状態の箱を選ぶと、対応するファイル名と補足がここに表示されます。",
        "Select a state to see related files and notes here.",
      );
      return;
    }
    const file = s.files?.length
      ? t(s.files.join(" ・ "), "Related files: " + s.files.join(", "))
      : `${d.subtitle}:${s.span.line}`;
    const note =
      s.note ||
      (s.terminal
        ? t("終了状態", "Terminal state")
        : s.id === v.model.initial
          ? t("開始状態", "Initial state")
          : t("途中の状態", "Intermediate state"));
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
          ? t("全状態で共通の約束です", "Applies across all states")
          : t(
              `約束 ${index + 1} に関係する箇所を表示中`,
              `Highlighting elements for Invariant ${index + 1}`,
            );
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

preferences(() => {
  masthead();
  if (current) {
    const overlay = diff.checked;
    show(current, version, false);
    if (overlay) {
      diff.checked = true;
      renderPlate(current, version);
    }
  } else empty();
});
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
} else empty();
function empty() {
  document.querySelector("main")!.textContent = t(
    "確定した設計はまだありません。",
    "No designs have been published yet.",
  );
}
