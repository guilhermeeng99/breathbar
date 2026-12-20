/** Pure checks that two locale catalogs match (NFR-6, SPEC-0003 §3.5). */

type Json = string | number | boolean | null | Json[] | { [key: string]: Json };

/** Flattens nested objects to dotted keys. Non-string leaves are reported as problems. */
export function flatten(value: Json, prefix = ""): Map<string, Json> {
  const out = new Map<string, Json>();
  if (value !== null && typeof value === "object" && !Array.isArray(value)) {
    for (const [key, child] of Object.entries(value)) {
      const path = prefix ? `${prefix}.${key}` : key;
      for (const [k, v] of flatten(child, path)) out.set(k, v);
    }
  } else {
    out.set(prefix, value);
  }
  return out;
}

function placeholders(text: string): string[] {
  return [...new Set([...text.matchAll(/\{(\w+)\}/g)].map((m) => m[1] ?? ""))].sort();
}

/**
 * Returns one human-readable problem per mismatch: keys missing on either side,
 * values that are not non-empty strings, and placeholder sets that differ.
 */
export function compareLocales(
  catalogs: Readonly<Record<string, Json>>,
): string[] {
  const problems: string[] = [];
  const flat = Object.entries(catalogs).map(([name, json]) => [name, flatten(json)] as const);
  const allKeys = new Set(flat.flatMap(([, map]) => [...map.keys()]));

  for (const key of [...allKeys].sort()) {
    const present = flat.filter(([, map]) => map.has(key));
    for (const [name] of flat.filter(([, map]) => !map.has(key))) {
      problems.push(`missing key "${key}" in ${name}`);
    }
    for (const [name, map] of present) {
      const value = map.get(key);
      if (typeof value !== "string" || value.trim() === "") {
        problems.push(`key "${key}" in ${name} must be a non-empty string`);
      }
    }
    const sets = present
      .map(([name, map]) => {
        const value = map.get(key);
        return [name, typeof value === "string" ? placeholders(value).join(",") : ""] as const;
      });
    const first = sets[0];
    for (const [name, set] of sets.slice(1)) {
      if (first && set !== first[1]) {
        problems.push(
          `placeholders of "${key}" differ: ${first[0]} {${first[1]}} vs ${name} {${set}}`,
        );
      }
    }
  }
  return problems;
}
