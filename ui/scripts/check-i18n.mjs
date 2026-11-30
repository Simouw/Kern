// Verifies that the English and French dictionaries contain the same keys and
// that neither block has duplicate entries. Run from the ui/ directory.
import { readFileSync } from "node:fs";

const source = readFileSync(new URL("../src/i18n.ts", import.meta.url), "utf8");
const frStart = source.indexOf("  fr: {");
const enStart = source.indexOf("  en: {");
const end = source.indexOf("} as const;");
if (frStart < 0 || enStart < 0 || end < 0) {
  console.error("i18n: could not locate the fr/en dictionaries");
  process.exit(1);
}

const keysOf = (block) => {
  const keys = [];
  for (const match of block.matchAll(/^\s{4}"([^"]+)":/gm)) keys.push(match[1]);
  return keys;
};

const fr = keysOf(source.slice(frStart, enStart));
const en = keysOf(source.slice(enStart, end));

const duplicates = (keys) => [...new Set(keys.filter((key, index) => keys.indexOf(key) !== index))];
const missingEn = fr.filter((key) => !en.includes(key));
const missingFr = en.filter((key) => !fr.includes(key));
const duplicateFr = duplicates(fr);
const duplicateEn = duplicates(en);

if (missingEn.length || missingFr.length || duplicateFr.length || duplicateEn.length) {
  if (missingEn.length) console.error("missing in en:", missingEn.join(", "));
  if (missingFr.length) console.error("missing in fr:", missingFr.join(", "));
  if (duplicateFr.length) console.error("duplicate in fr:", duplicateFr.join(", "));
  if (duplicateEn.length) console.error("duplicate in en:", duplicateEn.join(", "));
  process.exit(1);
}

console.log(`i18n: ${fr.length} keys, English and French in sync`);
