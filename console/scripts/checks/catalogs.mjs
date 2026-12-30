// The check `messages` of the catalogs (ENG-1.9): both languages have the same keys with the same
// placeholders, every text is a message of the subset, Spanish addresses the person as "usted",
// and a text that a program also says is the same in both catalogs.

const PLACEHOLDER = /\{([a-z][a-z_]*)(?=[,}])/g;
/** The familiar address, which the product never uses. The last ones are verbs of a button. */
const FAMILIAR = /(?<!\p{L})(?:t[uú]s?|te|contigo|ti|vos|puedes|quieres|tienes|debes|haz|elige|pulsa|escribe|espera un|abre)(?!\p{L})/iu;

/** Verbs of the list whose subject is a thing and not the person: approved sentences of the sketch, each whole. */
const OF_A_THING = new Set(["Abre las copias de seguridad.", "Abre todas las copias de seguridad de esta instalación.", "Ornis solo se abre en esta computadora"]);

const namesOf = (text) => [...new Set([...text.matchAll(PLACEHOLDER)].map((one) => one[1]))].sort().join(" ");

function balanced(text) {
  let depth = 0;
  for (const character of text) {
    if (character === "{") depth += 1;
    if (character === "}") depth -= 1;
    if (depth < 0) return false;
  }
  return depth === 0 && (text.match(/<b>/g)?.length ?? 0) === (text.match(/<\/b>/g)?.length ?? 0) && !/<(?!\/?b>)/.test(text);
}

/** What is wrong between the catalogs of the languages: `{ en: { key: text } }`. */
export function catalogProblems(languages) {
  const [first, ...others] = Object.keys(languages);
  const found = [];
  for (const [language, texts] of Object.entries(languages)) {
    for (const [key, text] of Object.entries(texts)) {
      if (text.trim() === "" || text !== text.trim()) found.push(`${language}: ${key} is empty or has spaces around it`);
      if (!balanced(text)) found.push(`${language}: ${key} is not a message`);
    }
  }
  for (const other of others) {
    const keys = new Set([...Object.keys(languages[first]), ...Object.keys(languages[other])]);
    for (const key of keys) {
      const [one, two] = [languages[first][key], languages[other][key]];
      if (one === undefined || two === undefined) found.push(`${key} is missing in ${one === undefined ? first : other}`);
      else if (namesOf(one) !== namesOf(two)) found.push(`${key} has other placeholders in ${other}`);
    }
  }
  for (const [key, text] of Object.entries(languages.es ?? {})) if (FAMILIAR.test(text) && !OF_A_THING.has(text)) found.push(`es: ${key} does not address the person as usted`);
  return found;
}

/** A key of the console that a program also says must say the same (ENG-1.9). */
export function sharedProblems(language, own, ofPrograms) {
  return Object.keys(own)
    .filter((key) => ofPrograms[key] !== undefined && ofPrograms[key] !== own[key])
    .map((key) => `${language}: ${key} says something else in the catalog of the programs`);
}

/** The keys that no source names. A key made of parts counts when its beginning is named. */
export function unusedKeys(keys, sources) {
  const beginnings = [...sources.matchAll(/`([a-z][a-z_.-]*[.-])\$\{/g)].map((one) => one[1]);
  return keys.filter((key) => !sources.includes(`"${key}"`) && !beginnings.some((beginning) => key.startsWith(beginning)));
}
