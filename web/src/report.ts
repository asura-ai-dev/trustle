import { count, t } from "./i18n";
import type { Diagnostic } from "./transport";

const messages: Record<string, string> = {
  CONFIG: "Check the input and reload the latest design before trying again.",
  E001: "Invalid design. Check the syntax, names and expression types.",
  E002: "This action is unavailable in the current state.",
  E102: "An update exceeds the variable’s allowed range.",
  W201: "An unreachable state was found.",
  W202: "No action is available in a nonterminal state.",
  W203: "Multiple transitions match the same action.",
  W204: "An action is never enabled.",
};
export function diagnostic(d: Diagnostic) {
  const where =
    d.span && (!d.summary_en || d.code === "E001")
      ? ` (line ${d.span.line}, column ${d.span.col})`
      : "";
  return t(
    d.summary_ja,
    (d.summary_en ?? messages[d.code] ?? "The operation failed.") + where,
  );
}

// Older notebooks store Japanese prose. Use the actual check results for English.
export function scope(
  n: number,
  rules: number,
  diagnostics: Diagnostic[],
  status: string,
  proved = false,
) {
  const occurrences = (code: string) =>
    diagnostics.filter((d) => d.code === code).length;
  const violations = occurrences("E101");
  const verified = [
    `Checked ${count(n, "reachable combination")} of states and variable values.`,
  ];
  const pending = [
    "Whether the deployed application follows this design.",
    proved
      ? "Integration, runtime behavior and formal proof of reachability goals."
      : "External proof with Lean or Rattle.",
  ];
  if (status === "incomplete")
    pending.push(
      "The search stopped at its limit. Raise max_states or max_depth to explore further.",
    );
  if (!rules) pending.push("No invariants are defined.");
  if (occurrences("E104"))
    pending.push("Invariants that are always true cannot detect violations.");
  if (occurrences("E102"))
    pending.push("Paths beyond out-of-range updates were not checked.");
  if (violations)
    verified.push(
      `Found violations of ${count(violations, "invariant")} within the explored states.`,
    );
  else if (
    rules &&
    status !== "incomplete" &&
    !occurrences("E104") &&
    !occurrences("E102")
  )
    verified.push(
      `Checked ${count(rules, "invariant")} in every reachable state.`,
    );
  if (status === "passed" && !diagnostics.length)
    verified.push(
      "No dead ends, unreachable states or goals, overlapping or unused actions, or out-of-range updates.",
    );
  return { verified, pending };
}
