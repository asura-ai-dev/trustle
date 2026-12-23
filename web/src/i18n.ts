const root = document.documentElement;
export const t = <T>(ja: T, en: T): T => (root.lang === "ja" ? ja : en);
export const count = (n: number, noun: string) =>
  `${n} ${noun}${n === 1 ? "" : "s"}`;

function remember(name: string, key: string, value: string) {
  try {
    localStorage.setItem(key, value);
  } catch {}
  const url = new URL(location.href);
  if (url.searchParams.has(name)) {
    url.searchParams.set(name, value);
    try {
      history.replaceState(history.state, "", url);
    } catch {}
  }
}

export function preferences(render: () => void) {
  const theme = document.getElementById("themeBtn")!;
  const lang = document.getElementById("langBtn")!;
  function labels() {
    const dark = root.dataset.theme === "dark";
    theme.textContent = dark ? t("ライト", "Light") : t("ダーク", "Dark");
    theme.setAttribute("aria-label", t("配色を切り替え", "Toggle dark mode"));
    theme.setAttribute("aria-pressed", String(dark));
    lang.textContent = t("EN", "JA");
    lang.setAttribute("aria-label", t("英語に切り替え", "Switch to Japanese"));
    lang.title = lang.getAttribute("aria-label")!;
    for (const el of document.querySelectorAll<HTMLElement>("[data-en]"))
      el.textContent = t(el.dataset.ja!, el.dataset.en!);
    for (const el of document.querySelectorAll<HTMLElement>("[data-aria-en]"))
      el.setAttribute("aria-label", t(el.dataset.ariaJa!, el.dataset.ariaEn!));
  }
  function apply(dark: boolean) {
    root.dataset.theme = root.style.colorScheme = dark ? "dark" : "light";
    labels();
  }
  matchMedia("(prefers-color-scheme: dark)").addEventListener("change", (e) => {
    if (!root.dataset.fixedTheme) apply(e.matches);
  });
  theme.onclick = () => {
    root.dataset.fixedTheme = "true";
    apply(root.dataset.theme !== "dark");
    remember("theme", "trustle-living-theme", root.dataset.theme!);
  };
  lang.onclick = () => {
    root.lang = t("en", "ja");
    remember("lang", "trustle-lang", root.lang);
    labels();
    render();
  };
  labels();
  root.classList.add("ready");
}
