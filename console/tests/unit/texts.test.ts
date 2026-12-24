import { describe, expect, test } from "vitest";
import { formatMessage, MessageError, parseMessage } from "../../src/logic/message";
import { breakable, initials, LONGEST_VALUE, shown, shownLines } from "../../src/logic/shown";
import { chooseLanguage, LANGUAGES, Texts, type TextKey } from "../../src/logic/texts";
import { CATALOG } from "../../generated/texts";
import { EN, ES } from "./support";

const say = (text: string, values = {}): string => formatMessage(parseMessage(text), values, "en").map((run) => run.text).join("");

describe("messages", () => {
  test("eng_1_9 plurals, exact cases, counts and strong words", () => {
    const text = "{count, plural, =0 {none} =2 {a pair} one {# day} other {# days}}";
    expect([0, 1, 2, 3].map((count) => say(text, { count }))).toEqual(["none", "1 day", "a pair", "3 days"]);
    expect(formatMessage(parseMessage("Press <b>{key}</b>."), { key: "<i>" }, "en")).toEqual([
      { text: "Press ", strong: false },
      { text: "<i>", strong: true },
      { text: ".", strong: false },
    ]);
  });

  test("eng_1_9 a text that is not of the subset is refused", () => {
    for (const text of ["{", "}", "{a, select, other {b}}", "{count, plural, one {a}}", "<b>a", "a</b>", "{A}"]) {
      expect(() => parseMessage(text), text).toThrow(MessageError);
    }
  });

  test("eng_1_9 every text of every language is a message, and a new language is only a file", () => {
    expect(LANGUAGES).toEqual(["en", "es"]);
    for (const [language, texts] of Object.entries(CATALOG)) {
      for (const [key, text] of Object.entries(texts)) expect(() => parseMessage(text), `${language} ${key}`).not.toThrow();
    }
  });

  test("exp_4_1 every error has what happened and what to do, in both languages", () => {
    const errors = Object.keys(CATALOG["en"] ?? {}).filter((key) => key.endsWith(".happened"));
    expect(errors.length).toBeGreaterThan(3);
    for (const key of errors) {
      const next = key.replace(/\.happened$/, ".next") as TextKey;
      for (const texts of [EN, ES]) expect(texts.say(next), key).not.toBe(next);
    }
  });
});

describe("the language", () => {
  test("exp_4_4 the first language of the person that has a catalog, and English when none has", () => {
    expect(chooseLanguage(["fr-CA", "es-BO", "en"])).toBe("es");
    expect(chooseLanguage(["fr"])).toBe("en");
    expect(chooseLanguage([])).toBe("en");
    expect(new Texts("xx").language).toBe("en");
  });

  test("exp_4_2 sizes are written as each language writes them", () => {
    expect([EN.size(5_900_000_000), ES.size(5_900_000_000)]).toEqual(["5.9 GB", "5,9 GB"]);
    expect(EN.size(806_000_000_000)).toBe("806 GB");
    expect(EN.size(12_000_000)).toBe("12 MB");
  });
});

describe("data from outside", () => {
  test("eng_1_9 no value reaches a text as markup, with controls or with marks of direction", () => {
    const hostile = "<img src=x onerror=alert(1)>\u202e\u0000\u001b[31m\u200b\r\nend";
    expect(shown(hostile)).toBe("<img src=x onerror=alert(1)>\ufffd\ufffd[31m end");
    expect(EN.runs("refused.why", { name: "<b>x</b>" }).filter((run) => run.strong)).toEqual([{ text: "<b>x</b>", strong: true }]);
  });

  test("eng_1_13 a value of 10 000 characters is cut, whole characters only", () => {
    expect([...shown("a".repeat(10_000))]).toHaveLength(LONGEST_VALUE);
    expect(shown("😀".repeat(10_000)).endsWith("…")).toBe(true);
    expect(shown("😀".repeat(10_000)).isWellFormed()).toBe(true);
    expect(shown("\ud800")).toBe("\ufffd");
  });

  test("eng_1_9 a value that reads from right to left does not move its neighbors", () => {
    expect(shown("אבג")).toBe("\u2068אבג\u2069");
    expect(EN.say("home.versions-hint", { version: "0.3.0" })).toBe("Ornis 0.3.0");
  });

  test("adm_2_4 the report keeps its lines and loses its controls", () => {
    expect(shownLines("one\r\ntwo\u001b[2J\n\u202ethree")).toBe("one\ntwo\ufffd[2J\nthree");
  });

  test("eng_1_9 a value cannot add a sentence to a text", () => {
    const sentences = EN.sentences("notice.backup-folder-absent", { folder: "A. Then B" });
    expect(sentences).toHaveLength(2);
    expect(sentences[0]).toContain("A. Then B");
  });

  test("eng_1_13 addresses may go to the next line, and names have their letters", () => {
    expect(breakable("https://a-b.local/root").join("")).toBe("https://a-b.local/root");
    expect(breakable("https://a-b.local").length).toBeGreaterThan(2);
    expect([initials("Mariana Rojas Paz"), initials("  ana "), initials(""), initials("\u202eana")]).toEqual(["MR", "A", "", "A"]);
  });
});
