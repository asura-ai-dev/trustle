import assert from "node:assert/strict";

export async function matrix(browser, base, ui) {
  const living = ui === "living";
  const ready = living ? "#diagramSvg" : "#toggle";
  for (const width of [1100, 390])
    for (const theme of ["light", "dark"])
      for (const lang of ["en", "ja"]) {
        const other = lang === "ja" ? "en" : "ja";
        const page = await browser.newPage({
          viewport: { width, height: 900 },
          colorScheme: theme,
          locale: other === "ja" ? "ja-JP" : "en-US",
          isMobile: width === 390,
          hasTouch: width === 390,
          reducedMotion: "reduce",
        });
        const errors = [],
          external = [];
        page.setDefaultTimeout(6000);
        page.on("pageerror", (e) => errors.push(e.message));
        page.on("console", (m) => {
          if (m.type() === "error") errors.push(m.text());
        });
        page.on("request", (r) => {
          if (new URL(r.url()).origin !== new URL(base).origin)
            external.push(r.url());
        });
        const $ = (s) => page.locator(s);
        async function check(expected) {
          await $(ready).waitFor();
          const result = await page.evaluate(() => {
            const root = document.documentElement;
            const labels = [
              ...document.querySelectorAll(
                "[aria-label],[title],[placeholder]",
              ),
            ].map((el) =>
              ["aria-label", "title", "placeholder"]
                .map((a) => el.getAttribute(a))
                .join(" "),
            );
            const text = [
              document.title,
              document.body.innerText,
              ...labels,
              ...Array.from(
                document.querySelectorAll("details"),
                (el) => el.textContent,
              ),
            ].join("\n");
            return {
              lang: root.lang,
              theme: root.dataset.theme,
              overflow: root.scrollWidth - innerWidth,
              japanese: text.match(/[ぁ-んァ-ヶ一-龥]+/g) ?? [],
              body: getComputedStyle(document.body).backgroundColor,
              root: getComputedStyle(root).backgroundColor,
            };
          });
          assert.equal(result.lang, expected);
          assert.equal(result.theme, theme);
          assert.equal(result.overflow, 0);
          assert.equal(
            living ? result.body : result.root,
            living
              ? theme === "light"
                ? "rgb(250, 249, 245)"
                : "rgb(36, 33, 33)"
              : theme === "light"
                ? "rgb(245, 247, 250)"
                : "rgb(18, 26, 35)",
          );
          if (expected === "en") {
            assert.deepEqual(result.japanese, []);
            assert.doesNotMatch(await $("body").innerText(), /undefined|\$\{/);
          } else assert(result.japanese.length);
          assert.equal(
            await $("#langBtn").textContent(),
            expected === "en" ? "JA" : "EN",
          );
        }
        try {
          const url = new URL(base);
          const visit = async (language) => {
            if (language) url.searchParams.set("lang", language);
            else url.searchParams.delete("lang");
            await page.goto(url.href);
            await $(ready).waitFor();
          };
          await visit();
          await check(other);
          await visit(lang);
          await check(lang);
          await $("#langBtn").click();
          await check(other);
          assert.equal(
            await page.evaluate(() => localStorage.getItem("trustle-lang")),
            other,
          );
          await $("#langBtn").click();
          await visit();
          await check(lang);
          await visit(other);
          await check(other);
          await visit(lang);
          await check(lang);
          if (living) {
            assert.equal(
              await $("#flowPlayLabel").innerText(),
              lang === "en" ? "Play flow" : "流れを再生",
            );
            assert.equal(
              await $(".brand-title").evaluate(
                (el) => el.scrollWidth <= el.clientWidth,
              ),
              true,
            );
          } else {
            assert.equal(
              await $("#toggle").innerText(),
              lang === "en" ? "Edit diagram" : "図を編集",
            );
          }
          if (process.env.TRUSTLE_SCREENSHOTS)
            await page.screenshot({
              path:
                process.env.TRUSTLE_SCREENSHOTS +
                "/" +
                [ui, width, theme, lang].join("-") +
                ".png",
            });
          if (living) {
            await $(".svg-node").first().focus();
            await $("#floatingTip.visible").waitFor();
            await check(lang);
            await $(".promise-btn").first().click();
            await $("#highlightStatus.visible").waitFor();
            await check(lang);
            await $("#flowPlayBtn").click();
            await $("#flowGuide").waitFor();
            await check(lang);
            await $("#flowNextBtn").click();
            await check(lang);
            await $("#flowExitBtn").click();
            await $("#diffToggle").check();
            await $("#diffNotes").waitFor();
            await check(lang);
            await page.selectOption("#versionSelect", "1");
            await $("#pastBanner").waitFor();
            await check(lang);
          } else {
            await $("#play").click();
            await check(lang);
            await $("#reset").click();
            await $('[data-preview="0"]').click();
            await $("#adopt").waitFor();
            await $(".comparison button").first().click();
            await check(lang);
            await $('[data-preview="-1"]').click();
            await $("#play").waitFor();
            await $("#toggle").click();
            await $("#add").waitFor();
            for (const key of ["state", "edge", "rule"]) {
              await $("button[data-" + key + "='0']")
                .first()
                .click();
              await $("#fields").waitFor();
              await check(lang);
              if (key !== "rule") await $("#deselect").click();
            }
            const field = $('#fields [name="label"]');
            await field.fill("Unsaved draft");
            await $("#langBtn").click();
            assert.equal(await field.inputValue(), "Unsaved draft");
            await check(other);
          }
          assert.deepEqual(errors, []);
          assert.deepEqual(external, []);
          console.log(
            ui,
            width,
            theme,
            lang,
            "overflow/errors/external/English CJK = 0/0/0/0",
          );
        } finally {
          await page.close();
        }
      }
}
