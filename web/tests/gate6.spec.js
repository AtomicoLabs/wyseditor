import { test, expect } from "@playwright/test";
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

const fixtures = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "../../fixtures");

function loadFixture(rel) {
  return JSON.parse(fs.readFileSync(path.join(fixtures, rel), "utf8"));
}

test.beforeEach(async ({ page }) => {
  await page.goto("/web/index.html");
  await page.waitForFunction(() => window.wys && window.wys.controller);
});

test("replay corpus through WASM and the view", async ({ page }) => {
  for (const rel of ["gate0/empty.json", "gate1/type-hello.json", "gate1/split.json"]) {
    const fixture = loadFixture(rel);
    const result = await page.evaluate(async (fixture) => {
      const { WysSession } = await import("/web/src/session.js").then(async (mod) => {
        await mod.loadEngine();
        return import("/web/pkg/wys_wasm.js");
      });
      const session = new WysSession(JSON.stringify(fixture.doc));
      for (const command of fixture.script) {
        session.apply(JSON.stringify(command));
      }
      return JSON.parse(session.state());
    }, fixture);
    expect(result.doc).toEqual(fixture.expect.doc);
    expect(result.selection).toEqual(fixture.expect.selection);

    await page.evaluate((fixture) => {
      const { controller, view } = window.wys;
      const next = new controller.session.constructor(JSON.stringify(fixture.doc));
      window.wys.session = next;
      window.wys.controller = new controller.constructor(next);
      window.wys.view = new view.constructor(view.element, window.wys.controller);
      for (const command of fixture.script) {
        if (command.op === "insertText") {
          for (const ch of command.text) window.wys.view.typeText(ch);
        } else if (command.op === "split") {
          window.wys.view.typeText("\n");
        } else {
          window.wys.controller.apply(command);
          window.wys.view.reload();
        }
      }
    }, fixture);
    const viewState = await page.evaluate(() => window.wys.controller.state);
    expect(viewState.doc).toEqual(fixture.expect.doc);
  }
});

test("typing return and backspace on the contenteditable view", async ({ page }) => {
  const editor = page.locator("#editor");
  await editor.click();
  await page.keyboard.type("Hi");
  await expect.poll(async () => page.evaluate(() => window.wys.controller.state.doc.content[0].content?.[0]?.text || "")).toBe("Hi");
  await page.keyboard.press("Enter");
  await expect.poll(async () => page.evaluate(() => window.wys.controller.state.doc.content.length)).toBe(2);
});

test("theme swap does not change the document", async ({ page }) => {
  await page.evaluate(() => {
    window.wys.controller.insertText("Hello");
    window.wys.view.reload();
  });
  const before = await page.evaluate(() => window.wys.controller.state.doc);
  await page.getByRole("button", { name: "Theme" }).click();
  const after = await page.evaluate(() => window.wys.controller.state.doc);
  expect(after).toEqual(before);
});

test("plugin commands replay", async ({ page }) => {
  const result = await page.evaluate(() => {
    const { controller, view } = window.wys;
    controller.insertText("Todo");
    controller.setBlock("taskList");
    controller.toggleTask();
    controller.insertImage("https://cdn.example/a.jpg", "Pier", "North pier");
    view.reload();
    return {
      type: controller.state.doc.content[0].type,
      checked: controller.state.doc.content[0].content[0].checked,
      markdown: controller.markdown(),
      html: controller.html(),
    };
  });
  expect(result.type).toBe("taskList");
  expect(result.checked).toBe(true);
  expect(result.markdown).toContain("cdn.example");
});

test("inspector shows latency and configured output", async ({ page }) => {
  await page.locator("#editor").click();
  await page.keyboard.type("Hello");
  await expect(page.locator("#inspector-latency-last")).not.toHaveText("—");
  await expect(page.locator("#inspector-output")).toContainText("Hello");
  await page.locator("#inspector-format").selectOption("html");
  await expect(page.locator("#inspector-output")).toContainText("<p>");
  await expect(page.locator("#inspector-output")).toHaveAttribute("data-format", "html");
});

test("numbered list renders as an ordered list", async ({ page }) => {
  await page.locator("#editor").click();
  await page.keyboard.type("First");
  await page.getByRole("button", { name: "Numbered" }).click();
  await expect(page.locator("#editor ol li")).toHaveText("First");
  const type = await page.evaluate(() => window.wys.controller.state.doc.content[0].type);
  expect(type).toBe("orderedList");
});

test("task renders a checkbox and toggles it", async ({ page }) => {
  await page.locator("#editor").click();
  await page.keyboard.type("Todo");
  await page.getByRole("button", { name: "Task" }).click();
  const box = page.locator("#editor input[type=checkbox]");
  await expect(box).toHaveCount(1);
  await expect(box).not.toBeChecked();
  await box.click();
  await expect(page.locator("#editor input[type=checkbox]")).toBeChecked();
  const checked = await page.evaluate(() => window.wys.controller.state.doc.content[0].content[0].checked);
  expect(checked).toBe(true);
});

test("redo restores the last undo", async ({ page }) => {
  await page.locator("#editor").click();
  await page.keyboard.type("Hello");
  await page.getByRole("button", { name: "Undo" }).click();
  await expect.poll(async () => page.evaluate(() => window.wys.controller.state.doc.content[0].content?.[0]?.text || "")).toBe("");
  await page.getByRole("button", { name: "Redo" }).click();
  await expect.poll(async () => page.evaluate(() => window.wys.controller.state.doc.content[0].content?.[0]?.text || "")).toBe("Hello");
});

test("backspace clears a quote without leaving an empty quote", async ({ page }) => {
  await page.locator("#editor").click();
  await page.keyboard.type("Hello");
  await page.keyboard.press("Enter");
  await page.keyboard.type("Said");
  await page.getByRole("button", { name: "Quote" }).click();
  await page.keyboard.press("Backspace");
  await page.keyboard.press("Backspace");
  await page.keyboard.press("Backspace");
  await page.keyboard.press("Backspace");
  await expect(page.locator("#editor blockquote")).toHaveCount(1);
  await page.keyboard.press("Backspace");
  await expect(page.locator("#editor blockquote")).toHaveCount(0);
  await expect(page.locator("#inspector-output")).not.toContainText(">");
  const types = await page.evaluate(() => window.wys.controller.state.doc.content.map((node) => node.type));
  expect(types).toEqual(["paragraph", "paragraph"]);
});

test("accessibility label for headings", async ({ page }) => {
  await page.evaluate(() => {
    window.wys.controller.insertText("Title");
    window.wys.controller.setBlock("heading", 1);
    window.wys.view.reload();
  });
  await expect(page.locator("#editor")).toHaveAttribute("aria-label", /Heading 1/);
});
