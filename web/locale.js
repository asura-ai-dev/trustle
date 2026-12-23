// Inlined in both heads before either page can paint.
(() => {
  const root = document.documentElement;
  const params = new URLSearchParams(location.search);
  function preference(name, key, values) {
    const value = params.get(name);
    if (values.includes(value)) return value;
    try {
      const saved = localStorage.getItem(key);
      if (values.includes(saved)) return saved;
    } catch {}
  }
  const first = navigator.languages?.[0] || navigator.language;
  root.lang =
    preference("lang", "trustle-lang", ["ja", "en"]) ||
    (/^ja(-|$)/i.test(first) ? "ja" : "en");
  const theme = preference("theme", "trustle-living-theme", ["light", "dark"]);
  root.dataset.theme = root.style.colorScheme =
    theme ||
    (matchMedia("(prefers-color-scheme: dark)").matches ? "dark" : "light");
  if (theme) root.dataset.fixedTheme = "true";
})();
